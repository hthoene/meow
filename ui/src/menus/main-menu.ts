import { applyEvent } from '../browser/state.ts';
import { texts } from '../language.ts';
import type {
  BrowserAction,
  BrowserState,
  MainMenuEntry,
  UiCommand,
  UiEvent,
} from '../protocol.ts';
import { describeKeys, keysOf } from '../shortcut.ts';
import { Menu } from './menu.ts';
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
  const choose = (entry: MainMenuEntry, name: string, action?: BrowserAction) =>
    createEntry(name, { type: 'chooseMainMenuEntry', entry }, action);
  // A new window of a private one is private as well, and nothing is stored.
  const forProfiles = (...entries: HTMLElement[]) => (isPrivate ? [] : entries);
  menu.showContext(
    choose('newWindow', texts().newWindow, 'newWindow'),
    ...forProfiles(choose('privateWindow', texts().newPrivateWindow, 'privateWindow')),
    createDivider(),
    ...forProfiles(
      choose('bookmarks', texts().bookmarks),
      choose('history', texts().history, 'history'),
    ),
    choose('downloads', texts().downloads, 'downloads'),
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
    choose('findOnPage', texts().findOnPage, 'findOnPage'),
    choose('print', texts().print, 'print'),
    createDivider(),
    ...forProfiles(choose('clearBrowsingData', texts().clearBrowsingData, 'clearBrowsingData')),
    createEntry(texts().settings, { type: 'openSettings', place: 'anywhere' }),
  );
}

function createEntry(name: string, command: UiCommand, action?: BrowserAction): HTMLButtonElement {
  const title = document.createElement('span');
  title.textContent = name;
  const entry = menu.createEntry(command, title);
  entry.className = 'meow-main-entry';
  const keys = action && state ? keysOf(state.shortcuts, action) : null;
  if (keys !== null && state) {
    const shortcut = document.createElement('kbd');
    shortcut.textContent = describeKeys(keys, state.platform);
    entry.append(shortcut);
  }
  return entry;
}

function createDivider(): HTMLElement {
  const divider = document.createElement('hr');
  divider.className = 's2g-divider';
  return divider;
}
