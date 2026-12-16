import type { components } from '#lib/api/schema';

type Rack = components['schemas']['Rack'];

/** Rack units start at the bottom, and every mounted device occupies whole units. */
export function canPlaceRackDevice(
	rack: Pick<Rack, 'units' | 'devices'>,
	unit: number,
	height: number,
	excludedHostId?: string
): boolean {
	if (
		!Number.isInteger(rack.units) ||
		!Number.isInteger(unit) ||
		!Number.isInteger(height) ||
		unit < 1 ||
		height < 1 ||
		unit + height - 1 > rack.units
	) {
		return false;
	}

	return rack.devices.every(
		(device) =>
			device.host_id === excludedHostId ||
			unit + height <= device.unit ||
			unit >= device.unit + device.units
	);
}

/** Convert a pointer position measured from the top of the bay into a bottom-up unit. */
export function rackUnitAtOffset(units: number, offset: number, height: number): number | null {
	if (units < 1 || height <= 0 || offset < 0 || offset >= height) return null;
	return units - Math.floor((offset / height) * units);
}
