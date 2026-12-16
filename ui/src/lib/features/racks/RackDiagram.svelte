<script lang="ts">
	import { onDestroy } from 'svelte';
	import type { components } from '#lib/api/schema';
	import { rackProfile } from './device-library';
	import { RACK_COLUMNS } from './faceplate-catalog';
	import { canPlaceRackDevice, rackUnitAtOffset } from './rack-placement';
	import RackFaceplate from './RackFaceplate.svelte';

	type Device = components['schemas']['RackDevice'];
	type Point = { x: number; y: number };
	type Drag = {
		device: Device;
		pointerId: number;
		grabOffset: number;
		origin: Point;
		point: Point | null;
	};

	let {
		rack,
		nameOf,
		onSelect,
		editable = false,
		onMove
	}: {
		rack: components['schemas']['Rack'];
		nameOf: (id: string) => string;
		onSelect: (id: string) => void;
		editable?: boolean;
		onMove: (id: string, unit: number) => void;
	} = $props();

	let bay = $state<HTMLDivElement>();
	let drag = $state<Drag | null>(null);
	let previewUnit = $state<number | null>(null);
	let announcement = $state('');
	let scrollFrame: number | undefined;
	let suppressClick = false;
	let units = $derived(
		Number.isInteger(rack.units) && rack.units >= 1 && rack.units <= 60 ? rack.units : 0
	);
	let mounted = $derived(
		rack.devices
			.filter(({ unit, units: height }) => unit >= 1 && height >= 1 && unit + height - 1 <= units)
			.sort((a, b) => b.unit + b.units - (a.unit + a.units))
	);
	let previewValid = $derived(
		drag !== null &&
			previewUnit !== null &&
			canPlaceRackDevice(rack, previewUnit, drag.device.units, drag.device.host_id)
	);

	function rowOf(unit: number, height: number) {
		return `${units - unit - height + 2} / span ${height}`;
	}

	function plateWidth(device: Device) {
		return `${((rackProfile(device.profile)?.colSpan ?? RACK_COLUMNS) / RACK_COLUMNS) * 100}%`;
	}

	function scrollport() {
		return bay?.closest<HTMLElement>('[data-rack-scroll]');
	}

	function unitAt({ x, y }: Point, offset: number) {
		if (!bay) return null;
		const bounds = bay.getBoundingClientRect();
		const viewport = scrollport()?.getBoundingClientRect();
		if (x < bounds.left || x >= bounds.right) return null;
		if (viewport && (y < viewport.top || y >= viewport.bottom)) return null;
		const unit = rackUnitAtOffset(units, y - bounds.top, bounds.height);
		return unit === null ? null : unit - offset;
	}

	function scrollWhileDragging() {
		scrollFrame = undefined;
		const viewport = scrollport();
		if (!drag?.point || !viewport || !editable) return;
		const bounds = viewport.getBoundingClientRect();
		const { x, y } = drag.point;
		if (x < bounds.left || x >= bounds.right || y < bounds.top || y >= bounds.bottom) return;
		const edge = Math.min(42, bounds.height / 3);
		const delta = Math.max(0, y - (bounds.bottom - edge)) - Math.max(0, bounds.top + edge - y);
		const prior = viewport.scrollTop;
		viewport.scrollTop += delta / 4;
		if (viewport.scrollTop !== prior) {
			previewUnit = unitAt(drag.point, drag.grabOffset);
			scrollFrame = requestAnimationFrame(scrollWhileDragging);
		}
	}

	function startDrag(event: PointerEvent & { currentTarget: HTMLButtonElement }, device: Device) {
		suppressClick = false;
		if (!editable || drag || !event.isPrimary || event.button !== 0) return;
		const origin = { x: event.clientX, y: event.clientY };
		const grabbed = unitAt(origin, 0);
		if (grabbed === null) return;
		announcement = '';
		event.currentTarget.setPointerCapture(event.pointerId);
		drag = {
			device,
			pointerId: event.pointerId,
			grabOffset: grabbed - device.unit,
			origin,
			point: null
		};
	}

	function moveDrag(event: PointerEvent) {
		if (drag?.pointerId !== event.pointerId || !editable) return;
		const point = { x: event.clientX, y: event.clientY };
		if (!drag.point && Math.hypot(point.x - drag.origin.x, point.y - drag.origin.y) < 5) return;
		drag.point = point;
		previewUnit = unitAt(point, drag.grabOffset);
		if (scrollFrame === undefined) scrollFrame = requestAnimationFrame(scrollWhileDragging);
	}

	function clearDrag() {
		if (scrollFrame !== undefined) cancelAnimationFrame(scrollFrame);
		scrollFrame = undefined;
		drag = null;
		previewUnit = null;
	}

	function finishDrag(event: PointerEvent) {
		if (drag?.pointerId !== event.pointerId) return;
		const { device, point, grabOffset } = drag;
		clearDrag();
		if (!point || !editable) return;
		suppressClick = true;
		const unit = unitAt({ x: event.clientX, y: event.clientY }, grabOffset);
		if (unit === device.unit) return;
		if (unit !== null && canPlaceRackDevice(rack, unit, device.units, device.host_id)) {
			onMove(device.host_id, unit);
			announcement = `${nameOf(device.host_id)} moved to U${unit}.`;
		} else {
			announcement = 'Choose a free position within the rack.';
		}
	}

	function cancelDrag(event: PointerEvent) {
		if (drag?.pointerId !== event.pointerId) return;
		suppressClick = Boolean(drag.point);
		clearDrag();
	}

	onDestroy(clearDrag);
</script>

{#if units}
	<figure class="frame" aria-label={`${rack.name || 'New rack'} rack elevation`}>
		<figcaption class="frame-header">
			<span>{rack.name || 'New rack'}</span>
			<span class="capacity">{units} U</span>
		</figcaption>
		<div class="rack-bay" bind:this={bay} style:grid-template-rows={`repeat(${units}, 1.5rem)`}>
			<!-- Rails and external U labels adapted from Homelable RackFlowNode (MIT). -->
			<span class="rail left" style:grid-row={`1 / span ${units}`} aria-hidden="true"></span>
			<span class="rail right" style:grid-row={`1 / span ${units}`} aria-hidden="true"></span>
			{#each Array.from({ length: units }, (_, index) => units - index) as unit (unit)}
				<span class="unit" style:grid-row={units - unit + 1} aria-hidden="true">{unit}</span>
				<span class="slot" style:grid-row={units - unit + 1} aria-hidden="true"></span>
			{/each}
			{#each mounted as device (device.host_id)}
				{@const label = nameOf(device.host_id)}
				<button
					class="mounted"
					class:movable={editable}
					class:dragging={drag?.point && drag.device.host_id === device.host_id}
					type="button"
					style:grid-row={rowOf(device.unit, device.units)}
					style:width={plateWidth(device)}
					aria-label={`${label}, U${device.unit}, ${device.units} U high`}
					title={label}
					onpointerdown={(event) => startDrag(event, device)}
					onpointermove={moveDrag}
					onpointerup={finishDrag}
					onpointercancel={cancelDrag}
					onlostpointercapture={cancelDrag}
					onkeydown={(event) => {
						if (event.key === 'Escape' && drag) {
							event.stopPropagation();
							suppressClick = Boolean(drag.point);
							clearDrag();
						}
					}}
					onclick={(event) => {
						if (event.detail > 0 && suppressClick) {
							suppressClick = false;
							return;
						}
						onSelect(device.host_id);
					}}
				>
					<RackFaceplate profile={rackProfile(device.profile)} {label} />
				</button>
			{/each}
			{#if editable && drag?.point && previewUnit !== null && previewUnit >= 1 && previewUnit + drag.device.units - 1 <= units}
				<span
					class="drop-preview"
					class:invalid={!previewValid}
					style:grid-row={rowOf(previewUnit, drag.device.units)}
					style:width={plateWidth(drag.device)}
					aria-hidden="true">{previewValid ? `U${previewUnit}` : `U${previewUnit} occupied`}</span
				>
			{/if}
		</div>
	</figure>
	<p class="sr-only" aria-live="polite">{announcement}</p>
{/if}

<style>
	.frame {
		--unit-gutter: 1.375rem;
		--rail-width: 0.875rem;
		--frame-inset: 0.625rem;
		position: relative;
		isolation: isolate;
		max-width: 32.875rem;
		margin-inline: auto;
		padding: 0.5rem var(--frame-inset) var(--frame-inset) 0;
		color: var(--color-text-primary);
	}

	.frame::before {
		position: absolute;
		z-index: -1;
		inset: 0 0 0 var(--unit-gutter);
		border: 2px solid var(--color-border-input);
		border-radius: 0.375rem;
		background: var(--color-bg-elevated);
		content: '';
	}

	.frame-header {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: 0.5rem;
		margin-inline-start: calc(var(--unit-gutter) + var(--frame-inset));
		padding-block-end: 0.35rem;
		font-size: 0.75rem;
		font-weight: 600;
	}

	.frame-header span:first-child {
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	.capacity,
	.unit {
		color: var(--color-text-secondary);
		font-family: ui-monospace, monospace;
		font-variant-numeric: tabular-nums;
	}

	.capacity {
		flex-shrink: 0;
	}

	.rack-bay {
		display: grid;
		grid-template-columns:
			var(--unit-gutter) var(--frame-inset) var(--rail-width)
			minmax(0, 1fr) var(--rail-width);
	}

	.unit {
		grid-column: 1;
		align-self: center;
		padding-inline-end: 0.25rem;
		font-size: 0.625rem;
		text-align: right;
	}

	.rail {
		background-color: var(--color-border-input);
		background-image: repeating-linear-gradient(
			to bottom,
			color-mix(in srgb, var(--color-text-secondary) 55%, transparent) 0 2px,
			transparent 2px 8px
		);
	}

	.rail.left {
		grid-column: 3;
	}

	.rail.right {
		grid-column: 5;
	}

	.slot {
		grid-column: 4;
		border-top: 1px solid var(--color-border);
		background: var(--color-topology-bg);
	}

	.mounted,
	.drop-preview {
		grid-column: 4;
		min-width: 0;
	}

	.mounted {
		z-index: 1;
		padding-block: 1px;
		text-align: left;
		cursor: pointer;
	}

	.mounted.movable {
		touch-action: none;
		user-select: none;
		cursor: grab;
	}

	.mounted:is(:hover, :focus-visible) {
		outline: 2px solid var(--color-primary-500);
		outline-offset: -2px;
	}

	.mounted.dragging {
		opacity: 0.35;
		cursor: grabbing;
	}

	.drop-preview {
		z-index: 2;
		display: grid;
		place-items: center;
		border: 2px dashed var(--color-primary-600);
		border-radius: 0.25rem;
		background: color-mix(in srgb, var(--color-primary-500) 20%, var(--color-bg-elevated));
		font-size: 0.75rem;
		font-weight: 600;
		pointer-events: none;
	}

	.drop-preview.invalid {
		border-color: var(--color-red-500);
		background: color-mix(in srgb, var(--color-red-500) 20%, var(--color-bg-elevated));
	}
</style>
