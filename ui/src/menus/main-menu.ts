import { applyEvent } from '../browser/state.ts';
import { texts } from '../language.ts';
import type { BrowserState, MainMenuEntry, UiCommand, UiEvent } from '../protocol.ts';
import { Menu } from './menu.ts';
import { describeShortcut, type Shortcut } from './shortcut.ts';
import { ZoomControl } from './zoom-control.ts';

let state: BrowserState | null = null;
const menu = new Menu(receive);
const zoom = new ZoomControl(menu);

function receive(event: UiEvent): void {
  if (event.type === 'snapshot') state = event.state;
  if (!state) return;
  state = applyEvent(state, event);
  if (event.type === 'snapshot') show(state);
  zoom.render(state);
}

function show(state: BrowserState): void {
  const isPrivate = state.profiles.current === null;
  const choose = (entry: MainMenuEntry, name: string, shortcut?: Shortcut) =>
    createEntry(name, { type: 'chooseMainMenuEntry', entry }, shortcut);
  // A new window of a private one is private as well, and nothing is stored.
  const forProfiles = (...entries: HTMLElement[]) => (isPrivate ? [] : entries);
  menu.showContext(
    choose('newWindow', texts().newWindow, { key: 'N' }),
    ...forProfiles(choose('privateWindow', texts().newPrivateWindow, { key: 'N', shift: true })),
    createDivider(),
    ...forProfiles(
      choose('bookmarks', texts().bookmarks),
      choose('history', texts().history, { key: 'H', macKey: 'Y' }),
    ),
    choose('downloads', texts().downloads, { key: 'J' }),
    ...forProfiles(choose('extensions', texts().extensions)),
    createDivider(),
    zoom.create(
      state,
      zoom.createButton(
        { type: 'chooseMainMenuEntry', entry: 'fullScreen' },
        'full-screen',
        texts().fullScreen,
      ),
    ),
    choose('findOnPage', texts().findOnPage, { key: 'F' }),
    choose('print', texts().print, { key: 'P' }),
    createDivider(),
    ...forProfiles(
      choose('clearBrowsingData', texts().clearBrowsingData, {
        key: 'Delete',
        shift: true,
        macKey: '⌫',
      }),
    ),
    createEntry(texts().settings, { type: 'openSettings', place: 'anywhere' }),
  );
}

function createEntry(name: string, command: UiCommand, shortcut?: Shortcut): HTMLButtonElement {
  const title = document.createElement('span');
  title.textContent = name;
  const entry = menu.createEntry(command, title);
  entry.className = 'meow-main-entry';
  if (shortcut && state) {
    const keys = document.createElement('kbd');
    keys.textContent = describeShortcut(shortcut, state.platform);
    entry.append(keys);
  }
  return entry;
}

function createDivider(): HTMLElement {
  const divider = document.createElement('hr');
  divider.className = 's2g-divider';
  return divider;
}
