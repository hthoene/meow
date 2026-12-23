import { connectDialog } from '@slop2gether/theme/components/dialog.mjs';

import { byId, setText } from '../dom.ts';
import { formatSize } from '../downloads.ts';
import type { SendCommand } from '../host.ts';
import { texts } from '../language.ts';
import type { BrowsingData, TimeSpan, UiEvent } from '../protocol.ts';
import { Choice } from './choice.ts';
import { createBox, createRow, createSegments } from './row.ts';

/** The address that opens the dialog. */
const CLEAR = '#privacy/clear';
const PRIVACY = '#privacy';

type Kind = keyof BrowsingData;

/** What the dialog offers, with the name of the text for each and whether it is chosen at first. */
const KINDS = {
  history: { text: 'history', isChosen: true },
  cookies: { text: 'cookies', isChosen: false },
  cache: { text: 'cache', isChosen: true },
  downloads: { text: 'downloadList', isChosen: false },
} as const satisfies Record<Kind, { text: string; isChosen: boolean }>;

/** The row that opens the dialog in which the user clears browsing data. */
export class BrowsingDataRow {
  readonly #send: SendCommand;
  readonly #row = byId('browsing-data', HTMLElement);
  readonly #status = byId('browsing-data-status', HTMLElement);
  readonly #dialog = document.createElement('dialog');
  readonly #problem = createBox('meow-clear-problem');
  readonly #accept = createButton('submit');
  readonly #kinds = {
    history: createKind('history'),
    cookies: createKind('cookies'),
    cache: createKind('cache'),
    downloads: createKind('downloads'),
  };
  readonly #spans: Choice<TimeSpan>;
  #span: TimeSpan = 'lastHour';
  #pages: number | null = null;
  #cacheBytes: number | null = null;
  #isClearing = false;
  /** Private windows leave nothing behind. */
  #isRemoved = false;

  constructor(send: SendCommand) {
    this.#send = send;
    this.#createRow();
    this.#createDialog();
    this.#spans = new Choice<TimeSpan>('time-span', (span) => {
      this.#choose(span);
    });
    this.#listen();
  }

  /** Must happen before the address is used. */
  remove(): void {
    this.#isRemoved = true;
    this.#row.remove();
  }

  receive(event: UiEvent): void {
    if (event.type === 'visitedPagesCounted' && event.span === this.#span) {
      this.#pages = event.count;
    }
    if (event.type === 'cacheMeasured') this.#cacheBytes = event.sizeBytes;
    if (event.type === 'browsingDataCleared') this.#finish(event.isComplete);
    this.translate();
  }

  /** Writes the texts that are not the same all the time. */
  translate(): void {
    const { historyData, cookiesHint, cacheData, downloadListHint, clear, clearing } = texts();
    const size = this.#cacheBytes === null ? null : formatSize(this.#cacheBytes);
    setText(this.#kinds.history.hint, historyData(this.#pages));
    setText(this.#kinds.cookies.hint, cookiesHint);
    setText(this.#kinds.cache.hint, cacheData(size, this.#span !== 'all'));
    setText(this.#kinds.downloads.hint, downloadListHint);
    setText(this.#accept, this.#isClearing ? clearing : clear);
    const isAnyChosen = Object.values(this.#kinds).some(({ input }) => input.checked);
    this.#accept.disabled = this.#isClearing || !isAnyChosen;
  }

  /** The menu, a shortcut and the page with the history lead here. */
  openRequested(): void {
    if (location.hash !== CLEAR) return;
    history.replaceState(null, '', PRIVACY);
    if (!this.#isRemoved) this.#open();
  }

  #createRow(): void {
    const button = createButton('button');
    button.dataset['text'] = 'clearData';
    this.#row.append(createRow('browsingData', button));
    // Its own text says what it does.
    button.setAttribute('aria-labelledby', `${button.id} browsingData-title`);
    button.addEventListener('click', () => {
      this.#open();
    });
  }

  #createDialog(): void {
    const title = document.createElement('h2');
    const form = document.createElement('form');
    const cancel = createButton('button');
    const spans = createSegments('time-span', {
      lastHour: 'lastHour',
      lastDay: 'lastDay',
      lastWeek: 'lastWeek',
      all: 'all',
    });
    const kinds = Object.values(this.#kinds).map(({ element }) => element);
    title.id = 'clear-dialog-title';
    title.className = 's2g-dialog-title';
    title.dataset['text'] = 'clearBrowsingData';
    spans.dataset['label'] = 'timeSpan';
    cancel.dataset['text'] = 'cancel';
    this.#problem.role = 'alert';
    this.#accept.dataset['variant'] = 'primary';
    form.className = 's2g-dialog-form';
    form.append(
      title,
      createBox('s2g-dialog-body', spans, createBox('meow-clear-kinds', ...kinds)),
      this.#problem,
      createBox('s2g-dialog-actions', cancel, this.#accept),
    );
    this.#dialog.className = 's2g-dialog meow-slim-scrollbar';
    this.#dialog.setAttribute('closedby', 'any');
    this.#dialog.setAttribute('aria-labelledby', title.id);
    this.#dialog.append(form);
    document.body.append(this.#dialog);
    connectDialog(this.#dialog);
    cancel.addEventListener('click', () => {
      this.#dialog.requestClose();
    });
    form.addEventListener('change', () => {
      this.translate();
    });
    form.addEventListener('submit', (event) => {
      event.preventDefault();
      this.#clear();
    });
  }

  #listen(): void {
    addEventListener('hashchange', () => {
      this.openRequested();
    });
  }

  #open(): void {
    if (this.#dialog.open) return;
    this.#status.textContent = '';
    if (!this.#isClearing) {
      this.#problem.textContent = '';
      for (const { input } of Object.values(this.#kinds)) input.checked = input.defaultChecked;
      this.#choose('lastHour');
    }
    this.#send({ type: 'browsingData', command: { type: 'measureCache' } });
    this.#dialog.showModal();
  }

  #choose(span: TimeSpan): void {
    this.#span = span;
    this.#spans.show(span);
    this.#send({ type: 'browsingData', command: { type: 'countPages', span } });
    this.translate();
  }

  #clear(): void {
    const { history, cookies, cache, downloads } = this.#kinds;
    const data: BrowsingData = {
      history: history.input.checked,
      cookies: cookies.input.checked,
      cache: cache.input.checked,
      downloads: downloads.input.checked,
    };
    this.#isClearing = true;
    this.#problem.textContent = '';
    this.#send({ type: 'browsingData', command: { type: 'clear', span: this.#span, data } });
    this.translate();
  }

  #finish(isComplete: boolean): void {
    if (!this.#isClearing) return;
    this.#isClearing = false;
    if (isComplete) {
      this.#dialog.close();
      setText(this.#status, texts().dataCleared);
      return;
    }
    // The user may have closed the dialog in the meantime.
    setText(this.#dialog.open ? this.#problem : this.#status, texts().dataNotCleared);
  }
}

function createButton(type: 'button' | 'submit'): HTMLButtonElement {
  const button = document.createElement('button');
  button.type = type;
  button.className = 's2g-button';
  return button;
}

function createKind(kind: Kind) {
  const { text, isChosen } = KINDS[kind];
  const input = document.createElement('input');
  const element = document.createElement('label');
  const title = document.createElement('div');
  const hint = createBox('s2g-form-field-hint');
  input.type = 'checkbox';
  input.className = 's2g-checkbox';
  input.defaultChecked = isChosen;
  hint.id = `clear-${kind}-hint`;
  title.id = `clear-${kind}-title`;
  title.dataset['text'] = text;
  input.setAttribute('aria-labelledby', title.id);
  input.setAttribute('aria-describedby', hint.id);
  element.className = 's2g-choice';
  element.append(input, createBox('meow-clear-kind', title, hint));
  return { element, input, hint };
}
