<script lang="ts">
	import type { Node } from '@xyflow/svelte';
	import {
		activeView,
		selectedEdge,
		selectedNode,
		selectedNodes,
		selectedSnapshotId,
		topologyReadOnly
	} from '../../queries';
	import type { RenderableTopology } from '../../types/base';
	import { searchOpen } from '../../interactions';
	import { createTopologyKeydownHandler } from '../../keyboard';
	import { clearCanvasPositions, saveCanvasPositions } from '../../canvas-positions';
	import { pushError } from '#lib/shared/stores/feedback.ts';
	import BaseTopologyViewer from './BaseTopologyViewer.svelte';
	import SearchOverlay from './SearchOverlay.svelte';
	import ShortcutsHelpOverlay from './ShortcutsHelpOverlay.svelte';

	let {
		topology,
		isActive = false
	}: {
		topology: RenderableTopology | null | undefined;
		isActive?: boolean;
	} = $props();

	let baseViewer: BaseTopologyViewer | null = $state(null);
	let shortcutsHelpOpen = $state(false);
	let editingScope = $state('');
	let live = $derived(!$selectedSnapshotId);
	let canEdit = $derived(isActive && live && !$topologyReadOnly);
	let scope = $derived(topology ? `${topology.id}:${$activeView}` : '');
	let editMode = $derived(canEdit && !!scope && editingScope === scope);

	$effect(() => {
		if (!canEdit || editingScope !== scope) editingScope = '';
	});

	const SIDEBAR_SEEN_KEY = 'topology_sidebar_labels_shown';
	const alreadySeen =
		typeof sessionStorage !== 'undefined' && sessionStorage.getItem(SIDEBAR_SEEN_KEY) === '1';
	let sidebarCollapsed = $state(alreadySeen);

	$effect(() => {
		if (isActive && !alreadySeen && !sidebarCollapsed) {
			const timer = setTimeout(() => {
				sidebarCollapsed = true;
				sessionStorage.setItem(SIDEBAR_SEEN_KEY, '1');
			}, 2000);
			return () => clearTimeout(timer);
		}
	});

	export function triggerFitView() {
		baseViewer?.triggerFitView();
	}

	function toggleLayoutEditing() {
		if (canEdit) editingScope = editMode ? '' : scope;
	}

	function handleNodeDragStop(moved: Node[]) {
		if (topology && editMode && moved.length && !saveCanvasPositions(topology.id, $activeView, moved)) {
			pushError('This browser could not save the layout.');
		}
	}

	function resetLayout() {
		if (!topology || !editMode) return;
		try {
			clearCanvasPositions(topology.id, $activeView);
			baseViewer?.refreshCanvasLayout();
		} catch {
			pushError('This browser could not reset the layout.');
		}
	}

	const handleKeydown = createTopologyKeydownHandler({
		getBaseViewer: () => baseViewer,
		getShortcutsHelpOpen: () => shortcutsHelpOpen,
		setShortcutsHelpOpen: (open) => (shortcutsHelpOpen = open),
		selectionStores: { selectedNode, selectedEdge, selectedNodes },
		toggleLayoutEditing,
		isEnabled: () => isActive
	});
</script>

<svelte:window onkeydown={handleKeydown} />

{#if topology}
	<div class="relative h-[calc(100dvh_-_var(--app-banner-height,0px)_-_120px)] w-full">
		<BaseTopologyViewer
			bind:this={baseViewer}
			{topology}
			readonly={!editMode}
			{editMode}
			applyLocalPositions={live}
			{sidebarCollapsed}
			onToggleEditMode={canEdit ? toggleLayoutEditing : null}
			onResetLayout={editMode ? resetLayout : null}
			onNodeDragStop={handleNodeDragStop}
			onOpenShortcuts={() => (shortcutsHelpOpen = true)}
			onOpenSearch={() => searchOpen.set(true)}
		/>
		<SearchOverlay />
		<ShortcutsHelpOverlay bind:isOpen={shortcutsHelpOpen} />
	</div>
{/if}
