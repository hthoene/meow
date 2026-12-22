import { splitAddress } from '../browser/address.ts';
import { texts } from '../language.ts';
import type {
  ClosedTab,
  GatheredTab,
  TabMenuContent,
  TabMenuTopic,
  UiCommand,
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
  scrollTo(0, 0);
  menu.showContext(...createEntries(content));
}

function createEntries(content: TabMenuContent): HTMLElement[] {
  switch (content.type) {
    case 'tab':
      return [...createTabEntries(content), createDivider(), ...createReopen(content.canReopen)];
    case 'bar':
      return [createEntry(texts().newTab, { type: 'newTab' }), ...createReopen(content.canReopen)];
    case 'recentlyClosed':
      return [createBack(), ...content.tabs.map(createClosed)];
    case 'gathered':
      return [createHeading(content.name), ...content.tabs.map(createGathered)];
  }
}

function createTabEntries({
  id,
  pinned,
  hasOthers,
  hasNext,
}: Extract<TabMenuContent, { type: 'tab' }>): HTMLElement[] {
  const pin = pinned ? texts().unpinTab : texts().pinTab;
  return [
    createEntry(texts().reload, { type: 'reload', id }),
    createEntry(texts().duplicateTab, { type: 'duplicateTab', id }),
    createEntry(pin, { type: 'pinTab', id, pinned: !pinned }),
    createDivider(),
    createEntry(texts().close, { type: 'closeTab', id }),
    createEntry(texts().closeOtherTabs, hasOthers && { type: 'closeOtherTabs', id }),
    createEntry(texts().closeTabsAfter, hasNext && { type: 'closeTabsAfter', id }),
  ];
}

function createReopen(canReopen: boolean): HTMLElement[] {
  const recent = createEntry(
    texts().recentlyClosed,
    canReopen && { type: 'describeTabMenu', topic: { type: 'recentlyClosed' } },
  );
  recent.ariaHasPopup = 'menu';
  return [createEntry(texts().reopenTab, canReopen && { type: 'reopenTab', id: null }), recent];
}

function createBack(): HTMLElement {
  const back = createEntry(texts().recentlyClosed, { type: 'describeTabMenu', topic: origin });
  back.dataset['back'] = '';
  back.ariaDescription = texts().back;
  return back;
}

function createClosed({ id, title, url }: ClosedTab): HTMLElement {
  const { host } = splitAddress(url);
  const entry = createEntry(title || url, { type: 'reopenTab', id });
  const website = document.createElement('small');
  website.textContent = host;
  entry.title = url;
  if (host) entry.append(website);
  return entry;
}

function createHeading(name: string): HTMLElement {
  const heading = document.createElement('p');
  heading.className = 'meow-menu-heading';
  heading.textContent = name;
  return heading;
}

/** The website is known from the heading, so only the rest of the address tells pages apart. */
function createGathered({ id, title, url }: GatheredTab): HTMLElement {
  const { after } = splitAddress(url);
  const entry = createEntry(title || url, { type: 'activateTab', id });
  const page = document.createElement('small');
  page.textContent = after;
  entry.title = url;
  if (title && after) entry.append(page);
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
