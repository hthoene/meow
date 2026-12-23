import type {
  AddOn,
  AddOnInstallation,
  Appearance,
  BrowserState,
  Colors,
  Download,
  ExtensionAction,
  ExternalExtension,
  Layout,
  ModuleSetting,
  ModuleSettings,
  ProfileEntry,
  Profiles,
  Tab,
  UpdateObstacle,
  UpdateStatus,
  Updates,
  Zoom,
  ZoomStep,
} from '../src/protocol.ts';
import { createQuestion } from './questions.ts';
import { aboutPage, createPopups } from './websites.ts';

const SITES: [title: string, url: string, letter: string, hue: number][] = [
  [
    'Night trains across Europe',
    'https://www.railguide.example/night-trains?from=berlin',
    'R',
    205,
  ],
  ['Sourdough for beginners', 'https://bakehouse.example/recipes/sourdough', 'B', 28],
  ['Old harbour live camera', 'http://harbour.example/camera', 'H', 175],
  ['Repairing a torn book spine', 'https://bindery.example/guides/spine', 'S', 345],
  ['Constellations in December', 'https://sky.example/december', 'C', 262],
  ['Bike tours along the river', 'https://tours.example/river', 'T', 130],
];

const THEME_COLORS: Colors = { accent: null, background: null, text: null };

let nextId = 1;

export function createTab(title: string, url: string, icon: string | null = null): Tab {
  const id = nextId;
  nextId += 1;
  return {
    id,
    title,
    url,
    icon,
    loading: false,
    canGoBack: false,
    canGoForward: false,
    pinned: false,
    asleep: false,
    group: null,
    question: null,
    ...aboutPage(url),
    blockedPopups: [],
    zoom: zoomOf(100),
  };
}

/** The sizes that Chromium offers next to the usual one. */
const ZOOMS = [50, 67, 75, 80, 90, 100, 110, 125, 150, 175, 200];

function zoomOf(percent: number): Zoom {
  return {
    percent,
    changed: percent !== 100,
    canEnlarge: percent !== ZOOMS.at(-1),
    canShrink: percent !== ZOOMS[0],
  };
}

export function changeZoom({ percent }: Zoom, step: ZoomStep): Zoom {
  if (step === 'reset') return zoomOf(100);
  const next = ZOOMS[ZOOMS.indexOf(percent) + (step === 'enlarge' ? 1 : -1)];
  return zoomOf(next ?? percent);
}

export function openTab(state: BrowserState, tab: Tab): void {
  state.tabs.push(tab);
}

const DOWNLOADS: Omit<Download, 'id'>[] = [
  {
    name: 'timetable.pdf',
    state: { type: 'finished' },
    receivedBytes: 300_000,
    totalBytes: 300_000,
    secondsLeft: null,
  },
  {
    name: 'route-planner.deb',
    state: { type: 'dangerous', danger: 'fileType' },
    receivedBytes: 200_000,
    totalBytes: 200_000,
    secondsLeft: null,
  },
  {
    name: 'holiday-photos.zip',
    state: { type: 'running' },
    receivedBytes: 34_000_000,
    totalBytes: 80_000_000,
    secondsLeft: 23,
  },
  {
    name: 'map-of-europe.zip',
    state: { type: 'failed', cause: 'network' },
    receivedBytes: 3_000_000,
    totalBytes: 9_000_000,
    secondsLeft: null,
  },
];

type DownloadPart = Pick<BrowserState, 'downloads' | 'downloadSettings' | 'downloadFolder'>;

function createDownloads(count: number): DownloadPart {
  return {
    downloads: DOWNLOADS.slice(0, count).map((download, id) => ({ ...download, id })),
    downloadSettings: { folder: null, ask: false, button: 'automatic' },
    downloadFolder: '/home/sample/Downloads',
  };
}

/**
 * Reads options such as `?tabs=30&websites=3&mode=pitchBlack&platform=macOs&side=left&address=centered&external=2&safeBrowsing&profiles=3&downloads=4&language=de`.
 * `addOns=running,off,failed,unusable` shows add-ons, `offer=first`, `more`, `older` or `failed` is the chosen file.
 * `protected` gives the second profile a password, and `restart` makes Meow restart for the one of the first.
 * `zoom=125` is the size of the first page, `blocked=2` are its pop-ups.
 * `private` shows a private window, `update=ready&updates=notify` shows an update, and `update=noKey` an obstacle.
 */
export function createState(options: URLSearchParams): BrowserState {
  const count = Number(options.get('tabs') ?? '4');
  const websites = Number(options.get('websites') ?? String(SITES.length));
  const tabs = Array.from({ length: count }, (_, index) => {
    const [title, url, letter, hue] = SITES[index % websites] ?? ['', '', '', 0];
    return createTab(title, url, letterIcon(letter, hue));
  });
  const first = tabs[0];
  if (first)
    Object.assign(first, {
      canGoBack: true,
      question: createQuestion(options),
      ...aboutPage(first.url, options.get('host')),
      blockedPopups: createPopups(Number(options.get('blocked') ?? '0')),
      zoom: zoomOf(Number(options.get('zoom') ?? '100')),
    });
  return {
    platform: (options.get('platform') ?? 'windows') as BrowserState['platform'],
    window: { maximized: false, focused: true },
    tabs,
    activeTab: first?.id ?? null,
    search: { engine: 'google', ownAddress: null, suggests: options.has('online') },
    tabSettings: {
      start: 'continue',
      loadPinned: true,
      groupWebsites: true,
      avoidDuplicates: true,
      reloadLocal: true,
      keepClosed: true,
      closedDays: 3,
    },
    extensions: createExtensions(),
    externalExtensions: createExternalExtensions(Number(options.get('external') ?? '0')),
    extensionSettings: { askAboutExternal: true },
    moduleButtons: [
      {
        module: 'sample',
        command: 'press',
        title: 'Sample button',
        icon: 'shield',
        disabled: false,
        checked: false,
        badge: '',
      },
    ],
    modules: [...createModules(), ...createAddOnSettings(options)],
    addOns: createAddOns(options),
    addOnInstallation: { type: 'idle' },
    privacy: createPrivacy(options),
    profiles: createProfiles(options),
    ...createDownloads(Number(options.get('downloads') ?? '0')),
    updates: createUpdates(options),
    pageSaved: false,
    bookmarkBar: { list: { entries: [], icons: [] }, next: null },
    hasSafeBrowsing: options.has('safeBrowsing'),
    appearance: createAppearance(options),
  };
}

function createAppearance(options: URLSearchParams): Appearance {
  return {
    mode: (options.get('mode') ?? 'dark') as Appearance['mode'],
    dark: THEME_COLORS,
    pitchBlack: THEME_COLORS,
    light: THEME_COLORS,
    language: options.get('language'),
    layout: {
      tabs: (options.get('side') ?? 'top') as Layout['tabs'],
      addressBar: (options.get('address') ?? 'full') as Layout['addressBar'],
      sideTabsWidth: null,
      centeredAddressWidth: null,
      bookmarkBar: false,
    },
  };
}

function createPrivacy(options: URLSearchParams): BrowserState['privacy'] {
  return {
    blockThirdPartyCookies: true,
    cookieExceptions: [],
    https: 'automatic',
    httpExceptions: [],
    sendOptOut: true,
    hideLocalAddresses: true,
    safeBrowsing: options.has('safeBrowsing'),
    secureDns: 'automatic',
    dnsServer: null,
    preloadPages: true,
    checkSpelling: true,
    detectNetworkSignIn: false,
  };
}

function createUpdates(options: URLSearchParams): Updates {
  return {
    version: '0.1.0',
    settings: {
      mode: (options.get('updates') ?? 'automatic') as Updates['settings']['mode'],
      channel: 'stable',
      checkIntervalHours: 4,
      maxKilobytesPerSecond: 1000,
    },
    closesPrivateWindow: false,
    status: createUpdateStatus(options.get('update') ?? 'unknown'),
  };
}

function createUpdateStatus(type: string): UpdateStatus {
  switch (type) {
    case 'unknown':
    case 'checking':
    case 'upToDate':
      return { type };
    case 'available':
    case 'downloading':
    case 'ready':
    case 'failed':
      return { type, version: '0.2.0' };
    case 'checkFailed':
      return { type: 'failed', version: null };
    default:
      return { type: 'impossible', obstacle: type as UpdateObstacle };
  }
}

function createProfiles(options: URLSearchParams): Profiles {
  const count = Number(options.get('profiles') ?? '1');
  const all: ProfileEntry[] = [
    { id: 1, look: { name: '', symbol: null, color: null } },
    { id: 2, look: { name: 'Work', symbol: 'briefcase', color: '#86d3cb' } },
    { id: 3, look: { name: 'Night trains', symbol: null, color: null } },
  ];
  const isPrivate = options.has('private');
  return {
    current: isPrivate ? null : 1,
    all: isPrivate ? [] : all.slice(0, count),
    protected: options.has('protected') && !isPrivate ? [2] : [],
    exposed: options.has('exposed') && !isPrivate ? [2] : [],
    needsRestart: options.has('restart') ? 1 : null,
    canProtect: !isPrivate && options.get('platform') !== 'macOs',
    options: { first: { type: 'last' }, button: 'automatic' },
  };
}

/** One module with every kind of control. */
function createModules(): ModuleSettings[] {
  const setting = (
    key: string,
    title: string,
    control: ModuleSetting['control'],
    value: ModuleSetting['value'],
    section = '',
  ): ModuleSetting => {
    const description = `What “${title}” changes`;
    return { key, title, description, section, needs: null, control, value, default: value };
  };
  const options = ['Small', 'Medium', 'Large'].map((title) => ({ value: title, title }));
  return [
    {
      id: 'sample',
      name: 'Sample module',
      description: 'Shows every kind of setting.',
      area: 'own',
      settings: [
        setting('enabled', 'Enabled', { type: 'toggle' }, true),
        setting('size', 'Size', { type: 'choice', options }, 'Medium'),
        setting('color', 'Colour', { type: 'color' }, '#4a90d9'),
        setting('name', 'Name', { type: 'text' }, 'Meow'),
        setting('hours', 'Hours', { type: 'integer', min: 1, max: 720 }, 24, 'Details'),
        setting('websites', 'Websites', { type: 'list' }, [], 'Details'),
      ],
      buttons: [{ command: 'press', title: 'Sample button', shown: true, default: true }],
    },
  ];
}

function createExtensions(): ExtensionAction[] {
  return [
    { id: 'vault', title: 'Vault', icon: letterIcon('V', 160), badge: '', enabled: true },
    { id: 'notes', title: 'Notes', icon: letterIcon('N', 45), badge: '3', enabled: true },
  ];
}

const NOTES: Omit<AddOn, 'state'> = {
  id: 'example.notes',
  name: 'Page notes',
  version: '1.2',
  description: 'Keeps a note for every website.',
  author: 'Ada Example',
  access: {
    permissions: ['changePages', 'controlTabs'],
    other: [],
    allSites: false,
    sites: ['*.railguide.example'],
  },
};

function createAddOns(options: URLSearchParams): AddOn[] {
  const states = (options.get('addOns') ?? '').split(',').filter(Boolean) as AddOn['state'][];
  return states.map((state, index) => {
    if (index === 0) return { ...NOTES, state };
    const id = `example.other-${String(index)}`;
    const access = { ...NOTES.access, permissions: [], sites: [] };
    return { ...NOTES, id, name: `Add-on ${String(index)}`, access, state };
  });
}

function createAddOnSettings(options: URLSearchParams): ModuleSettings[] {
  if (!options.get('addOns')?.startsWith('running')) return [];
  const [sample] = createModules();
  if (!sample) return [];
  const { id, name, description } = NOTES;
  return [{ ...sample, id, name, description, area: 'addOn' }];
}

/** What the file contains that the stand-in always chooses. */
export function createInstallation(options: URLSearchParams): AddOnInstallation {
  const answer = options.get('offer') ?? 'first';
  if (answer === 'failed') return { type: 'failed', problem: 'needsNewerMeow' };
  const { name, version, description, author, access } = NOTES;
  const offer = { number: 1, name, version, description, author, access };
  if (answer === 'first') return { type: 'offered', offer: { ...offer, replaces: null } };
  const isOlder = answer === 'older';
  const nothing = { permissions: [], other: [], allSites: false, sites: [] };
  const added = isOlder
    ? nothing
    : { ...nothing, permissions: ['changePages' as const], sites: ['*.railguide.example'] };
  const replaces = {
    version: isOlder ? '2.0' : '1.0',
    order: isOlder ? ('older' as const) : ('newer' as const),
    added,
  };
  return { type: 'offered', offer: { ...offer, replaces } };
}

/** Extensions that other programs added and about which Meow asks. */
function createExternalExtensions(count: number): ExternalExtension[] {
  const create = (name: string, hue: number, access: ExternalExtension['access']) => ({
    id: name.toLowerCase(),
    name,
    icon: letterIcon(name.charAt(0), hue),
    access,
    enabled: false,
    isQuestion: true,
    hasFailed: false,
  });
  return [
    create('Keyring', 160, {
      allSites: true,
      sites: [],
      permissions: ['talkToPrograms', 'readHistory', 'writeClipboard', 'changePrivacy'],
      other: [],
    }),
    create('Tunnel', 235, {
      allSites: false,
      sites: ['*.tunnel.example'],
      permissions: ['controlNetwork'],
      other: [],
    }),
    create('Reader', 28, { allSites: false, sites: [], permissions: [], other: [] }),
  ].slice(0, count);
}

function letterIcon(letter: string, hue: number): string {
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><rect width="16" height="16" rx="4" fill="hsl(${String(hue)} 55% 48%)"/><text x="8" y="11.8" text-anchor="middle" font-family="sans-serif" font-size="10.5" font-weight="700" fill="white">${letter}</text></svg>`;
  return `data:image/svg+xml,${encodeURIComponent(svg)}`;
}
