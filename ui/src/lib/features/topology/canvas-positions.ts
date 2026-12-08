import type { Node } from '@xyflow/svelte';

type CanvasNode = Pick<Node, 'id' | 'position' | 'parentId'>;
type Point = CanvasNode['position'];
type Placement = { position: Point; parentId?: string };

function parsePlacements(serialized: string | null): Record<string, Placement> {
	if (!serialized) return {};
	const stored: unknown = JSON.parse(serialized);
	if (!stored || typeof stored !== 'object' || Array.isArray(stored)) return {};
	return Object.fromEntries(
		Object.entries(stored).filter(([, entry]) =>
			entry &&
			Number.isFinite(entry.position?.x) &&
			Number.isFinite(entry.position?.y) &&
			(entry.parentId === undefined || typeof entry.parentId === 'string')
		)
	);
}

function key(topologyId: string, view: string): string {
	return `scanopy:canvas-positions:${topologyId}:${view}`;
}

export function readCanvasPositions(topologyId: string, view: string): Record<string, Placement> {
	try {
		return parsePlacements(localStorage.getItem(key(topologyId, view)));
	} catch {
		return {};
	}
}

export function saveCanvasPositions(topologyId: string, view: string, moved: CanvasNode[]): boolean {
	const positions = readCanvasPositions(topologyId, view);
	for (const { id, position, parentId } of moved) {
		if (Number.isFinite(position.x) && Number.isFinite(position.y)) {
			positions[id] = { position, parentId };
		}
	}
	try {
		localStorage.setItem(key(topologyId, view), JSON.stringify(positions));
		return true;
	} catch {
		return false;
	}
}

export function clearCanvasPositions(topologyId: string, view: string): void {
	localStorage.removeItem(key(topologyId, view));
}

export function applyCanvasPositions(nodes: Node[], placements: Record<string, Placement>): Node[] {
	return Object.keys(placements).length === 0
		? nodes
		: nodes.map((node) => {
				const placement = Object.hasOwn(placements, node.id) ? placements[node.id] : undefined;
				return placement && placement.parentId === node.parentId
					? { ...node, position: placement.position }
					: node;
			});
}
