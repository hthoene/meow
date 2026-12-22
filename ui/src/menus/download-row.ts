import { createIcon, setAttribute, setLabel, setText } from '../dom.ts';
import { describeState, progressOf } from '../downloads.ts';
import { texts } from '../language.ts';
import type { Download, DownloadAction, DownloadState } from '../protocol.ts';

type StateName = DownloadState['type'];

const ICONS = {
  pause: 'pause',
  resume: 'resume',
  cancel: 'close',
  retry: 'retry',
  reveal: 'folder',
  remove: 'close',
} as const satisfies Partial<Record<DownloadAction, string>>;

/** The buttons with an icon beside the name. */
const ACTIONS: Record<StateName, (keyof typeof ICONS)[]> = {
  running: ['pause', 'cancel'],
  paused: ['resume', 'cancel'],
  dangerous: [],
  finished: ['reveal', 'remove'],
  missing: ['remove'],
  cancelled: ['retry', 'remove'],
  failed: ['retry', 'remove'],
};

/** A download in the menu. It keeps its elements while the progress changes. */
export class DownloadRow {
  readonly element = document.createElement('li');
  readonly #name = document.createElement('span');
  readonly #state = document.createElement('span');
  readonly #progress = document.createElement('progress');
  readonly #run: (action: DownloadAction) => void;
  #shown: StateName | null = null;

  constructor(id: number, run: (action: DownloadAction) => void) {
    this.#run = run;
    this.element.className = 'meow-download';
    this.element.tabIndex = -1;
    this.#name.className = 'meow-download-name';
    this.#name.id = `download-${String(id)}`;
    this.#state.className = 'meow-download-state';
    this.#progress.className = 's2g-progress';
    this.#progress.setAttribute('aria-labelledby', this.#name.id);
  }

  show(download: Download): void {
    const { name, state } = download;
    setText(this.#name, name);
    setAttribute(this.#name, 'title', name);
    setText(this.#state, describeState(download));
    if (state.type !== this.#shown) {
      const hadFocus = this.element.contains(document.activeElement);
      this.#shown = state.type;
      this.#build(state.type, name);
      if (hadFocus) this.focus();
    }
    const progress = progressOf([download]);
    if (progress === null) this.#progress.removeAttribute('value');
    else this.#progress.value = progress;
  }

  focus(): void {
    (this.element.querySelector('button') ?? this.element).focus();
  }

  #build(state: StateName, name: string): void {
    const actions = document.createElement('div');
    actions.className = 'meow-download-actions';
    actions.append(...ACTIONS[state].map((action) => this.#createAction(action, name)));
    const parts = [this.#createText(state), actions];
    const isLoading = state === 'running' || state === 'paused';
    this.element.replaceChildren(
      ...parts,
      ...(isLoading ? [this.#progress] : []),
      ...(state === 'dangerous' ? [this.#createChoice()] : []),
    );
    this.element.toggleAttribute('data-attention', state === 'dangerous' || state === 'failed');
    this.element.toggleAttribute('data-lost', state === 'cancelled' || state === 'missing');
  }

  /** A finished file opens with a click on its name. */
  #createText(state: StateName): HTMLElement {
    const isFinished = state === 'finished';
    const text = document.createElement(isFinished ? 'button' : 'div');
    text.className = `meow-download-text${isFinished ? ' meow-download-open' : ''}`;
    text.append(this.#name, this.#state);
    if (text instanceof HTMLButtonElement) {
      text.type = 'button';
      this.#onClick(text, 'open');
    }
    return text;
  }

  #createAction(action: keyof typeof ICONS, name: string): HTMLButtonElement {
    const button = document.createElement('button');
    button.type = 'button';
    button.className = 'meow-download-action';
    button.append(createIcon(ICONS[action]));
    setLabel(button, texts().downloadActions[action]);
    button.setAttribute('aria-label', `${texts().downloadActions[action]}: ${name}`);
    this.#onClick(button, action);
    return button;
  }

  /** Chromium holds the file back until the user has decided. */
  #createChoice(): HTMLElement {
    const choice = document.createElement('div');
    choice.className = 'meow-download-choice';
    for (const action of ['discard', 'keep'] as const) {
      const button = document.createElement('button');
      button.type = 'button';
      button.className = 's2g-button';
      button.textContent = texts().downloadActions[action];
      button.setAttribute('aria-describedby', this.#name.id);
      this.#onClick(button, action);
      choice.append(button);
    }
    return choice;
  }

  #onClick(button: HTMLButtonElement, action: DownloadAction): void {
    button.addEventListener('click', () => {
      this.#run(action);
    });
  }
}
