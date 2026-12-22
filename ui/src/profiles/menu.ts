import { applyAppearance } from '../appearance.ts';
import { byId } from '../dom.ts';
import { connectHost } from '../host.ts';
import { applyLanguage, texts } from '../language.ts';
import type { ProfileEntry, Profiles, UiCommand, UiEvent } from '../protocol.ts';
import { createDrawing, createMark, profileName } from './mark.ts';
import { entryAfter } from './menu-keys.ts';
import { PLUS } from './symbols.ts';

const SLIDERS =
  'M4 7.5h8m5 0h3M4 16.5h3m5 0h8M17 7.5a2.5 2.5 0 1 1-5 0 2.5 2.5 0 0 1 5 0zm-5 9a2.5 2.5 0 1 1-5 0 2.5 2.5 0 0 1 5 0z';

const menu = byId('menu', HTMLElement);
const send = connectHost(receive);
menu.addEventListener('keydown', (event) => {
  const entries = [...menu.querySelectorAll('button')];
  const current = entries.findIndex((entry) => entry === document.activeElement);
  const names = entries.map((entry) => entry.textContent);
  const isPlain = !event.ctrlKey && !event.altKey && !event.metaKey;
  const next = isPlain ? entryAfter(event.key, current, names) : null;
  if (next === null) return;
  event.preventDefault();
  entries[next]?.focus();
});
send({ type: 'ready' });

function receive(event: UiEvent): void {
  if (event.type === 'snapshot') {
    applyAppearance(event.state.appearance);
    applyLanguage(event.state.appearance.language);
    show(event.state.profiles);
  } else if (event.type === 'profilesChanged') {
    show(event.profiles);
  }
}

function show({ current, all }: Profiles): void {
  const divider = document.createElement('hr');
  divider.className = 's2g-divider';
  const profiles = document.createElement('div');
  profiles.role = 'group';
  profiles.ariaLabel = texts().profiles;
  profiles.append(...all.map((profile) => createProfile(profile, profile.id === current)));
  menu.replaceChildren(
    profiles,
    divider,
    createAction(PLUS, texts().newProfile, { type: 'openSettings', place: 'newProfile' }),
    createAction(SLIDERS, texts().manageProfiles, { type: 'openSettings', place: 'profiles' }),
  );
  menu.hidden = false;
  const chosen = menu.querySelector<HTMLElement>('[aria-checked="true"]');
  (chosen ?? menu.querySelector('button'))?.focus();
}

function createProfile(profile: ProfileEntry, isCurrent: boolean): HTMLButtonElement {
  const entry = createEntry(createMark(profile), profileName(profile), {
    type: 'switchProfile',
    id: profile.id,
  });
  entry.role = 'menuitemradio';
  entry.ariaChecked = String(isCurrent);
  return entry;
}

function createAction(drawing: string, name: string, command: UiCommand): HTMLButtonElement {
  const entry = createEntry(createDrawing(drawing), name, command);
  entry.role = 'menuitem';
  return entry;
}

/** The browser closes the menu with the command. */
function createEntry(picture: Element, name: string, command: UiCommand): HTMLButtonElement {
  const entry = document.createElement('button');
  const title = document.createElement('span');
  entry.type = 'button';
  entry.tabIndex = -1;
  entry.className = 'meow-entry';
  title.textContent = name;
  entry.append(picture, title);
  entry.addEventListener('click', () => {
    send(command);
  });
  return entry;
}
