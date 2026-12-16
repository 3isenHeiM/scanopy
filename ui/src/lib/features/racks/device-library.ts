import type { HostWithAddresses } from '#lib/features/hosts/types/base.ts';
import { FACEPLATES, type FaceplateTemplate } from './faceplate-catalog';

type RackProfile = FaceplateTemplate & { units: number };

const referenceSwitch = FACEPLATES.find(({ id }) => id === 'switch-8')!;
const genericSwitch = { ...referenceSwitch, id: 'switch', label: 'Network switch', ports: [] };

export const rackProfiles: RackProfile[] = [genericSwitch, ...FACEPLATES].map((plate) => ({
	...plate,
	units: plate.uHeight
}));

const profilesById = new Map(rackProfiles.map((profile) => [profile.id, profile]));
const legacyProfiles: Record<string, string> = {
	'server-1': 'server-1u',
	'server-2': 'server-2u-bays',
	'server-4': 'server-4u-storage',
	shelf: 'shelf-1u'
};

export const rackProfileGroups = [...new Set(rackProfiles.map(({ group }) => group))].map(
	(name) => ({ name, profiles: rackProfiles.filter((profile) => profile.group === name) })
);

export function rackProfile(id: string | null | undefined) {
	return id ? profilesById.get(legacyProfiles[id] ?? id) : undefined;
}

export function recommendRackProfile(host: HostWithAddresses) {
	const hardware = [host.model, host.sys_descr].filter(Boolean).join(' ');
	let id: string;
	switch (host.device_type) {
		case 'Switch': {
			const ports = hardware.match(/\b(8|24|48)[ -]?ports?\b/i)?.[1];
			id = ports ? `switch-${ports}` : 'switch';
			break;
		}
		case 'Router':
		case 'BroadbandRouter':
		case 'Firewall':
			id = 'router-1u';
			break;
		case 'Server':
		case 'Hypervisor': {
			const units = hardware.match(/\b(1|2|4)[ -]?u\b/i)?.[1];
			id = units === '1' ? 'server-1u' : units === '4' ? 'server-4u-storage' : 'server-2u-bays';
			break;
		}
		case 'Nas':
		case 'Storage':
		case 'StorageAppliance':
			id = 'nas-2u';
			break;
		case 'Ups':
			id = 'ups-2u';
			break;
		default:
			id = 'shelf-1u';
	}
	return profilesById.get(id)!;
}

export function devicePlacement(host: HostWithAddresses): 'virtual' | 'virtual-hint' | 'physical-candidate' {
	if (host.virtualization_metadata || host.virtualization_parent_host_id) return 'virtual';
	const virtualMac = host.ip_addresses.some(({ mac_address }) =>
		/^(000569|000c29|001c14|005056|bc2411)/i.test(mac_address?.replace(/[:-]/g, '') ?? '')
	);
	return virtualMac ? 'virtual-hint' : 'physical-candidate';
}
