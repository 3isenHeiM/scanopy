<script lang="ts">
	import type { components } from '#lib/api/schema';
	import { rackProfile } from './device-library';
	import { RACK_COLUMNS } from './faceplate-catalog';
	import RackFaceplate from './RackFaceplate.svelte';

	let {
		rack,
		nameOf,
		onSelect
	}: {
		rack: components['schemas']['Rack'];
		nameOf: (id: string) => string;
		onSelect: (id: string) => void;
	} = $props();
	let units = $derived(
		Number.isInteger(rack.units) && rack.units >= 1 && rack.units <= 60 ? rack.units : 0
	);
</script>

{#if units}
	<figure class="frame" aria-label={`${rack.name || 'New rack'} rack elevation`}>
		<figcaption class="frame-header">
			<span>{rack.name || 'New rack'}</span>
			<span class="capacity">{units} U</span>
		</figcaption>
		<div class="rack-bay" style:grid-template-rows={`repeat(${units}, 1.65rem)`}>
			{#each Array.from({ length: units }, (_, index) => units - index) as unit (unit)}
				<span class="rail left" style:grid-row={units - unit + 1} aria-hidden="true">{unit}</span>
				<span class="slot" style:grid-row={units - unit + 1} aria-hidden="true"></span>
				<span class="rail right" style:grid-row={units - unit + 1} aria-hidden="true">{unit}</span>
			{/each}
			{#each rack.devices as device (device.host_id)}
				{@const start = units - device.unit - device.units + 2}
				{@const profile = rackProfile(device.profile)}
				{#if start > 0 && device.unit > 0 && device.units > 0}
					<button
						class="mounted"
						type="button"
						style:grid-row={`${start} / span ${device.units}`}
						style:width={`${((profile?.colSpan ?? RACK_COLUMNS) / RACK_COLUMNS) * 100}%`}
						aria-label={`${nameOf(device.host_id)}, rack unit ${device.unit}, ${device.units} U`}
						title={nameOf(device.host_id)}
						onclick={() => onSelect(device.host_id)}
					>
						<RackFaceplate {profile} label={nameOf(device.host_id)} />
					</button>
				{/if}
			{/each}
		</div>
		<div class="frame-foot" aria-hidden="true"></div>
	</figure>
{/if}

<style>
	.frame {
		margin: 0;
		overflow: hidden;
		border: 1px solid #394554;
		border-radius: 0.55rem;
		background: #151d29;
		box-shadow:
			0 8px 18px #070d1724,
			inset 0 0 0 3px #202a39;
		color: #e2e8f0;
	}
	.frame-header {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 0.65rem;
		min-width: 0;
		padding: 0.65rem 0.8rem;
		border-bottom: 1px solid #0a111c;
		background: linear-gradient(180deg, #303b4b, #202a37);
		font-size: 0.82rem;
		font-weight: 600;
	}
	.frame-header span:first-child {
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}
	.capacity,
	.rail {
		font-family: ui-monospace, monospace;
		font-variant-numeric: tabular-nums;
	}
	.capacity {
		flex-shrink: 0;
		color: #a7b6c8;
	}
	.rack-bay {
		display: grid;
		grid-template-columns: 2rem minmax(0, 1fr) 2rem;
		margin: 0.35rem 0.35rem 0;
		background: #0c131e;
	}
	.rail {
		position: relative;
		display: grid;
		place-items: center;
		border-bottom: 1px solid #171f2d;
		background: linear-gradient(90deg, #273140, #394556, #26303e);
		color: #bec9d6;
		font-size: 0.62rem;
	}
	.rail.left {
		grid-column: 1;
		padding-right: 0.25rem;
	}
	.rail.right {
		grid-column: 3;
		padding-left: 0.25rem;
	}
	.rail::after {
		position: absolute;
		top: 50%;
		width: 0.2rem;
		height: 0.2rem;
		transform: translateY(-50%);
		border-radius: 50%;
		background: #080d15;
		content: '';
	}
	.left::after {
		right: 0.16rem;
	}
	.right::after {
		left: 0.16rem;
	}
	.slot {
		grid-column: 2;
		border-bottom: 1px solid #253142;
		box-shadow:
			inset 12px 0 12px -12px #000b,
			inset -12px 0 12px -12px #000b;
	}
	.mounted {
		z-index: 1;
		grid-column: 2;
		min-width: 0;
		padding: 1px 2px;
		text-align: left;
	}
	.mounted:is(:hover, :focus-visible) {
		z-index: 2;
		outline: 1px solid #93c5fd;
		outline-offset: -2px;
	}
	.frame-foot {
		height: 0.45rem;
	}
</style>
