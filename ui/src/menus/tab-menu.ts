import { isWebsite, splitAddress } from '../browser/address.ts';
import { tabTitle } from '../browser/tab-view.ts';
import { texts } from '../language.ts';
import type {
  ClosedTab,
  OtherWindow,
  TabId,
  TabMenuContent,
  TabMenuTopic,
  TabTransfer,
  UiCommand,
  WindowId,
} from '../protocol.ts';
import { Menu } from './menu.ts';

/** What the menu was opened for, to return to it from the closed tabs. */
let origin: TabMenuTopic = { type: 'bar' };
const menu = new Menu(
  (event) => {
    if (event.type === 'tabMenu') show(event.menu.content);
  },
  { type: 'describeTabMenu', topic: null },
);

function show(content: TabMenuContent): void {
  if (content.type === 'tab') origin = { type: 'tab', id: content.id };
  menu.showContext(...createEntries(content));
}

function createEntries(content: TabMenuContent): HTMLElement[] {
  switch (content.type) {
    case 'tab':
      return [...createTabEntries(content), createDivider(), ...createReopen(content.canReopen)];
    case 'bar':
      return [
        createEntry(texts().newTab, { type: 'newTab' }),
        ...createReopen(content.canReopen),
        ...createMerge(content.otherWindows),
      ];
    case 'merge':
      return createSources(content.windows);
    case 'windows':
      return createWindows(content);
    case 'recentlyClosed':
      return [createBack(texts().recentlyClosed), ...content.tabs.map(createClosed)];
  }
}

function createTabEntries({
  id,
  pinned,
  hasOthers,
  hasNext,
  transfer,
}: Extract<TabMenuContent, { type: 'tab' }>): HTMLElement[] {
  const pin = pinned ? texts().unpinTab : texts().pinTab;
  return [
    createEntry(texts().reload, { type: 'reload', id }),
    createEntry(texts().duplicateTab, { type: 'duplicateTab', id }),
    createEntry(pin, { type: 'pinTab', id, pinned: !pinned }),
    ...createTransfer(id, transfer),
    createDivider(),
    createEntry(texts().close, { type: 'closeTab', id }),
    createEntry(texts().closeOtherTabs, hasOthers && { type: 'closeOtherTabs', id }),
    createEntry(texts().closeTabsAfter, hasNext && { type: 'closeTabsAfter', id }),
  ];
}

function createReopen(canReopen: boolean): HTMLElement[] {
  const recent = createSubmenu(texts().recentlyClosed, canReopen && { type: 'recentlyClosed' });
  return [createEntry(texts().reopenTab, canReopen && { type: 'reopenTab', id: null }), recent];
}

function createTransfer(id: TabId, transfer: TabTransfer): HTMLElement[] {
  switch (transfer) {
    case 'impossible':
      return [];
    case 'windows':
      return [createSubmenu(texts().moveToWindow, { type: 'windows', id })];
    case 'nowhere':
      return [createEntry(texts().moveToNewWindow, false)];
    case 'newWindow':
      return [createEntry(texts().moveToNewWindow, moveTo(id, null))];
  }
}

function createWindows({
  id,
  canLeave,
  windows,
}: Extract<TabMenuContent, { type: 'windows' }>): HTMLElement[] {
  return [
    createBack(texts().moveToWindow),
    createEntry(texts().newWindow, canLeave && moveTo(id, null)),
    createDivider(),
    ...windows.map((window) => createWindow(window, moveTo(id, window.id))),
  ];
}

/** With a single other window, there is nothing to choose. */
function createMerge(otherWindows: number): HTMLElement[] {
  if (otherWindows === 0) return [];
  const entry =
    otherWindows === 1
      ? createEntry(texts().mergeWindow, mergeFrom(null))
      : createSubmenu(texts().mergeWindows, { type: 'merge' });
  return [createDivider(), entry];
}

function createSources(windows: OtherWindow[]): HTMLElement[] {
  return [
    createBack(texts().mergeWindows),
    createEntry(texts().allWindows, mergeFrom(null)),
    createDivider(),
    ...windows.map((window) => createWindow(window, mergeFrom(window.id))),
  ];
}

function createWindow({ tab, others }: OtherWindow, command: UiCommand): HTMLElement {
  const entry = createEntry(tabTitle(tab), command);
  entry.title = tabTitle(tab);
  if (others > 0) entry.append(createNote(texts().otherTabs(others)));
  return entry;
}

function mergeFrom(window: WindowId | null): UiCommand {
  return { type: 'transfer', command: { type: 'merge', window } };
}

function moveTo(id: TabId, window: WindowId | null): UiCommand {
  return { type: 'transfer', command: { type: 'move', id, window } };
}

function createSubmenu(name: string, topic: TabMenuTopic | false): HTMLElement {
  const entry = createEntry(name, topic && { type: 'describeTabMenu', topic });
  entry.ariaHasPopup = 'menu';
  return entry;
}

function createNote(text: string): HTMLElement {
  const note = document.createElement('small');
  note.textContent = text;
  return note;
}

function createBack(name: string): HTMLElement {
  const back = createEntry(name, { type: 'describeTabMenu', topic: origin });
  back.dataset['back'] = '';
  back.ariaDescription = texts().back;
  return back;
}

function createClosed({ id, title, url }: ClosedTab): HTMLElement {
  const { host } = isWebsite(url) ? new URL(url) : splitAddress(url, null);
  const entry = createEntry(title || url, { type: 'reopenTab', id });
  entry.title = url;
  if (host) entry.append(createNote(host.replace(/^www\./, '')));
  return entry;
}

function createDivider(): HTMLElement {
  const divider = document.createElement('hr');
  divider.className = 's2g-divider';
  return divider;
}

/** An entry without a command shows that it exists, but not now. */
function createEntry(name: string, command: UiCommand | false): HTMLButtonElement {
  const title = document.createElement('span');
  title.textContent = name;
  const entry = menu.createEntry(command, title);
  entry.className = 'meow-entry';
  return entry;
}
