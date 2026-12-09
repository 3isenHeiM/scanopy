<script lang="ts">
	import { createMutation, createQuery, useQueryClient } from '@tanstack/svelte-query';
	import { v4 as uuidv4 } from 'uuid';
	import { apiClient, type components } from '#lib/api/client.ts';
	import { unwrapData } from '#lib/api/query-helpers.ts';
	import { queryKeys } from '#lib/api/query-client.ts';
	import { useCan } from '#lib/features/auth/access.ts';
	import { hostDisplayName } from '#lib/features/hosts/host-display-name.ts';
	import { useHostSummariesQuery } from '#lib/features/hosts/queries.ts';
	import type { HostWithAddresses } from '#lib/features/hosts/types/base.ts';
	import { useSitesQuery } from '#lib/features/sites/queries.ts';
	import { navigateToEntity } from '#lib/shared/stores/modal-registry.ts';
	import { devicePlacement, rackProfile, rackProfiles, recommendRackProfile } from './device-library';

	type RackLayout = components['schemas']['RackLayout'];
	type Rack = components['schemas']['Rack'];

	let { isActive = true }: { isActive?: boolean } = $props();
	const can = useCan();
	const queryClient = useQueryClient();
	const sites = useSitesQuery({ enabled: () => isActive });
	let siteSelection = $state('');
	let siteChoices = $derived((sites.data ?? []).filter((site) => can('Host', 'Read', site.id)));
	let siteId = $derived(
		siteChoices.find((site) => site.id === siteSelection)?.id ?? siteChoices[0]?.id ?? ''
	);
	let writable = $derived(Boolean(siteId) && can('Host', 'Write', siteId));
	const layout = createQuery(() => ({
		queryKey: ['rack-layout', siteId] as const,
		enabled: isActive && Boolean(siteId),
		queryFn: async ({ queryKey: [, id] }) =>
			unwrapData(
				await apiClient.GET('/api/v1/sites/{id}/rack-layout', { params: { path: { id } } })
			)
	}));
	const hosts = useHostSummariesQuery(() => ({
		site_id: siteId,
		enabled: isActive && Boolean(siteId)
	}));
	let byId = $derived(
		new Map((hosts.data?.items ?? []).filter((host) => host.site_id === siteId).map((host) => [host.id, host]))
	);
	let draft = $state<RackLayout | null>(null);
	let editingSiteId = $state('');
	let racks = $derived(draft?.racks ?? layout.data?.racks ?? []);
	let placed = $derived(new Set(racks.flatMap((rack) => rack.devices.map((device) => device.host_id))));
	let unplaced = $derived(
		[...byId.values()].filter(
			(host) => host.device_type !== 'LightsOutManagement' && !placed.has(host.id)
		)
	);
	let showVirtualHints = $state(false);
	let virtualHints = $derived(unplaced.filter((host) => devicePlacement(host) === 'virtual-hint'));
	let candidates = $derived([
		...unplaced.filter((host) => devicePlacement(host) === 'physical-candidate'),
		...(showVirtualHints ? virtualHints : [])
	]);
	let controllers = $derived(
		[...byId.values()].filter((host) => host.device_type === 'LightsOutManagement')
	);
	let hostSelection = $state<Record<string, string>>({});
	let profileSelection = $state<Record<string, string>>({});
	let error = $state('');
	let switchName = $state('');
	let switchPorts = $state<number | undefined>(8);

	const saveLayout = createMutation(() => ({
		mutationFn: async ({ id, body }: { id: string; body: RackLayout }) =>
			unwrapData(
				await apiClient.PUT('/api/v1/sites/{id}/rack-layout', { params: { path: { id } }, body })
			),
		onSuccess: (saved, { id }) => {
			queryClient.setQueryData(['rack-layout', id], saved);
		}
	}));
	const createSwitch = createMutation(() => ({
		mutationFn: async ({ name, count, site_id }: { name: string; count: number; site_id: string }) =>
			unwrapData(
				await apiClient.POST('/api/v1/hosts', {
					body: {
						name,
						site_id,
						tags: [],
						device_type: 'Switch',
						interfaces: Array.from({ length: count }, (_, index) => ({
							id: uuidv4(),
							if_name: `Port ${index + 1}`,
							if_type: 6
						}))
					}
				})
			),
		onSuccess: async () => {
			await queryClient.invalidateQueries({ queryKey: queryKeys.hosts.all });
			await queryClient.invalidateQueries({ queryKey: queryKeys.topology.all });
		}
	}));

	function inventoryLabel(host: HostWithAddresses): string {
		return [hostDisplayName(host), host.model, devicePlacement(host) === 'virtual-hint' && 'Possible VM']
			.filter(Boolean).join(' · ');
	}

	function selectHost(rackId: string, hostId: string) {
		hostSelection[rackId] = hostId;
		const host = byId.get(hostId);
		profileSelection[rackId] = host ? recommendRackProfile(host).id : '';
	}

	function nameOf(hostId: string): string {
		const host = byId.get(hostId);
		return host ? hostDisplayName(host) : 'Removed host';
	}

	function suggestedController(hostId: string): string | undefined {
		const host = byId.get(hostId);
		if (!host) return;
		const serial = host.serial_number?.trim().toLowerCase();
		const name = (host.hostname ?? hostDisplayName(host)).split('.')[0].trim().toLowerCase();
		const matches = controllers.filter((controller) => {
			const label = (controller.hostname ?? hostDisplayName(controller)).split('.')[0].trim().toLowerCase();
			return (
				(serial && controller.serial_number?.trim().toLowerCase() === serial) ||
				(name && [`${name}-ilo`, `ilo-${name}`].includes(label))
			);
		});
		if (matches.length === 1) return matches[0].id;
	}

	function addRack() {
		if (!draft) return;
		draft.racks.push({ id: uuidv4(), name: 'Rack', units: 42, devices: [] });
	}

	function place(rack: Rack) {
		const hostId = hostSelection[rack.id];
		const host = candidates.find(({ id }) => id === hostId);
		if (!host) return;
		const profile = rackProfile(profileSelection[rack.id]) ?? recommendRackProfile(host);
		const { units } = profile;
		const occupied = new Set(
			rack.devices.flatMap((device) =>
				Array.from({ length: device.units }, (_, offset) => device.unit + offset)
			)
		);
		for (let unit = 1; unit + units - 1 <= rack.units; unit++) {
			if (Array.from({ length: units }, (_, offset) => occupied.has(unit + offset)).some(Boolean)) continue;
			rack.devices.push({ host_id: host.id, unit, units, profile: profile.id, management_host_id: null });
			selectHost(rack.id, '');
			error = '';
			return;
		}
		error = 'There is no free space for this device.';
	}

	async function save(event: SubmitEvent) {
		event.preventDefault();
		if (!draft || !writable) return;
		if (siteId !== editingSiteId) {
			error = 'The selected site changed. Cancel and reopen the rack layout.';
			return;
		}
		error = '';
		try {
			await saveLayout.mutateAsync({ id: siteId, body: $state.snapshot(draft) });
			draft = null;
		} catch (cause) {
			error = cause instanceof Error ? cause.message : 'Could not save the rack layout.';
		}
	}

	async function addSwitch(event: SubmitEvent) {
		event.preventDefault();
		if (!writable || !switchName.trim() || switchPorts === undefined) return;
		error = '';
		try {
			await createSwitch.mutateAsync({ name: switchName.trim(), count: switchPorts, site_id: siteId });
			switchName = '';
		} catch (cause) {
			error = cause instanceof Error ? cause.message : 'Could not add the switch.';
		}
	}
</script>

<section class="space-y-5 p-4 md:p-6">
	<header class="flex flex-wrap items-end justify-between gap-3">
		<h1 class="text-xl font-semibold text-primary">Racks</h1>
		<label class="grid gap-1 text-sm">
			Site
			<select
				class="rack-input"
				value={siteId}
				disabled={Boolean(draft) || createSwitch.isPending}
				onchange={(event) => {
					siteSelection = event.currentTarget.value;
					hostSelection = {};
					profileSelection = {};
					showVirtualHints = false;
					error = '';
				}}
			>
				{#each siteChoices as site (site.id)}
					<option value={site.id}>{site.name}</option>
				{/each}
			</select>
		</label>
	</header>

	{#if error}
		<p class="text-sm" role="alert">{error}</p>
	{/if}

	{#if sites.isPending || (siteId && (layout.isPending || hosts.isPending))}
		<p class="text-sm text-secondary">Loading racks…</p>
	{:else if sites.isError || layout.isError || hosts.isError}
		<button class="rack-button" onclick={() => { void sites.refetch(); if (siteId) { void layout.refetch(); void hosts.refetch(); } }}>
			Retry loading racks
		</button>
	{:else if !siteId}
		<p class="text-sm text-secondary">No sites available.</p>
	{:else}
		{#if writable}
			<form class="flex flex-wrap items-end gap-3" onsubmit={addSwitch}>
				<label class="grid gap-1 text-sm">
					Switch name
					<input class="rack-input" bind:value={switchName} required maxlength="100" />
				</label>
				<label class="grid gap-1 text-sm">
					Ports
					<input class="rack-input w-24" type="number" bind:value={switchPorts} min="1" max="128" required />
				</label>
				<button class="rack-button" disabled={createSwitch.isPending}>Add unmanaged switch</button>
			</form>
		{/if}

		<form class="space-y-5" onsubmit={save}>
			{#if writable}
				<div class="flex flex-wrap gap-2">
					{#if draft}
						<button class="rack-button" type="button" onclick={addRack}>Add rack</button>
						<button class="rack-button" disabled={saveLayout.isPending}>Save layout</button>
						<button class="rack-button" type="button" disabled={saveLayout.isPending} onclick={() => { draft = null; error = ''; void layout.refetch(); }}>Cancel</button>
					{:else}
						<button class="rack-button" type="button" onclick={() => {
							if (layout.data) {
								editingSiteId = siteId;
								draft = structuredClone(layout.data);
							}
						}}>Edit layout</button>
					{/if}
				</div>
			{/if}
			{#if draft && virtualHints.length}
				<label class="flex items-center gap-2 text-sm text-secondary">
					<input type="checkbox" bind:checked={showVirtualHints} />
					Review {virtualHints.length} possible virtual devices
				</label>
			{/if}

			{#if !racks.length}
				<p class="text-sm text-secondary">No racks have been added to this site.</p>
			{/if}

			<fieldset disabled={saveLayout.isPending} class="grid items-start gap-5 lg:grid-cols-2 2xl:grid-cols-3">
				{#each racks as rack (rack.id)}
					<article class="rounded-lg border border-border p-3">
						{#if draft}
							<div class="mb-3 flex flex-wrap items-end gap-2">
								<label class="grid gap-1 text-sm">
									Rack name
									<input class="rack-input" bind:value={rack.name} required maxlength="100" />
								</label>
								<label class="grid gap-1 text-sm">
									Height (U)
									<input class="rack-input w-20" type="number" bind:value={rack.units} min="1" max="60" required />
								</label>
								<button class="rack-button" type="button" onclick={() => { if (draft) draft.racks = draft.racks.filter(({ id }) => id !== rack.id); }}>Remove rack</button>
							</div>
							<div class="mb-3 flex flex-wrap items-end gap-2">
								<label class="grid gap-1 text-sm">
									Inventory device
									<select class="rack-input" value={hostSelection[rack.id] ?? ''}
										onchange={(event) => selectHost(rack.id, event.currentTarget.value)}>
										<option value="">Choose device</option>
										{#each candidates as host (host.id)}
											<option value={host.id}>{inventoryLabel(host)}</option>
										{/each}
									</select>
								</label>
								{#if hostSelection[rack.id]}
									<label class="grid gap-1 text-sm">
										Rack library profile
										<select class="rack-input" bind:value={profileSelection[rack.id]}>
											{#each rackProfiles as profile (profile.id)}
												<option value={profile.id}>{profile.label} ({profile.units} U)</option>
											{/each}
										</select>
									</label>
								{/if}
								<button class="rack-button" type="button" disabled={!hostSelection[rack.id]} onclick={() => place(rack)}>Place</button>
							</div>
						{:else}
							<h2 class="mb-3 font-semibold text-primary">{rack.name} <span class="text-sm text-secondary">{rack.units} U</span></h2>
						{/if}

						<div class="rack-grid rounded-md border border-border bg-black/10 p-1" style:grid-template-rows={`repeat(${rack.units || 1}, minmax(1.6rem, auto))`}>
							{#each Array.from({ length: rack.units || 0 }, (_, index) => rack.units - index) as unit (unit)}
								<span class="rack-unit text-secondary" style:grid-row={rack.units - unit + 1}>{unit}</span>
								<span class="rack-slot border-border" style:grid-row={rack.units - unit + 1}></span>
							{/each}
							{#each rack.devices as device (device.host_id)}
								{@const host = byId.get(device.host_id)}
								{@const start = rack.units - device.unit - device.units + 2}
								{#if start > 0 && device.unit > 0 && device.units > 0}
									<div class="rack-device flex min-w-0 items-center gap-2 rounded-sm border border-border px-2 text-sm" style:grid-row={`${start} / span ${device.units}`}>
										<button class="truncate text-left hover:underline" type="button" disabled={!host} onclick={() => navigateToEntity('Host', device.host_id)}>{nameOf(device.host_id)}</button>
										{#if host?.model}
											<span class="truncate text-xs text-secondary">{host.model}</span>
										{:else if rackProfile(device.profile)}
											<span class="truncate text-xs text-secondary">{rackProfile(device.profile)?.label}</span>
										{/if}
										{#if device.management_host_id}
											<button class="ml-auto shrink-0 text-xs hover:underline" type="button" disabled={!byId.has(device.management_host_id)} onclick={() => { if (device.management_host_id) navigateToEntity('Host', device.management_host_id); }}>Management</button>
										{/if}
									</div>
								{/if}
							{/each}
						</div>

						{#if draft}
							{#each rack.devices as device (device.host_id)}
								{@const suggestedId = suggestedController(device.host_id)}
								<div class="mt-3 flex flex-wrap items-end gap-2 border-t border-border pt-3">
									<span class="basis-full text-sm font-medium">{nameOf(device.host_id)}</span>
									<label class="grid gap-1 text-sm">
										Unit
										<input class="rack-input w-20" type="number" bind:value={device.unit} min="1" max={rack.units} required />
									</label>
									<label class="grid gap-1 text-sm">
										Height (U)
										<input class="rack-input w-20" type="number" bind:value={device.units} min="1" max={rack.units} required />
									</label>
									<label class="grid gap-1 text-sm">
										Rack library profile
										<select class="rack-input" bind:value={device.profile}>
											<option value={null}>Custom</option>
											{#each rackProfiles as profile (profile.id)}
												<option value={profile.id}>{profile.label} ({profile.units} U)</option>
											{/each}
										</select>
									</label>
									<label class="grid gap-1 text-sm">
										Management controller
										<select class="rack-input" bind:value={device.management_host_id}>
											<option value={null}>None</option>
											{#if device.management_host_id && !controllers.some(({ id }) => id === device.management_host_id)}
												<option value={device.management_host_id}>{nameOf(device.management_host_id)}</option>
											{/if}
											{#each controllers as controller (controller.id)}
												<option value={controller.id}>{hostDisplayName(controller)}{controller.id === suggestedId ? ' · Suggested' : ''}</option>
											{/each}
										</select>
									</label>
									<button class="rack-button" type="button" onclick={() => { rack.devices = rack.devices.filter(({ host_id }) => host_id !== device.host_id); }}>Remove device</button>
								</div>
							{/each}
						{/if}
					</article>
				{/each}
			</fieldset>
		</form>
	{/if}
</section>

<style>
	.rack-input, .rack-button {
		border: 1px solid var(--color-border);
		border-radius: 0.375rem;
		background: var(--color-bg-input);
		padding: 0.375rem 0.5rem;
	}
	.rack-button:hover:enabled {
		background: var(--color-bg-surface-hover);
	}
	.rack-button:disabled {
		opacity: 0.5;
	}
	.rack-grid {
		display: grid;
		grid-template-columns: 2rem minmax(0, 1fr);
	}
	.rack-unit {
		grid-column: 1;
		align-self: center;
		font-size: 0.75rem;
		text-align: center;
	}
	.rack-slot {
		grid-column: 2;
		border-bottom-width: 1px;
	}
	.rack-device {
		background: var(--color-bg-elevated);
		grid-column: 2;
		z-index: 1;
	}
</style>
