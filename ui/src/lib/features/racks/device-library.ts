import type { HostWithAddresses } from '#lib/features/hosts/types/base.ts';

const shelfProfile = { id: 'shelf', label: 'Rack shelf', units: 1 } as const;

export const rackProfiles = [
	{ id: 'switch', label: 'Network switch', units: 1 },
	{ id: 'switch-8', label: '8-port rack switch', units: 1 },
	{ id: 'switch-24', label: '24-port rack switch', units: 1 },
	{ id: 'switch-48', label: '48-port rack switch', units: 1 },
	{ id: 'server-1', label: 'Rack server', units: 1 },
	{ id: 'server-2', label: 'Rack server', units: 2 },
	{ id: 'server-4', label: 'Rack server', units: 4 },
	shelfProfile
] as const;

export function rackProfile(id: string | null | undefined) {
	return rackProfiles.find((profile) => profile.id === id);
}

export function recommendRackProfile(host: HostWithAddresses) {
	const hardware = [host.model, host.sys_descr].filter(Boolean).join(' ');
	let id: string;
	if (['Switch', 'Router', 'Firewall'].includes(host.device_type)) {
		const ports = hardware.match(/\b(8|24|48)[ -]?ports?\b/i)?.[1];
		id = ports ? `switch-${ports}` : 'switch';
	} else if (['Server', 'Hypervisor'].includes(host.device_type)) {
		const units = hardware.match(/\b(1|2|4)[ -]?u\b/i)?.[1];
		id = `server-${units ?? 2}`;
	} else {
		id = 'shelf';
	}
	return rackProfile(id) ?? shelfProfile;
}

export function devicePlacement(host: HostWithAddresses): 'virtual' | 'virtual-hint' | 'physical-candidate' {
	if (host.virtualization_metadata || host.virtualization_parent_host_id) return 'virtual';
	const virtualMac = host.ip_addresses.some(({ mac_address }) =>
		/^(000569|000c29|001c14|005056|bc2411)/i.test(mac_address?.replace(/[:-]/g, '') ?? '')
	);
	return virtualMac ? 'virtual-hint' : 'physical-candidate';
}
