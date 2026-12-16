<script lang="ts">
	import type { components } from '#lib/api/schema';
	import { hostDisplayName } from '#lib/features/hosts/host-display-name.ts';
	import type { HostWithAddresses } from '#lib/features/hosts/types/base.ts';
	import GenericModal from '#lib/shared/components/layout/GenericModal.svelte';
	import { navigateToEntity } from '#lib/shared/stores/modal-registry.ts';
	import {
		devicePlacement,
		rackProfile,
		rackProfileGroups,
		recommendRackProfile
	} from './device-library';
	import { canPlaceRackDevice } from './rack-placement';
	import RackDiagram from './RackDiagram.svelte';
	import RackFaceplate from './RackFaceplate.svelte';

	type Rack = components['schemas']['Rack'];
	let {
		rack = $bindable(),
		creating,
		writable,
		pending,
		siteHosts,
		placed,
		hostsPending,
		hostsFailed,
		error,
		onSave,
		onClose
	}: {
		rack: Rack;
		creating: boolean;
		writable: boolean;
		pending: boolean;
		siteHosts: HostWithAddresses[];
		placed: Set<string>;
		hostsPending: boolean;
		hostsFailed: boolean;
		error: string;
		onSave: () => void;
		onClose: () => void;
	} = $props();

	let hostSelection = $state('');
	let profileSelection = $state('');
	let placementError = $state('');
	let showVirtualHints = $state(false);
	let hostsById = $derived(new Map(siteHosts.map((host) => [host.id, host])));
	let unplaced = $derived(
		siteHosts.filter((host) => host.device_type !== 'LightsOutManagement' && !placed.has(host.id))
	);
	let virtualHints = $derived(unplaced.filter((host) => devicePlacement(host) === 'virtual-hint'));
	let candidates = $derived([
		...unplaced.filter((host) => devicePlacement(host) === 'physical-candidate'),
		...(showVirtualHints ? virtualHints : [])
	]);
	let controllers = $derived(
		siteHosts.filter((host) => host.device_type === 'LightsOutManagement')
	);
	let selectedProfile = $derived(rackProfile(profileSelection));

	function nameOf(id: string) {
		const host = hostsById.get(id);
		return host ? hostDisplayName(host) : hostsPending ? 'Loading device…' : 'Unavailable host';
	}

	function inventoryLabel(host: HostWithAddresses) {
		return [
			hostDisplayName(host),
			host.model,
			devicePlacement(host) === 'virtual-hint' && 'Possible VM'
		]
			.filter(Boolean)
			.join(' · ');
	}

	function suggestedController(hostId: string) {
		const host = hostsById.get(hostId);
		if (!host) return;
		const serial = host.serial_number?.trim().toLowerCase();
		const name = (host.hostname ?? hostDisplayName(host)).split('.')[0].trim().toLowerCase();
		const matches = controllers.filter((controller) => {
			const label = (controller.hostname ?? hostDisplayName(controller))
				.split('.')[0]
				.trim()
				.toLowerCase();
			return (
				(serial && controller.serial_number?.trim().toLowerCase() === serial) ||
				(name && [`${name}-ilo`, `ilo-${name}`].includes(label))
			);
		});
		return matches.length === 1 ? matches[0].id : undefined;
	}

	function selectHost(id: string) {
		hostSelection = id;
		const host = hostsById.get(id);
		profileSelection = host ? recommendRackProfile(host).id : '';
		placementError = '';
	}

	function placeDevice() {
		const host = candidates.find(({ id }) => id === hostSelection);
		if (!host || !writable || pending) return;
		const profile = selectedProfile ?? recommendRackProfile(host);
		for (let unit = 1; unit + profile.units - 1 <= rack.units; unit++) {
			if (!canPlaceRackDevice(rack, unit, profile.units)) continue;
			rack.devices.push({
				host_id: host.id,
				unit,
				units: profile.units,
				profile: profile.id,
				management_host_id: null
			});
			selectHost('');
			return;
		}
		placementError = 'There is no free space for this device.';
	}

	function moveDevice(id: string, unit: number) {
		if (!writable || pending) return;
		const device = rack.devices.find(({ host_id }) => host_id === id);
		if (device && canPlaceRackDevice(rack, unit, device.units, id)) {
			device.unit = unit;
			placementError = '';
		}
	}

	function selectDevice(id: string) {
		const panel = document.getElementById(`rack-device-${id}`);
		if (panel instanceof HTMLDetailsElement) {
			panel.open = true;
			panel.querySelector('summary')?.focus();
		}
	}
</script>

<GenericModal
	isOpen={true}
	title={creating ? 'Create rack' : writable ? 'Edit rack' : 'Rack details'}
	size="wide"
	onClose={() => {
		if (!pending) onClose();
	}}
	preventCloseOnClickOutside={writable}
>
	<form
		class="space-y-5 p-6"
		onsubmit={(event) => {
			event.preventDefault();
			if (writable && !pending) onSave();
		}}
	>
		{#if error}<p class="text-sm text-danger" role="alert">{error}</p>{/if}
		<fieldset disabled={pending || !writable} class="grid grid-cols-[minmax(0,1fr)_6rem] gap-3">
			<label class="grid gap-1 text-sm">
				Rack name
				<input class="input-field min-w-0" bind:value={rack.name} required maxlength="100" />
			</label>
			<label class="grid gap-1 text-sm">
				Height (U)
				<input
					class="input-field min-w-0"
					type="number"
					bind:value={rack.units}
					min="1"
					max="60"
					required
				/>
			</label>
		</fieldset>

		<div class="grid items-start gap-5 lg:grid-cols-[minmax(0,1.05fr)_minmax(0,1fr)]">
			<div class="min-w-0 space-y-2">
				{#if writable && !pending && rack.devices.length}
					<p class="text-xs text-secondary">Drag a device to move it, or edit its Unit field.</p>
				{/if}
				<div class="max-h-[55vh] overflow-auto rounded-lg" data-rack-scroll>
					<RackDiagram
						{rack}
						{nameOf}
						editable={writable && !pending}
						onSelect={selectDevice}
						onMove={moveDevice}
					/>
				</div>
			</div>
			<div class="min-w-0 space-y-4">
				{#if writable}
					<fieldset
						disabled={pending}
						class="border-border space-y-3 rounded-lg border bg-(--color-bg-surface) p-3"
					>
						<legend class="px-1 text-sm font-medium">Place a device</legend>
						{#if hostsFailed}
							<p class="text-sm text-secondary">Could not load site inventory.</p>
						{/if}
						{#if virtualHints.length}
							<label class="flex items-center gap-2 text-sm text-secondary">
								<input
									class="checkbox-card"
									type="checkbox"
									checked={showVirtualHints}
									onchange={(event) => {
										showVirtualHints = event.currentTarget.checked;
										if (!showVirtualHints && virtualHints.some(({ id }) => id === hostSelection)) {
											selectHost('');
										}
									}}
								/>
								Review {virtualHints.length} possible virtual devices
							</label>
						{/if}
						<label class="grid gap-1 text-sm">
							Inventory device
							<select
								class="input-field min-w-0"
								value={hostSelection}
								disabled={hostsPending}
								onchange={(event) => selectHost(event.currentTarget.value)}
							>
								<option value="">{hostsPending ? 'Loading devices…' : 'Choose device'}</option>
								{#each candidates as host (host.id)}
									<option value={host.id}>{inventoryLabel(host)}</option>
								{/each}
							</select>
						</label>
						{#if selectedProfile}
							<div class="h-9" aria-hidden="true">
								<RackFaceplate profile={selectedProfile} label={selectedProfile.label} />
							</div>
							<p class="text-xs text-secondary">
								{selectedProfile.label} · {selectedProfile.units} U
							</p>
						{/if}
						<details>
							<summary class="cursor-pointer text-sm font-medium">Browse device library</summary>
							<div class="mt-2 max-h-80 space-y-3 overflow-auto pr-1">
								{#each rackProfileGroups as group (group.name)}
									<div>
										<h3 class="mb-1 text-xs font-medium text-secondary">{group.name}</h3>
										<div class="grid grid-cols-2 gap-2">
											{#each group.profiles as profile (profile.id)}
												<button
													type="button"
													class="border-border rounded-md border p-1.5 text-left hover:bg-(--color-bg-surface-hover) aria-pressed:border-blue-500 aria-pressed:ring-1 aria-pressed:ring-blue-500"
													aria-pressed={profileSelection === profile.id}
													onclick={() => {
														profileSelection = profile.id;
														placementError = '';
													}}
												>
													<span class="block h-8" aria-hidden="true"
														><RackFaceplate {profile} /></span
													>
													<span class="mt-1 block text-xs">{profile.label} · {profile.units} U</span
													>
												</button>
											{/each}
										</div>
									</div>
								{/each}
							</div>
						</details>
						{#if placementError}<p class="text-sm text-danger" role="alert">
								{placementError}
							</p>{/if}
						<button
							class="btn-secondary"
							type="button"
							disabled={!hostSelection}
							onclick={placeDevice}>Place device</button
						>
					</fieldset>
				{/if}

				<div class="space-y-2">
					<h3 class="text-sm font-medium">Placed devices</h3>
					{#each rack.devices as device (device.host_id)}
						{@const suggestedId = suggestedController(device.host_id)}
						{@const profileId = rackProfile(device.profile)?.id ?? device.profile ?? ''}
						<details
							id={`rack-device-${device.host_id}`}
							class="border-border rounded-lg border bg-(--color-bg-surface) p-3"
						>
							<summary class="cursor-pointer text-sm">
								{nameOf(device.host_id)}
								<span class="text-xs text-secondary">· U{device.unit} · {device.units} U</span>
							</summary>
							<div class="mt-3 flex flex-wrap gap-2">
								{#if hostsById.has(device.host_id)}
									<button
										class="btn-secondary"
										type="button"
										onclick={() => navigateToEntity('Host', device.host_id)}>Open host</button
									>
								{/if}
								{#if device.management_host_id && hostsById.has(device.management_host_id)}
									{@const managementId = device.management_host_id}
									<button
										class="btn-secondary"
										type="button"
										onclick={() => navigateToEntity('Host', managementId)}>Management</button
									>
								{/if}
							</div>
							{#if writable}
								<fieldset disabled={pending} class="mt-3 grid grid-cols-2 gap-2">
									<label class="grid gap-1 text-xs"
										>Unit <input
											class="input-field min-w-0"
											type="number"
											bind:value={device.unit}
											min="1"
											max={rack.units}
											required
										/></label
									>
									<label class="grid gap-1 text-xs"
										>Height (U) <input
											class="input-field min-w-0"
											type="number"
											bind:value={device.units}
											min="1"
											max={rack.units}
											required
										/></label
									>
									<label class="col-span-2 grid gap-1 text-xs">
										Faceplate
										<select
											class="input-field min-w-0"
											value={profileId}
											onchange={(event) => (device.profile = event.currentTarget.value || null)}
										>
											<option value="">Custom</option>
											{#if profileId && !rackProfile(profileId)}<option value={profileId}
													>{profileId}</option
												>{/if}
											{#each rackProfileGroups as group (group.name)}
												<optgroup label={group.name}>
													{#each group.profiles as profile (profile.id)}<option value={profile.id}
															>{profile.label}</option
														>{/each}
												</optgroup>
											{/each}
										</select>
									</label>
									<label class="col-span-2 grid gap-1 text-xs">
										Management controller
										<select class="input-field min-w-0" bind:value={device.management_host_id}>
											<option value={null}>None</option>
											{#if device.management_host_id && !controllers.some(({ id }) => id === device.management_host_id)}
												<option value={device.management_host_id}
													>{nameOf(device.management_host_id)}</option
												>
											{/if}
											{#each controllers as controller (controller.id)}
												<option value={controller.id}
													>{hostDisplayName(controller)}{controller.id === suggestedId
														? ' · Suggested'
														: ''}</option
												>
											{/each}
										</select>
									</label>
									<button
										class="btn-secondary col-span-2 justify-self-start"
										type="button"
										onclick={() => {
											rack.devices = rack.devices.filter(
												({ host_id }) => host_id !== device.host_id
											);
										}}>Remove device</button
									>
								</fieldset>
							{/if}
						</details>
					{:else}
						<p class="text-sm text-secondary">This rack is empty.</p>
					{/each}
				</div>
			</div>
		</div>

		<div class="flex justify-end gap-2">
			<button class="btn-secondary" type="button" disabled={pending} onclick={onClose}
				>{writable ? 'Cancel' : 'Close'}</button
			>
			{#if writable}<button class="btn-primary" disabled={pending}
					>{creating ? 'Create rack' : 'Save rack'}</button
				>{/if}
		</div>
	</form>
</GenericModal>
