<script lang="ts">
	// SPDX-License-Identifier: MIT
	// Copyright (c) 2026 Remy Jardinet
	// Adapted from Pouzor/homelable frontend/src/rack/components/Faceplate.tsx at e34dfb6.
	// License distributed at /licenses/homelable-MIT.txt.
	import { RACK_COLUMNS, type FaceplateTemplate } from './faceplate-catalog';

	let { profile, label = '' }: { profile?: FaceplateTemplate; label?: string } = $props();
	const unitHeight = 24;
	const rackWidth = 456;
	const portRecess = '#0b0e13';
	const portBezel = '#656f7c';

	let clientWidth = $state(0);
	let clientHeight = $state(0);
	let designWidth = $derived((rackWidth * (profile?.colSpan ?? RACK_COLUMNS)) / RACK_COLUMNS);
	let width = $derived(clientWidth || designWidth);
	let height = $derived(clientHeight || unitHeight * (profile?.uHeight ?? 1));
	let panel = $derived(profile?.elements.find((element) => element.kind === 'panel'));
	let panelFill = $derived(panel?.fill ?? '#30363d');
	let nameBand = $derived(profile?.labelBox ?? { x: 0.06, w: 0.88, y: 0.5 });
	let nameY = $derived((nameBand.y ?? 0.5) * height);
	let ledRadius = $derived(Math.min(3, width * 0.04, height * 0.125));
	let ledX = $derived(6 + ledRadius);
	let nameX = $derived(Math.max(nameBand.x * width, profile?.statusLed ? ledX + ledRadius + 3 : 6));
	let nameWidth = $derived(Math.max(0, (nameBand.x + nameBand.w) * width - nameX));
	// Narrow library cards shrink the sockets with their horizontal spacing. In
	// the rack, their size stays consistent across different device heights.
	let portWidth = $derived(
		unitHeight * 0.3 * Math.min(1, width / designWidth, height / unitHeight)
	);
	let portStroke = $derived(portWidth * 0.125);

	function labelInk(fill: string) {
		const hex = /^#([0-9a-f]{3}|[0-9a-f]{6})$/i.exec(fill)?.[1];
		if (!hex) return '#f0f6fc';
		const rgb = hex.length === 3 ? hex.replace(/./g, (digit) => digit + digit) : hex;
		const [red, green, blue] = [0, 2, 4].map((offset) => {
			const channel = Number.parseInt(rgb.slice(offset, offset + 2), 16) / 255;
			return channel <= 0.04045 ? channel / 12.92 : ((channel + 0.055) / 1.055) ** 2.4;
		});
		const luminance = 0.2126 * red + 0.7152 * green + 0.0722 * blue;
		if (luminance < 0.16) return '#f0f6fc';
		return luminance >= 0.179 ? '#000' : '#fff';
	}

	function rj45Path(width: number, height: number) {
		const notchWidth = width * 0.4;
		const notchHeight = height * 0.4;
		const shoulder = (width - notchWidth) / 2;
		return `M ${-width / 2} ${-height / 2 + notchHeight} h ${shoulder} v ${-notchHeight}
			h ${notchWidth} v ${notchHeight} h ${shoulder} v ${height - notchHeight} h ${-width} Z`;
	}
</script>

<span class="faceplate" bind:clientWidth bind:clientHeight aria-hidden="true">
	<svg viewBox={`0 0 ${width} ${height}`} preserveAspectRatio="none">
		<rect
			x={0.5}
			y={0.5}
			width={width - 1}
			height={height - 1}
			rx={2}
			fill={panelFill}
			stroke={panel?.stroke ?? '#0d1117'}
		/>
		<g fill="#0d1117" opacity={0.55}>
			<rect x={1.5} y={height * 0.3} width={2.5} height={height * 0.4} rx={1} />
			<rect x={width - 4} y={height * 0.3} width={2.5} height={height * 0.4} rx={1} />
		</g>

		{#each profile?.elements ?? [] as element (element)}
			{#if element.kind === 'vents' || element.kind === 'bays'}
				{@const bay = element.kind === 'bays'}
				{@const cellWidth = (element.w * width) / element.cols}
				{@const cellHeight = (element.h * height) / element.rows}
				{@const gapX = bay ? Math.min(1, cellWidth * 0.15) : cellWidth * 0.15}
				{@const gapY = bay ? Math.min(1, cellHeight * 0.15) : cellHeight * 0.15}
				<g
					fill={element.fill ?? (bay ? '#1b1f26' : '#141922')}
					stroke={bay ? '#0d1117' : undefined}
					stroke-width={0.5}
				>
					{#each Array.from({ length: element.cols * element.rows }, (_, index) => index) as index (index)}
						<rect
							x={element.x * width + (index % element.cols) * cellWidth + gapX}
							y={element.y * height + Math.floor(index / element.cols) * cellHeight + gapY}
							width={cellWidth - gapX * 2}
							height={cellHeight - gapY * 2}
							rx={bay ? Math.max(1.5, Math.min(cellWidth, cellHeight) * 0.14) : 1}
						/>
					{/each}
				</g>
			{:else if element.kind === 'strip'}
				<rect
					x={element.x * width}
					y={element.y * height}
					width={element.w * width}
					height={element.h * height}
					rx={2}
					fill={element.fill}
				/>
			{:else if element.kind === 'outlets'}
				{@const slotWidth = (element.w * width) / element.count}
				{@const outletWidth = Math.min(slotWidth * 0.72, element.h * height * 0.9)}
				{@const outletHeight = Math.min(element.h * height, outletWidth * 0.85)}
				{@const pinWidth = outletWidth * 0.12}
				{@const pinHeight = outletHeight * 0.3}
				<g transform={`translate(${element.x * width} ${(element.y + element.h / 2) * height})`}>
					{#each Array.from({ length: element.count }, (_, index) => index) as index (index)}
						<g transform={`translate(${slotWidth * (index + 0.5)} 0)`}>
							<rect
								x={-outletWidth / 2}
								y={-outletHeight / 2}
								width={outletWidth}
								height={outletHeight}
								rx={1.5}
								fill={portRecess}
								stroke="#4b535e"
								stroke-width={0.8}
							/>
							{#each [-0.26, 0, 0.26] as offset (offset)}
								<rect
									x={outletWidth * offset - pinWidth / 2}
									y={-pinHeight / 2}
									width={pinWidth}
									height={pinHeight}
									fill="#4b535e"
								/>
							{/each}
						</g>
					{/each}
				</g>
			{/if}
		{/each}

		{#if profile?.statusLed}
			<circle cx={ledX} cy={nameY} r={ledRadius} fill="#8b949e" />
		{/if}

		{#each profile?.ports ?? [] as port (port)}
			{@const jackWidth = port.type === 'rj45' ? portWidth : portWidth * 1.15}
			{@const jackHeight = portWidth * (port.type === 'rj45' ? 0.92 : 0.62)}
			<g transform={`translate(${port.x * width} ${port.y * height})`}>
				{#if port.type === 'rj45'}
					<path
						d={rj45Path(jackWidth, jackHeight)}
						fill={portRecess}
						stroke={portBezel}
						stroke-width={portStroke}
						stroke-linejoin="round"
					/>
				{:else}
					<rect
						x={-jackWidth / 2}
						y={-jackHeight / 2}
						width={jackWidth}
						height={jackHeight}
						rx={1}
						fill={portRecess}
						stroke={portBezel}
						stroke-width={portStroke}
					/>
					<rect
						x={-jackWidth * 0.32}
						y={-jackHeight * 0.2}
						width={jackWidth * 0.64}
						height={jackHeight * 0.22}
						fill={portBezel}
						opacity={0.65}
					/>
				{/if}
				<title>{`${port.label} · ${port.type}`}</title>
			</g>
		{/each}
	</svg>
	{#if label}
		<span
			class="faceplate-name"
			style:left={`${nameX}px`}
			style:width={`${nameWidth}px`}
			style:top={`${nameY}px`}
			style:font-size={`${Math.max(8, Math.min(11, height * 0.42))}px`}
			style:color={labelInk(panelFill)}>{label}</span
		>
	{/if}
</span>

<style>
	.faceplate {
		position: relative;
		display: block;
		width: 100%;
		height: 100%;
	}
	svg {
		display: block;
		width: 100%;
		height: 100%;
	}
	.faceplate-name {
		position: absolute;
		overflow: hidden;
		transform: translateY(-50%);
		font-family: inherit;
		font-weight: 400;
		line-height: 1.2;
		text-align: left;
		text-overflow: ellipsis;
		white-space: nowrap;
		pointer-events: none;
	}
</style>
