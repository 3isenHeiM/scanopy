import { afterEach, expect, it, vi } from 'vitest';
import {
	applyCanvasPositions,
	clearCanvasPositions,
	readCanvasPositions,
	saveCanvasPositions
} from '#lib/features/topology/canvas-positions';

afterEach(() => vi.unstubAllGlobals());

it('restores positions only in the same topology, view, and parent', () => {
	const values = new Map<string, string>();
	vi.stubGlobal('localStorage', {
		getItem: (key: string) => values.get(key) ?? null,
		setItem: (key: string, value: string) => values.set(key, value),
		removeItem: (key: string) => values.delete(key)
	});
	const automatic = { id: 'guest', parentId: 'host', position: { x: 0, y: 0 }, data: {} };
	const dragged = { ...automatic, position: { x: 25, y: 50 } };
	expect(saveCanvasPositions('site', 'Workloads', [dragged])).toBe(true);
	const placements = readCanvasPositions('site', 'Workloads');
	expect(applyCanvasPositions([automatic], placements)).toEqual([dragged]);
	expect(readCanvasPositions('site', 'L3Logical')).toEqual({});
	expect(readCanvasPositions('other-site', 'Workloads')).toEqual({});
	const regrouped = { ...automatic, parentId: 'other-host' };
	expect(applyCanvasPositions([regrouped], placements)).toEqual([regrouped]);
	clearCanvasPositions('site', 'Workloads');
	expect(readCanvasPositions('site', 'Workloads')).toEqual({});
});
