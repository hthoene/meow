import { applyAppearance } from '../appearance.ts';
import { activeTab, applyEvent } from '../browser/state.ts';
import { byId, setText } from '../dom.ts';
import { connectHost } from '../host.ts';
import { applyLanguage, texts } from '../language.ts';
import type { BlockedPopup, BrowserState, WebsiteDetails } from '../protocol.ts';

const card = byId('card', HTMLElement);
const list = byId('popups', HTMLElement);
const allow = byId('allow', HTMLInputElement);
let state: BrowserState | null = null;
let website: WebsiteDetails['website'] | null = null;

const send = connectHost((event) => {
  if (event.type === 'website') showWebsite(event.details);
  if (event.type === 'snapshot') state = event.state;
  if (!state) return;
  state = applyEvent(state, event);
  applyAppearance(state.appearance);
  applyLanguage(state.appearance.language);
  if (event.type === 'snapshot') send({ type: 'website', command: { type: 'describe' } });
  showPopups(activeTab(state)?.blockedPopups ?? []);
});
allow.addEventListener('change', () => {
  if (!website) return;
  const decision = allow.checked ? 'allowed' : 'blocked';
  send({ type: 'website', command: { type: 'decide', website, permission: 'popups', decision } });
});
send({ type: 'ready' });

function showWebsite(details: WebsiteDetails): void {
  website = details.website;
  setText(byId('website', HTMLElement), website.domain);
  allow.checked = details.permissions.some(
    ({ permission, decision }) => permission === 'popups' && decision === 'allowed',
  );
  if (!card.hidden) return;
  card.hidden = false;
  card.focus();
}

function showPopups(popups: BlockedPopup[]): void {
  setText(byId('title', HTMLElement), texts().popupsBlocked(popups.length));
  if (list.children.length !== popups.length) list.replaceChildren(...popups.map(createPopup));
}

function createPopup({ id, address }: BlockedPopup): HTMLElement {
  const name = document.createElement('span');
  name.dir = 'ltr';
  name.title = address;
  name.textContent = address.replace(/^https?:\/\//, '').replace(/\/$/, '');
  const open = document.createElement('button');
  open.type = 'button';
  open.className = 'meow-panel-button';
  open.textContent = texts().open;
  open.setAttribute('aria-label', texts().openPopup(name.textContent));
  open.addEventListener('click', () => {
    send({ type: 'website', command: { type: 'openPopup', id } });
  });
  const row = document.createElement('li');
  row.className = 'meow-card-row';
  row.append(name, open);
  return row;
}
