import { activeTab, applyEvent } from '../browser/state.ts';
import { createIcon, setLabel, setText } from '../dom.ts';
import { texts } from '../language.ts';
import { formatPercent } from '../percent.ts';
import type { BrowserState, MainMenuEntry, TabId, UiCommand, UiEvent } from '../protocol.ts';
import { Menu } from './menu.ts';
import { describeShortcut, type Shortcut } from './shortcut.ts';

let state: BrowserState | null = null;
let showZoom: ((state: BrowserState) => void) | null = null;
const menu = new Menu(receive);

function receive(event: UiEvent): void {
  if (event.type === 'snapshot') state = event.state;
  if (!state) return;
  state = applyEvent(state, event);
  if (event.type === 'snapshot') show(state);
  showZoom?.(state);
}

function show(state: BrowserState): void {
  const isGuest = state.profiles.current === null;
  const choose = (entry: MainMenuEntry, name: string, shortcut?: Shortcut) =>
    createEntry(name, { type: 'chooseMainMenuEntry', entry }, shortcut);
  // A guest already is in a private window and has nothing stored.
  const forProfiles = (...entries: HTMLElement[]) => (isGuest ? [] : entries);
  menu.showContext(
    choose('newWindow', texts().newWindow, { key: 'N' }),
    ...forProfiles(choose('privateWindow', texts().newGuestWindow, { key: 'N', shift: true })),
    createDivider(),
    choose('bookmarks', texts().bookmarks),
    ...forProfiles(choose('history', texts().history, { key: 'H', macKey: 'Y' })),
    choose('downloads', texts().downloads, { key: 'J' }),
    ...forProfiles(choose('extensions', texts().extensions)),
    createDivider(),
    createZoom(activeTab(state)?.id ?? null),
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

/** The size of the visible page. The menu stays open while the user changes it. */
function createZoom(id: TabId | null): HTMLElement {
  const step = (step: 'enlarge' | 'shrink', icon: string, label: string) =>
    createZoomButton(id !== null && { type: 'zoom', id, step }, icon, label);
  const shrink = step('shrink', 'minus', texts().zoomOut);
  const enlarge = step('enlarge', 'plus', texts().zoomIn);
  const name = document.createElement('span');
  name.textContent = texts().zoom;
  const percent = document.createElement('output');
  const row = document.createElement('div');
  row.role = 'group';
  row.ariaLabel = texts().zoom;
  row.className = 'meow-zoom';
  row.append(
    name,
    shrink,
    percent,
    enlarge,
    createZoomButton(
      { type: 'chooseMainMenuEntry', entry: 'fullScreen' },
      'full-screen',
      texts().fullScreen,
    ),
  );
  showZoom = (state) => {
    const zoom = activeTab(state)?.zoom;
    setText(percent, formatPercent(zoom?.percent ?? 100));
    shrink.ariaDisabled = String(!zoom?.canShrink);
    enlarge.ariaDisabled = String(!zoom?.canEnlarge);
  };
  return row;
}

function createZoomButton(command: UiCommand | false, icon: string, label: string): HTMLElement {
  const button = menu.createEntry(command, createIcon(icon));
  setLabel(button, label);
  return button;
}

function createDivider(): HTMLElement {
  const divider = document.createElement('hr');
  divider.className = 's2g-divider';
  return divider;
}
