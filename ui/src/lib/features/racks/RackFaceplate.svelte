<script lang="ts">
	import type { FaceplateTemplate } from './faceplate-catalog';

	let { profile, label = '' }: { profile?: FaceplateTemplate; label?: string } = $props();
	const pct = (value: number) => `${value * 100}%`;
	let panel = $derived(profile?.elements.find((element) => element.kind === 'panel'));
	let nameBand = $derived(profile?.labelBox ?? { x: 0.06, w: 0.88, y: 0.5 });
</script>

<div class="faceplate" style:--metal={panel?.fill ?? '#303846'}>
	{#each profile?.elements ?? [] as element}
		{#if element.kind !== 'panel'}
			<div
				class="artwork"
				class:strip={element.kind === 'strip'}
				aria-hidden="true"
				style:left={pct(element.x)}
				style:top={pct(element.y)}
				style:width={pct(element.w)}
				style:height={pct(element.h)}
				style:--recess={element.kind === 'outlets' ? '#090e15' : (element.fill ?? '#10151e')}
				style:--columns={element.kind === 'outlets'
					? element.count
					: element.kind === 'strip'
						? 1
						: element.cols}
				style:--rows={element.kind === 'vents' || element.kind === 'bays' ? element.rows : 1}
			>
				{#if element.kind === 'bays' || element.kind === 'vents'}
					{#each Array.from({ length: element.cols * element.rows }) as _}
						<span class:bay={element.kind === 'bays'}></span>
					{/each}
				{:else if element.kind === 'outlets'}
					{#each Array.from({ length: element.count }) as _}
						<span class="outlet"></span>
					{/each}
				{/if}
			</div>
		{/if}
	{/each}
	{#each profile?.ports ?? [] as port}
		<span
			class="port"
			class:ethernet={port.type === 'rj45'}
			style:left={pct(port.x)}
			style:top={pct(port.y)}
			aria-hidden="true"
		></span>
	{/each}
	{#if profile?.statusLed}
		<span class="indicator" style:top={pct(nameBand.y ?? 0.5)} aria-hidden="true"></span>
	{/if}
	{#if label}
		<span
			class="faceplate-name"
			style:left={pct(nameBand.x)}
			style:width={pct(nameBand.w)}
			style:top={pct(nameBand.y ?? 0.5)}>{label}</span
		>
	{/if}
</div>

<style>
	.faceplate {
		position: relative;
		width: 100%;
		height: 100%;
		overflow: hidden;
		border: 1px solid #0b111b;
		border-radius: 0.2rem;
		background: linear-gradient(180deg, #ffffff17, transparent 38%, #00000028), var(--metal);
		box-shadow:
			inset 0 1px #ffffff30,
			inset 0 -1px #00000066;
		color: #e2e8f0;
	}
	.artwork {
		position: absolute;
		display: grid;
		grid-template-columns: repeat(var(--columns), minmax(0, 1fr));
		grid-template-rows: repeat(var(--rows), minmax(0, 1fr));
		gap: 1px;
	}
	.artwork span,
	.strip {
		border-radius: 1px;
		background: var(--recess);
	}
	.artwork .bay,
	.artwork .outlet {
		border: 1px solid #0b1019;
		box-shadow: inset 0 1px #ffffff24;
	}
	.artwork .bay {
		border-bottom-color: #687485;
	}
	.artwork .outlet {
		margin: 1px 12%;
	}
	.port,
	.indicator {
		position: absolute;
		transform: translate(-50%, -50%);
	}
	.port {
		width: clamp(2px, 1.42%, 7px);
		height: 0.3rem;
		border: 1px solid #8894a6;
		border-radius: 1px;
		background: #090e16;
	}
	.port.ethernet {
		height: 0.34rem;
		border-top-width: 2px;
	}
	.indicator {
		left: 3%;
		width: 0.24rem;
		height: 0.24rem;
		border-radius: 50%;
		background: #94a3b8;
		box-shadow: 0 0 3px #a5b4c080;
	}
	.faceplate-name {
		position: absolute;
		transform: translateY(-50%);
		overflow: hidden;
		font:
			600 0.67rem/1.2 ui-monospace,
			monospace;
		text-overflow: ellipsis;
		white-space: nowrap;
	}
</style>
