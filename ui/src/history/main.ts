import { applyAppearance } from '../appearance.ts';
import { byId, setText } from '../dom.ts';
import { connectHost } from '../host.ts';
import { applyLanguage, texts } from '../language.ts';
import type { Appearance, HistoryList, UiEvent } from '../protocol.ts';
import { appendList } from './days.ts';
import { VisitList } from './list.ts';

/** How many visits are loaded at a time, which is more than a screen shows. */
const PART = 150;

const page = byId('history', HTMLElement);
const search = byId('search', HTMLInputElement);
const end = byId('end', HTMLElement);
const send = connectHost(receive);
const visits = new VisitList(send);
let found: HistoryList | null = null;
let isPrivate = false;
/** Every search has another number. Pages of the same window hear each other's answers. */
let asked = Math.floor(Math.random() * 2 ** 31);
/** The words of the last search, and whether its answer continues the list. */
let words: string[] = [];
let isContinued = false;

const loader = new IntersectionObserver(
  ([entry]) => {
    if (entry?.isIntersecting && found?.next) find(PART, found.next);
  },
  { rootMargin: '100%' },
);

listen();
send({ type: 'ready' });

function listen(): void {
  search.addEventListener('input', () => {
    find(PART, null);
    scrollTo(0, 0);
  });
  search.addEventListener('keydown', (event) => {
    if (event.key !== 'Escape' || event.isComposing || !search.value) return;
    event.preventDefault();
    clearSearch();
  });
  byId('clear-search', HTMLButtonElement).addEventListener('click', clearSearch);
  byId('clear', HTMLButtonElement).addEventListener('click', () => {
    send({ type: 'openSettings', place: 'clearBrowsingData' });
  });
  // Whoever types here looks for something.
  document.addEventListener('keydown', (event) => {
    const isText = event.key.length === 1 && event.key !== ' ';
    const isCommand = event.ctrlKey || event.metaKey || event.altKey;
    if (isText && !isCommand && !isPrivate) search.focus();
  });
  document.addEventListener('visibilitychange', () => {
    if (!document.hidden) refresh();
  });
}

function clearSearch(): void {
  search.value = '';
  search.focus();
  search.dispatchEvent(new Event('input', { bubbles: true }));
}

function find(limit: number, before: number | null): void {
  asked = (asked + 1) % 2 ** 31;
  isContinued = before !== null;
  words = search.value.split(/\s+/).filter(Boolean);
  const command = { type: 'find', number: asked, text: search.value, before, limit } as const;
  send({ type: 'history', command });
}

/** Asks for as much as the page shows already. */
function refresh(): void {
  if (!page.hidden) find(Math.max(PART, found?.visits.length ?? 0), null);
}

function receive(event: UiEvent): void {
  switch (event.type) {
    case 'snapshot':
      isPrivate = event.state.profiles.current === null;
      if (isPrivate) limitToPrivateWindow();
      showAppearance(event.state.appearance);
      page.hidden = false;
      find(PART, null);
      return;
    case 'appearanceChanged':
      showAppearance(event.appearance);
      return;
    case 'historyChanged':
      refresh();
      return;
    case 'historyFound':
      if (event.list.number !== asked) return;
      found = isContinued && found ? appendList(found, event.list) : event.list;
      show();
  }
}

/** Leaves out what needs a history. The closed tabs stay. */
function limitToPrivateWindow(): void {
  byId('private-hint', HTMLElement).hidden = false;
  byId('clear', HTMLElement).hidden = true;
  byId('search-field', HTMLElement).hidden = true;
}

function showAppearance(appearance: Appearance): void {
  applyAppearance(appearance);
  if (!applyLanguage(appearance.language)) return;
  document.title = texts().history;
  show();
}

function show(): void {
  if (!found) return;
  visits.show(found, words);
  const { noHistory, noPagesFound } = texts();
  const reason = words.length > 0 ? noPagesFound : isPrivate ? '' : noHistory;
  setText(byId('empty', HTMLElement), visits.isEmpty ? reason : '');
  // It only reports again if it leaves and returns, but a part may have been too small.
  loader.unobserve(end);
  if (found.next !== null) loader.observe(end);
}
