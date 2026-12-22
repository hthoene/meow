import { applyAppearance } from '../appearance.ts';
import { byId, setText } from '../dom.ts';
import { isUnfinished } from '../downloads.ts';
import { connectHost } from '../host.ts';
import { applyLanguage, texts } from '../language.ts';
import type { Download, UiEvent } from '../protocol.ts';
import { DownloadRow } from './download-row.ts';

/** What the user is asked, depending on the address. */
const QUESTIONS = {
  '#close': 'cancelDownloadsAndClose',
  '#restart': 'cancelDownloadsAndRestart',
} as const;

const page = byId('downloads', HTMLElement);
const list = byId('list', HTMLElement);
const empty = byId('empty', HTMLElement);
const clear = byId('clear', HTMLButtonElement);
const question = byId('question', HTMLElement);
const lose = byId('lose', HTMLButtonElement);
const command = Object.entries(QUESTIONS).find(([hash]) => hash === location.hash)?.[1];
const rows = new Map<number, DownloadRow>();

const send = connectHost(receive);
clear.addEventListener('click', () => {
  send({ type: 'clearDownloads' });
});
lose.addEventListener('click', () => {
  if (command) send({ type: command });
});
byId('keep-loading', HTMLButtonElement).addEventListener('click', () => {
  // The menu closes when it loses the focus.
  send({ type: 'focusInterface' });
});
page.addEventListener('keydown', moveBetweenRows);
send({ type: 'ready' });

function receive(event: UiEvent): void {
  if (event.type === 'downloadsChanged') show(event.downloads);
  if (event.type !== 'snapshot') return;
  applyAppearance(event.state.appearance);
  applyLanguage(event.state.appearance.language);
  show(event.state.downloads);
  page.hidden = false;
  if (question.hidden) page.focus();
  else byId('keep-loading', HTMLButtonElement).focus();
}

function show(downloads: Download[]): void {
  const focused = [...rows.values()].findIndex(({ element }) =>
    element.contains(document.activeElement),
  );
  const ids = new Set(downloads.map(({ id }) => id));
  for (const [id, row] of rows) {
    if (ids.has(id)) continue;
    row.element.remove();
    rows.delete(id);
  }
  downloads.forEach((download, index) => {
    const row = rows.get(download.id) ?? createRow(download.id);
    row.show(download);
    const place = list.children[index] ?? null;
    if (place !== row.element) list.insertBefore(row.element, place);
  });
  const isLost = focused >= 0 && document.activeElement === document.body;
  if (isLost) (orderedRows()[Math.min(focused, rows.size - 1)] ?? page).focus();
  empty.hidden = downloads.length > 0;
  clear.hidden = downloads.every(isUnfinished);
  ask(downloads.filter(isUnfinished).length);
}

function createRow(id: number): DownloadRow {
  const row = new DownloadRow(id, (action) => {
    send({ type: 'controlDownload', id, action });
  });
  rows.set(id, row);
  return row;
}

/** Nothing is left to ask about once every download has finished. */
function ask(unfinished: number): void {
  question.hidden = !command || unfinished === 0;
  if (!command || question.hidden) return;
  const { title, loss, confirm } = texts().downloadQuestions[command];
  setText(byId('question-title', HTMLElement), title);
  setText(byId('question-loss', HTMLElement), loss(unfinished));
  setText(lose, confirm);
}

function orderedRows(): DownloadRow[] {
  const all = [...rows.values()];
  return [...list.children].flatMap((element) => all.filter((row) => row.element === element));
}

function moveBetweenRows(event: KeyboardEvent): void {
  const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
  if (step === undefined) return;
  const all = orderedRows();
  const current = all.findIndex(({ element }) => element.contains(document.activeElement));
  const next = current < 0 ? 0 : current + step;
  event.preventDefault();
  all[Math.min(Math.max(next, 0), all.length - 1)]?.focus();
}
