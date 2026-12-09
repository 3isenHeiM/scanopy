<script lang="ts">
	import { useCan } from '#lib/features/auth/access.ts';
	import { hostDisplayName } from '#lib/features/hosts/host-display-name.ts';
	import { useHostSummariesQuery } from '#lib/features/hosts/queries.ts';
	import { useInterfacesByIds } from '#lib/features/interfaces/queries.ts';
	import CollapsibleCard from '#lib/shared/components/data/CollapsibleCard.svelte';
	import { navigateToEntity } from '#lib/shared/stores/modal-registry.ts';
	import type { Vlan } from '../types/base';

	let { vlan }: { vlan: Vlan } = $props();
	let expanded = $state(false);
	const can = useCan();
	let canRead = $derived(can('Host', 'Read', vlan.site_id));
	const interfaces = useInterfacesByIds(() => expanded && canRead ? vlan.interface_ids ?? [] : []);
	let portOwners = $derived([...new Set((interfaces.data ?? []).map((port) => port.host_id))].sort());
	let subnets = $derived(new Set(vlan.subnet_ids ?? []));
	const hosts = useHostSummariesQuery(() => ({
		site_id: vlan.site_id,
		enabled: expanded && canRead && (subnets.size > 0 || portOwners.length > 0)
	}));
	let members = $derived.by(() => {
		const native = new Set<string>();
		const trunk = new Set<string>();
		for (const port of interfaces.data ?? []) {
			if (port.native_vlan_id === vlan.id) native.add(port.host_id);
			if (port.vlan_ids?.includes(vlan.id)) trunk.add(port.host_id);
		}
		return (hosts.data?.items ?? [])
			.filter((host) => host.site_id === vlan.site_id)
			.flatMap((host) => {
				const addresses = host.ip_addresses
					.filter((address) => subnets.has(address.subnet_id))
					.map((address) => address.ip_address);
				const evidence = [
					addresses.length ? addresses.join(', ') : null,
					native.has(host.id) ? 'Native interface' : null,
					trunk.has(host.id) ? 'Tagged trunk' : null
				].filter(Boolean);
				return evidence.length ? [{ host, evidence }] : [];
			});
	});
</script>

{#if canRead}
	<CollapsibleCard title="Devices on this VLAN" bind:expanded>
		{#if expanded}
			{#if interfaces.isError || hosts.isError}
				<p class="text-sm text-secondary">Device membership could not be loaded.</p>
			{:else if (vlan.interface_ids?.length && interfaces.isPending) || ((subnets.size || portOwners.length) && hosts.isPending)}
				<p class="text-sm text-secondary">Loading VLAN devices…</p>
			{:else if members.length}
				<ul class="divide-y divide-border">
					{#each members as { host, evidence } (host.id)}
						<li class="flex flex-wrap items-baseline gap-x-3 py-1.5">
							<button class="text-left text-sm text-primary hover:underline" type="button"
								onclick={() => navigateToEntity('Host', host.id)}>{hostDisplayName(host)}</button>
							<span class="text-xs text-secondary">{evidence.join(' · ')}</span>
						</li>
					{/each}
				</ul>
			{:else}
				<p class="text-sm text-secondary">No devices have been associated with this VLAN.</p>
			{/if}
		{/if}
	</CollapsibleCard>
{/if}
