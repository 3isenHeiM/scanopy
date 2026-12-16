import { describe, expect, it } from 'vitest';
import { canPlaceRackDevice, rackUnitAtOffset } from '#lib/features/racks/rack-placement.ts';

describe('rack device placement', () => {
	const rack = {
		units: 12,
		devices: [
			{ host_id: 'moving', unit: 2, units: 2 },
			{ host_id: 'occupied', unit: 6, units: 3 }
		]
	};

	it('allows a move to overlap its old position but blocks other devices', () => {
		expect(canPlaceRackDevice(rack, 3, 2, 'moving')).toBe(true);
		expect(canPlaceRackDevice(rack, 3, 2)).toBe(false);
		expect(canPlaceRackDevice(rack, 5, 2, 'moving')).toBe(false);
		expect(canPlaceRackDevice(rack, 9, 2, 'moving')).toBe(true);
	});

	it('fits both ends of a rack exactly and rejects out-of-range or fractional units', () => {
		expect(canPlaceRackDevice(rack, 1, 2, 'moving')).toBe(true);
		expect(canPlaceRackDevice(rack, 11, 2, 'moving')).toBe(true);
		expect(canPlaceRackDevice(rack, 12, 2, 'moving')).toBe(false);
		expect(canPlaceRackDevice(rack, 0, 2, 'moving')).toBe(false);
		expect(canPlaceRackDevice(rack, 4.5, 2, 'moving')).toBe(false);
	});

	it('maps rendered slots from the top rack unit down to unit one', () => {
		expect(rackUnitAtOffset(12, 0, 288)).toBe(12);
		expect(rackUnitAtOffset(12, 24, 288)).toBe(11);
		expect(rackUnitAtOffset(12, 287, 288)).toBe(1);
		expect(rackUnitAtOffset(12, 288, 288)).toBeNull();
		expect(rackUnitAtOffset(12, -1, 288)).toBeNull();
		expect(rackUnitAtOffset(12, 0, 0)).toBeNull();
	});
});
