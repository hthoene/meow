import { connectSelect } from '@slop2gether/theme/components/select.mjs';

import { applyAppearance } from '../appearance.ts';
import { activeTab, applyEvent } from '../browser/state.ts';
import { byId, createIcon, setIcon, setText } from '../dom.ts';
import { connectHost } from '../host.ts';
import { applyLanguage, texts } from '../language.ts';
import { dateLocale } from '../locale.ts';
import type {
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
const rows = new Map<Permission, { select: HTMLSelectElement; picker: Picker }>();
let state: BrowserState | null = null;
let website: WebsiteDetails['website'] | null = null;

const send = connectHost((event) => {
  if (event.type === 'website') show(event.details);
  if (event.type === 'snapshot') state = event.state;
  if (!state) return;
  const before = activeTab(state);
  state = applyEvent(state, event);
  applyAppearance(state.appearance);
  applyLanguage(state.appearance.language);
  if (event.type === 'snapshot' || !isSamePage(before, activeTab(state)))
    send({ type: 'website', command: { type: 'describe' } });
});
connection.addEventListener('click', () => {
  showCertificate(true);
  back.focus();
});
back.addEventListener('click', () => {
  showCertificate(false);
  connection.focus();
});
send({ type: 'ready' });

function isSamePage(one: Tab | undefined, other: Tab | undefined): boolean {
  return one?.url === other?.url && one?.connection === other?.connection;
}

function showCertificate(isShown: boolean): void {
  overview.hidden = isShown;
  certificate.hidden = !isShown;
}

function show(details: WebsiteDetails): void {
  if (website && fullName(website) !== fullName(details.website)) showCertificate(false);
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
