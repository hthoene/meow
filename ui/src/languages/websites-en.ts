import type { Permission } from '../protocol.ts';

/** Short names, for lists of what a website may do. */
const permissionNames: Record<Permission, string> = {
  camera: 'Camera',
  cameraMovement: 'Camera movement',
  microphone: 'Microphone',
  location: 'Location',
  notifications: 'Notifications',
  popups: 'Pop-ups',
  clipboard: 'Clipboard',
  midi: 'MIDI devices',
  downloads: 'Several downloads',
  sharedTab: 'Shared tab',
  embeddedData: 'Data on other websites',
  storage: 'Storage',
  fonts: 'Fonts',
  hands: 'Hand tracking',
  identity: 'Sign-in on other websites',
  presence: 'Presence',
  keyboard: 'All keys',
  pointer: 'Mouse pointer',
  protectedMedia: 'Protected media',
  links: 'Links',
  augmentedReality: 'Augmented reality',
  virtualReality: 'Virtual reality',
  appInstallation: 'App installation',
  windows: 'Windows on all screens',
  files: 'Files',
  localNetwork: 'Local network',
  thisComputer: 'Programs on this computer',
  sensors: 'Motion and light sensors',
};

export const websites = {
  permissionNames,
  decisions: { ask: 'Ask', allowed: 'Allowed', blocked: 'Blocked' },
  aboutWebsite: (connection: string) => `${connection}. Show information about this website`,
  secureConnection: 'Connection is secure',
  insecureConnection: 'Connection is not secure',
  noConnection: 'No connection',
  secureConnectionHint: 'Nobody else can read or change what you send to this website.',
  insecureConnectionHint: 'Others may read or change what you send to this website.',
  certificate: 'Certificate',
  issuedTo: 'Issued to',
  issuedBy: 'Issued by',
  validUntil: 'Valid until',

  popupsBlocked: (count: number) =>
    count === 1 ? '1 pop-up blocked' : `${String(count)} pop-ups blocked`,
  openPopup: (address: string) => `Open ${address}`,
  alwaysAllowOn: 'Always allow on',

  websites: 'Websites',
  websitesHint:
    'What you allowed or blocked for good. After a reset, the website has to ask you again.',
  noWebsites: 'You have not allowed or blocked anything for good yet.',
  allowedList: (names: string) => `Allowed: ${names}`,
  blockedList: (names: string) => `Blocked: ${names}`,
  askList: (names: string) => `Ask: ${names}`,
  resetWebsite: 'Reset',
  resetWebsiteLabel: (website: string) => `Reset ${website}`,
};
