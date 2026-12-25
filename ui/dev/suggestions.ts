import type { BrowserState, Rect, Suggestion, UiCommand, UiEvent } from '../src/protocol.ts';

interface Host {
  broadcast: (event: UiEvent) => void;
  activate: (tab: number) => void;
}

const PAGES: [kind: 'bookmark' | 'page', title: string, url: string][] = [
  ['bookmark', 'Ferry timetable', 'https://harbour.example/ferries'],
  ['page', 'Tide table', 'https://harbour.example/tides'],
  ['page', 'Night train tickets', 'https://railguide.example/tickets'],
  ['page', 'Tips for rye bread', 'https://bakehouse.example/recipes/rye'],
];
/** Websites that the address bar completes. */
const SITES = ['harbour.example', 'tidetables.example', 'youtube.com'];
const EARLIER = ['tide times norderney', 'train to vienna', 'night bus'];
const SEARCHES = ['times', 'tides today', 'tickets'];
const GAP = 4;

/** Shows the list below the address bar as the browser does with its window. */
export class SuggestionStand {
  readonly #state: BrowserState;
  readonly #host: Host;
  readonly #frame = document.createElement('iframe');
  #place: Rect | null = null;
  #entries: Suggestion[] = [];
  #earlier = EARLIER;
  #tab = 0;
  #text = '';

  constructor(state: BrowserState, host: Host) {
    this.#state = state;
    this.#host = host;
    this.#frame.id = 'suggestions';
    this.#frame.title = 'Suggestions';
    this.#frame.style.visibility = 'hidden';
    this.#frame.src = 'suggestions.html';
    document.body.append(this.#frame);
  }

  run(command: UiCommand): void {
    if (command.type === 'setSearchSettings') {
      this.#state.search = command.settings;
      this.#host.broadcast({ type: 'searchSettingsChanged', settings: command.settings });
    }
    if (command.type !== 'suggestions') return;
    const { command: order } = command;
    switch (order.type) {
      case 'find':
        this.#place = order.place;
        this.#tab = order.tab;
        this.#find(order.number, order.text, order.completes);
        return;
      case 'drawn':
        this.#show(order.height);
        return;
      case 'select':
        this.#host.broadcast({ type: 'suggestionSelected', index: order.index });
        return;
      case 'remove': {
        const removed = this.#entries[order.index]?.title;
        this.#earlier = this.#earlier.filter((title) => title !== removed);
        this.#find(order.number, this.#text, false);
        return;
      }
      case 'openCompleted':
        this.#hide();
        this.#host.broadcast({ type: 'suggestionChosen' });
        return;
      case 'hide':
        this.#hide();
        return;
      case 'choose':
        this.#hide();
        this.#host.broadcast({ type: 'suggestionChosen' });
        this.#open(order.index === null ? undefined : this.#entries[order.index]);
    }
  }

  #find(number: number, text: string, completes: boolean): void {
    this.#text = text;
    const typed = text.toLowerCase();
    const matches = (title: string) =>
      title
        .toLowerCase()
        .split(' ')
        .some((word) => word.startsWith(typed));
    const tabs = this.#state.tabs
      .filter(({ id, title }) => id !== this.#tab && matches(title))
      .map(({ title, url, icon }) => ({ kind: 'tab' as const, title, url, icon }));
    const icons = tabs.flatMap(({ icon }) => icon ?? []);
    const pages = PAGES.filter(([, title]) => matches(title));
    const earlier = this.#earlier.filter((title) => matches(title));
    const searches = this.#state.search.suggests ? SEARCHES : [];
    const site = SITES.find((name) => name !== typed && name.startsWith(typed));
    const isCompleted = completes && this.#state.search.completes && site !== undefined;
    const completed = isCompleted ? text + site.slice(text.length) : null;
    const start = { kind: 'page' as const, title: '', url: `https://${site ?? ''}/`, icon: null };
    this.#entries = [
      ...(isCompleted ? [start] : []),
      ...tabs.map((tab) => ({ ...tab, icon: tab.icon ? icons.indexOf(tab.icon) : null })),
      ...earlier.map((title) => ({ kind: 'earlierSearch' as const, title, url: '', icon: null })),
      ...pages.map(([kind, title, url]) => ({ kind, title, url, icon: null })),
      ...searches.map((title) => ({ kind: 'search' as const, title, url: '', icon: null })),
    ];
    const searchEngine = text.includes('.') ? null : 'Google';
    const selected = isCompleted ? 0 : null;
    const entries = this.#entries;
    const list = { number, text, completed, searchEngine, entries, selected, icons };
    this.#host.broadcast({ type: 'suggestions', list });
  }

  #open(entry: Suggestion | undefined): void {
    const tab = this.#state.tabs.find(({ url }) => url === entry?.url);
    if (tab) this.#host.activate(tab.id);
  }

  #show(height: number): void {
    if (!this.#place) return;
    const { x, y, width, height: above } = this.#place;
    const { style } = this.#frame;
    style.insetInlineStart = `${String(x)}px`;
    style.insetBlockStart = `${String(y + above + GAP)}px`;
    style.inlineSize = `${String(width)}px`;
    style.blockSize = `${String(height)}px`;
    style.visibility = 'visible';
  }

  #hide(): void {
    this.#place = null;
    this.#frame.style.visibility = 'hidden';
  }
}
