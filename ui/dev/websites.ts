import type {
  BrowserState,
  BlockedPopup,
  DecidedWebsite,
  SitePermission,
  Tab,
  UiCommand,
  UiEvent,
  WebsiteCommand,
  WebsiteName,
} from '../src/protocol.ts';

const DECIDED: DecidedWebsite[] = [
  {
    website: { before: 'meet.', domain: 'harbour.example' },
    permissions: [
      { permission: 'camera', decision: 'allowed' },
      { permission: 'microphone', decision: 'allowed' },
    ],
  },
  {
    website: { before: 'www.', domain: 'railguide.example' },
    permissions: [
      { permission: 'camera', decision: 'allowed' },
      { permission: 'microphone', decision: 'allowed' },
      { permission: 'location', decision: 'blocked' },
    ],
  },
  {
    website: { before: '', domain: 'tours.example' },
    permissions: [{ permission: 'popups', decision: 'allowed' }],
  },
];
const DEFAULTS: SitePermission[] = [
  { permission: 'camera', decision: 'ask' },
  { permission: 'microphone', decision: 'ask' },
  { permission: 'location', decision: 'ask' },
  { permission: 'notifications', decision: 'ask' },
  { permission: 'popups', decision: 'blocked' },
];

/** `?host=www.bank.example.|evil.example` divides the name of the first page. */
export function aboutPage(
  url: string,
  name: string | null = null,
): Pick<Tab, 'website' | 'connection'> {
  if (!/^https?:/.test(url)) return { website: null, connection: null };
  const { host, protocol } = new URL(url);
  const known = host.startsWith('www.') ? `www.|${host.slice(4)}` : `|${host}`;
  const [before = '', domain = ''] = (name ?? known).split('|');
  return { website: { before, domain }, connection: protocol === 'http:' ? 'insecure' : 'secure' };
}

/** `?blocked=2` blocks pop-ups of the first page. */
export function createPopups(count: number): BlockedPopup[] {
  const addresses = ['https://www.railguide.example/seats/choose', 'https://pay.example/checkout'];
  return addresses.slice(0, count).map((address, id) => ({ id, address }));
}

/** Plays the part of the core that knows websites. */
export class Websites {
  #decided = DECIDED;
  readonly #answer: (event: UiEvent) => void;

  constructor(answer: (event: UiEvent) => void) {
    this.#answer = answer;
  }

  run(all: UiCommand, state: BrowserState): void {
    if (all.type !== 'website') return;
    const { command } = all;
    const tab = state.tabs.find(({ id }) => id === state.activeTab);
    if (command.type === 'decide') this.#decide(command);
    if (command.type === 'reset')
      this.#decided = this.#decided.filter(({ website }) => !isSame(website, command.website));
    if (command.type === 'describe' || command.type === 'decide') this.#describe(tab);
    if (command.type !== 'describe') {
      this.#answer({ type: 'decidedWebsites', websites: this.#decided });
    }
  }

  #permissionsOf(name: WebsiteName): SitePermission[] {
    return this.#decided.find(({ website }) => isSame(website, name))?.permissions ?? [];
  }

  #decide({ website, permission, decision }: Extract<WebsiteCommand, { type: 'decide' }>): void {
    const others = this.#permissionsOf(website).filter((known) => known.permission !== permission);
    const isDefault = decision === (permission === 'popups' ? 'blocked' : 'ask');
    const permissions = isDefault ? others : [...others, { permission, decision }];
    this.#decided = this.#decided.filter((known) => !isSame(known.website, website));
    if (permissions.length > 0) this.#decided = [...this.#decided, { website, permissions }];
  }

  #describe(tab: Tab | undefined): void {
    if (!tab?.website) return;
    const decided = this.#permissionsOf(tab.website);
    const usual = DEFAULTS.map(
      (known) => decided.find(({ permission }) => permission === known.permission) ?? known,
    );
    const certificate = {
      issuedTo: tab.website.domain,
      issuedBy: 'Example Trust (CA 3)',
      validUntil: Date.UTC(2027, 2, 14),
    };
    const { website, connection } = tab;
    this.#answer({
      type: 'website',
      details: {
        website,
        connection,
        certificate: connection === 'secure' ? certificate : null,
        permissions: usual,
      },
    });
  }
}

function isSame(one: WebsiteName, other: WebsiteName): boolean {
  return one.before === other.before && one.domain === other.domain;
}
