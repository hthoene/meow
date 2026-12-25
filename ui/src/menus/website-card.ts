import { connectSelect } from '@slop2gether/theme/components/select.mjs';

import { createAddForm } from '../accounts/form.ts';
import { applyAppearance } from '../appearance.ts';
import { activeTab, applyEvent } from '../browser/state.ts';
import { byId, createIcon, setIcon, setText } from '../dom.ts';
import { connectHost } from '../host.ts';
import { applyLanguage, texts } from '../language.ts';
import { dateLocale } from '../locale.ts';
import type {
  AccountMenu,
  BrowserState,
  Decision,
  Permission,
  SitePermission,
  Tab,
  WebsiteDetails,
} from '../protocol.ts';
import { createName, fullName, iconOf } from '../question.ts';

type Picker = ReturnType<typeof connectSelect>;

const card = byId('card', HTMLElement);
const overview = byId('overview', HTMLElement);
const certificate = byId('certificate', HTMLElement);
const connection = byId('connection', HTMLButtonElement);
const back = byId('back', HTMLButtonElement);
const addAccount = byId('add-account', HTMLButtonElement);
const accountLevel = byId('account', HTMLElement);
const rows = new Map<Permission, { select: HTMLSelectElement; picker: Picker }>();
let state: BrowserState | null = null;
let website: WebsiteDetails['website'] | null = null;
let accounts: AccountMenu | null = null;

const send = connectHost((event) => {
  if (event.type === 'website') show(event.details);
  if (event.type === 'accounts') showAccounts(event.menu);
  if (event.type === 'snapshot') state = event.state;
  if (!state) return;
  const before = activeTab(state);
  state = applyEvent(state, event);
  applyAppearance(state.appearance);
  applyLanguage(state.appearance.language);
  if (event.type === 'snapshot' || !isSamePage(before, activeTab(state))) describe();
});
connection.addEventListener('click', () => {
  showCertificate(true);
  back.focus();
});
back.addEventListener('click', () => {
  showCertificate(false);
  connection.focus();
});
addAccount.addEventListener('click', () => {
  if (accounts) showAccountForm(accounts);
});
send({ type: 'ready' });

/** The accounts come first, so that the card has its final height as soon as it appears. */
function describe(): void {
  send({ type: 'accounts', command: { type: 'describe' } });
  send({ type: 'website', command: { type: 'describe' } });
}

function isSamePage(one: Tab | undefined, other: Tab | undefined): boolean {
  return one?.url === other?.url && one?.connection === other?.connection;
}

function showCertificate(isShown: boolean): void {
  overview.hidden = isShown;
  certificate.hidden = !isShown;
}

/** The way to a second account. As soon as there are several, they have a button of their own. */
function showAccounts(next: AccountMenu | null): void {
  accounts = next;
  byId('other-account', HTMLElement).hidden = next === null || next.accounts.length > 0;
}

function showAccountForm(menu: AccountMenu): void {
  const form = createAddForm(menu, {
    send: (command) => {
      send({ type: 'accounts', command });
    },
    leave: () => {
      showAccountLevel(false);
      addAccount.focus();
    },
  });
  accountLevel.replaceChildren(form);
  showAccountLevel(true);
  form.querySelector('input')?.focus();
}

function showAccountLevel(isShown: boolean): void {
  overview.hidden = isShown;
  accountLevel.hidden = !isShown;
}

function show(details: WebsiteDetails): void {
  if (website && fullName(website) !== fullName(details.website)) {
    showCertificate(false);
    showAccountLevel(false);
  }
  website = details.website;
  byId('name', HTMLElement).replaceChildren(...createName(details.website));
  showConnection(details);
  for (const [permission, { select, picker }] of rows) {
    const known = details.permissions.find((decided) => decided.permission === permission);
    select.value = known?.decision ?? 'ask';
    picker.update();
  }
  // Rows stay where they are while the user works with them.
  for (const permission of details.permissions) {
    if (!rows.has(permission.permission)) addRow(permission);
  }
  if (!card.hidden) return;
  card.hidden = false;
  card.focus();
}

function showConnection(details: WebsiteDetails): void {
  const all = texts();
  const isSecure = details.connection === 'secure';
  const isInsecure = details.connection === 'insecure';
  const facts = details.certificate;
  setIcon(
    byId('connection-icon', SVGSVGElement),
    isSecure ? 'lock' : isInsecure ? 'warning' : 'globe',
  );
  const text = isInsecure ? all.insecureConnection : all.noConnection;
  setText(byId('connection-text', HTMLElement), isSecure ? all.secureConnection : text);
  connection.toggleAttribute('data-insecure', isInsecure);
  connection.disabled = facts === null;
  byId('connection-hint', HTMLElement).hidden = !isInsecure;
  if (!facts) {
    showCertificate(false);
    return;
  }
  setText(
    byId('certificate-hint', HTMLElement),
    isSecure ? all.secureConnectionHint : all.insecureConnectionHint,
  );
  setText(byId('issued-to', HTMLElement), facts.issuedTo || details.website.domain);
  setText(byId('issued-by', HTMLElement), facts.issuedBy || '–');
  const date = new Intl.DateTimeFormat(dateLocale(), { dateStyle: 'long' });
  setText(byId('valid-until', HTMLElement), date.format(facts.validUntil));
}

function addRow({ permission, decision }: SitePermission): void {
  const all = texts();
  const select = document.createElement('select');
  select.className = 's2g-select';
  select.id = `permission-${permission}`;
  // Pages never ask before they open a window.
  const decisions: Decision[] =
    permission === 'popups' ? ['allowed', 'blocked'] : ['ask', 'allowed', 'blocked'];
  select.append(...decisions.map((value) => new Option(all.decisions[value], value)));
  select.value = decision;
  select.addEventListener('change', () => {
    const chosen = decisions.find((value) => value === select.value);
    if (!website || !chosen) return;
    send({
      type: 'website',
      command: { type: 'decide', website, permission, decision: chosen },
    });
  });
  const name = document.createElement('span');
  const label = document.createElement('label');
  label.htmlFor = select.id;
  label.textContent = all.permissionNames[permission];
  name.append(label);
  const row = document.createElement('li');
  row.className = 'meow-card-row meow-permission';
  row.append(createIcon(iconOf(permission)), name, select);
  byId('permissions', HTMLElement).append(row);
  rows.set(permission, { select, picker: connectSelect(select) });
}
