<script lang="ts">
	import { createMutation, createQuery, useQueryClient } from '@tanstack/svelte-query';
	import { Edit, Eye, Trash2 } from '@lucide/svelte';
	import { v4 as uuidv4 } from 'uuid';
	import { apiClient, type components } from '#lib/api/client.ts';
	import { unwrapData } from '#lib/api/query-helpers.ts';
	import { queryKeys } from '#lib/api/query-client.ts';
	import { useCan } from '#lib/features/auth/access.ts';
	import { useHostSummariesQuery } from '#lib/features/hosts/queries.ts';
	import { useSitesQuery } from '#lib/features/sites/queries.ts';
	import DataControls from '#lib/shared/components/data/DataControls.svelte';
	import CreateButton from '#lib/shared/components/data/controls/CreateButton.svelte';
	import { listPageState } from '#lib/shared/components/data/listPage.svelte.ts';
	import type { FieldConfig, RowAction, TableDefaults } from '#lib/shared/components/data/types.ts';
	import Loading from '#lib/shared/components/feedback/Loading.svelte';
	import EmptyState from '#lib/shared/components/layout/EmptyState.svelte';
	import GenericModal from '#lib/shared/components/layout/GenericModal.svelte';
	import LoadFailedState from '#lib/shared/components/layout/LoadFailedState.svelte';
	import type { TabProps } from '#lib/shared/types.ts';
	import RackEditor from './RackEditor.svelte';

	type RackLayout = components['schemas']['RackLayout'];
	type Rack = components['schemas']['Rack'];
	type RackField = 'name' | 'units' | 'devices' | 'free_units';

	let { isActive = false }: TabProps = $props();
	const can = useCan();
	const queryClient = useQueryClient();
	const page = listPageState(() => isActive);
	const sites = useSitesQuery({ enabled: () => isActive });
	let siteSelection = $state('');
	let siteChoices = $derived((sites.data ?? []).filter((site) => can('Host', 'Read', site.id)));
	let siteId = $derived(
		siteChoices.find((site) => site.id === siteSelection)?.id ?? siteChoices[0]?.id ?? ''
	);
	let writable = $derived(Boolean(siteId) && can('Host', 'Write', siteId));
	let editor = $state<{
		layout: RackLayout;
		rackIndex: number;
		siteId: string;
		creating: boolean;
	} | null>(null);
	let error = $state('');
	let editorError = $state('');
	let showSwitchForm = $state(false);
	let switchName = $state('');
	let switchPorts = $state<number | undefined>(8);
	let switchError = $state('');

	const layout = createQuery(() => ({
		queryKey: ['rack-layout', siteId] as const,
		enabled: isActive && Boolean(siteId),
		queryFn: async ({ queryKey: [, id] }) =>
			unwrapData(
				await apiClient.GET('/api/v1/sites/{id}/rack-layout', { params: { path: { id } } })
			)
	}));
	const hosts = useHostSummariesQuery(() => ({
		site_id: editor?.siteId ?? siteId,
		enabled: isActive && !!editor
	}));
	let siteHosts = $derived(
		(hosts.data?.items ?? []).filter((host) => host.site_id === editor?.siteId)
	);
	let placed = $derived(
		new Set(editor?.layout.racks.flatMap((rack) => rack.devices.map((device) => device.host_id)))
	);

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
		mutationFn: async ({
			name,
			count,
			site_id
		}: {
			name: string;
			count: number;
			site_id: string;
		}) =>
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

	function freeUnits(rack: Rack) {
		return rack.units - rack.devices.reduce((used, device) => used + device.units, 0);
	}

	const fields: FieldConfig<Rack, RackField>[] = [
		{
			orderField: 'name',
			label: 'Name',
			type: 'string',
			getValue: (rack) => rack.name,
			groupable: false
		},
		{
			orderField: 'units',
			label: 'Height',
			type: 'string',
			getValue: (rack) => `${rack.units} U`,
			groupable: false
		},
		{
			orderField: 'devices',
			label: 'Devices',
			type: 'string',
			getValue: (rack) => String(rack.devices.length),
			groupable: false
		},
		{
			orderField: 'free_units',
			label: 'Free space',
			type: 'string',
			getValue: (rack) => `${freeUnits(rack)} U`,
			groupable: false
		}
	];
	const defaults: TableDefaults<RackField> = { sort: { field: 'name', direction: 'asc' } };
	let table = $derived.by(() => {
		const { limit, offset, list } = page.params();
		const search = (list?.get('search') ?? '').toLocaleLowerCase();
		const direction = list?.get('order_direction') === 'desc' ? -1 : 1;
		const order = list?.get('order_by') ?? 'name';
		const results = (layout.data?.racks ?? [])
			.filter((rack) => rack.name.toLocaleLowerCase().includes(search))
			.sort((a, b) => {
				const delta =
					order === 'units'
						? a.units - b.units
						: order === 'devices'
							? a.devices.length - b.devices.length
							: order === 'free_units'
								? freeUnits(a) - freeUnits(b)
								: a.name.localeCompare(b.name);
				return delta * direction || a.id.localeCompare(b.id);
			});
		const start = Math.min(offset, Math.max(0, Math.floor((results.length - 1) / limit) * limit));
		return {
			items: results.slice(start, start + limit),
			pagination: {
				limit,
				offset: start,
				total_count: results.length,
				has_more: start + limit < results.length
			}
		};
	});

	function openRack(rack?: Rack) {
		if (!layout.data || (!rack && !writable)) return;
		const snapshot = structuredClone(layout.data);
		const rackIndex = rack
			? snapshot.racks.findIndex(({ id }) => id === rack.id)
			: snapshot.racks.length;
		if (rackIndex < 0) return;
		if (!rack) snapshot.racks.push({ id: uuidv4(), name: '', units: 42, devices: [] });
		editorError = '';
		editor = { layout: snapshot, rackIndex, siteId, creating: !rack };
	}

	async function saveRack() {
		if (!editor || editor.siteId !== siteId || !writable || saveLayout.isPending) return;
		const body = $state.snapshot(editor.layout);
		const rack = body.racks[editor.rackIndex];
		rack.name = rack.name.trim();
		if (!rack.name) {
			editorError = 'Enter a rack name.';
			return;
		}
		editorError = '';
		try {
			await saveLayout.mutateAsync({ id: siteId, body });
			editor = null;
		} catch (cause) {
			editorError = cause instanceof Error ? cause.message : 'Could not save the rack.';
			await layout.refetch();
		}
	}

	function selectSite(id: string) {
		siteSelection = id;
		page.onPageChange(1, page.params().limit);
		error = '';
	}

	async function deleteRack(rack: Rack) {
		if (
			!layout.data ||
			!writable ||
			saveLayout.isPending ||
			!confirm(`Delete rack “${rack.name}”?`)
		)
			return;
		error = '';
		try {
			await saveLayout.mutateAsync({
				id: siteId,
				body: { ...layout.data, racks: layout.data.racks.filter(({ id }) => id !== rack.id) }
			});
		} catch (cause) {
			error = cause instanceof Error ? cause.message : 'Could not delete the rack.';
			await layout.refetch();
		}
	}

	function rackActions(rack: Rack): RowAction[] {
		const open = {
			label: writable ? 'Edit rack' : 'View rack',
			icon: writable ? Edit : Eye,
			isOpen: true,
			onClick: () => openRack(rack)
		};
		return writable
			? [
					open,
					{
						label: 'Delete rack',
						icon: Trash2,
						tone: 'danger',
						isDelete: true,
						onClick: () => void deleteRack(rack)
					}
				]
			: [open];
	}

	async function addSwitch(event: SubmitEvent) {
		event.preventDefault();
		if (!writable || !switchName.trim() || switchPorts === undefined || createSwitch.isPending)
			return;
		switchError = '';
		try {
			await createSwitch.mutateAsync({
				name: switchName.trim(),
				count: switchPorts,
				site_id: siteId
			});
			showSwitchForm = false;
		} catch (cause) {
			switchError = cause instanceof Error ? cause.message : 'Could not add the switch.';
		}
	}

	function openSwitchForm() {
		switchName = '';
		switchPorts = 8;
		switchError = '';
		showSwitchForm = true;
	}
</script>

{#snippet toolbarActions()}
	<div class="flex flex-wrap items-center gap-2">
		<select
			class="input-field toolbar-control"
			aria-label="Site"
			value={siteId}
			onchange={(event) => selectSite(event.currentTarget.value)}
		>
			{#each siteChoices as site (site.id)}
				<option value={site.id}>{site.name}</option>
			{/each}
		</select>
		{#if writable}
			<button class="btn-secondary toolbar-control" type="button" onclick={openSwitchForm}
				>Add unmanaged switch</button
			>
			<CreateButton label="Create rack" onclick={() => openRack()} />
		{/if}
	</div>
{/snippet}

{#if sites.isError && !sites.data}
	<LoadFailedState onRetry={() => void sites.refetch()} />
{:else if sites.isPending || (siteId && layout.isPending && !layout.data)}
	<Loading />
{:else if !siteId}
	<EmptyState title="No sites available" subtitle="" />
{:else if layout.isError && !layout.data}
	<LoadFailedState onRetry={() => void layout.refetch()} />
{:else}
	{#if error}<p class="mb-3 text-sm text-red-600 dark:text-red-400" role="alert">{error}</p>{/if}
	<DataControls
		title="Racks"
		entityLabel="Racks"
		{toolbarActions}
		items={table.items}
		{fields}
		{defaults}
		getItemId={(rack) => rack.id}
		getActions={rackActions}
		storageKey="scanopy-racks-table-state"
		serverPagination={table.pagination}
		onPageChange={page.onPageChange}
		onQueryChange={page.onQueryChange}
		serverQuery={{ stale: false, tags: false }}
	/>
{/if}

{#if editor && editor.layout.racks[editor.rackIndex]}
	<RackEditor
		bind:rack={editor.layout.racks[editor.rackIndex]}
		creating={editor.creating}
		writable={editor.siteId === siteId && writable}
		pending={saveLayout.isPending}
		{siteHosts}
		{placed}
		hostsPending={hosts.isPending}
		hostsFailed={hosts.isError}
		error={editorError}
		onSave={saveRack}
		onClose={() => (editor = null)}
	/>
{/if}

<GenericModal
	title="Add unmanaged switch"
	size="sm"
	isOpen={showSwitchForm}
	onClose={() => {
		if (!createSwitch.isPending) showSwitchForm = false;
	}}
>
	<form class="grid gap-4 p-6" onsubmit={addSwitch}>
		<label class="grid gap-1 text-sm">
			Switch name
			<input class="input-field" bind:value={switchName} required maxlength="100" />
		</label>
		<label class="grid gap-1 text-sm">
			Ethernet ports
			<input
				class="input-field"
				type="number"
				bind:value={switchPorts}
				min="1"
				max="128"
				required
			/>
		</label>
		{#if switchError}<p class="text-sm text-red-600 dark:text-red-400" role="alert">
				{switchError}
			</p>{/if}
		<div class="flex justify-end gap-2">
			<button
				class="btn-secondary"
				type="button"
				disabled={createSwitch.isPending}
				onclick={() => (showSwitchForm = false)}>Cancel</button
			>
			<button class="btn-primary" disabled={createSwitch.isPending}>Add switch</button>
		</div>
	</form>
</GenericModal>
