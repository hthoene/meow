import { byId, setText } from '../dom.ts';
import type { SendCommand } from '../host.ts';
import type { DownloadButton, DownloadSettings } from '../protocol.ts';
import { Choice } from './choice.ts';
import { createBox, createRow, createSegments, createSwitch } from './row.ts';

/** Where files are saved and when the toolbar has a button for them. */
export class DownloadSection {
  readonly #send: SendCommand;
  readonly #folder = createBox('s2g-form-field-hint');
  readonly #reset = createButton('systemFolder');
  readonly #ask = createSwitch();
  readonly #button: Choice<DownloadButton>;
  #settings: DownloadSettings | null = null;

  constructor(send: SendCommand) {
    this.#send = send;
    byId('download-options', HTMLElement).append(
      this.#createFolderRow(),
      createRow('askDownloadPlace', this.#ask),
      createRow(
        'downloadButtonShown',
        createSegments('download-button', { automatic: 'automatic', always: 'always' }),
      ),
    );
    this.#button = new Choice<DownloadButton>('download-button', (button) => {
      this.#change({ button });
    });
    this.#ask.addEventListener('change', () => {
      this.#change({ ask: this.#ask.checked });
    });
  }

  show(settings: DownloadSettings, folder: string): void {
    this.#settings = settings;
    setText(this.#folder, folder);
    this.#reset.hidden = settings.folder === null;
    this.#ask.checked = settings.ask;
    this.#button.show(settings.button);
  }

  #createFolderRow(): HTMLElement {
    const title = createBox('meow-row-label');
    const change = createButton('change');
    title.id = 'download-folder-title';
    title.dataset['text'] = 'downloadFolder';
    this.#folder.id = 'download-folder';
    for (const button of [this.#reset, change]) {
      button.setAttribute('aria-describedby', `${title.id} ${this.#folder.id}`);
    }
    this.#reset.addEventListener('click', () => {
      this.#change({ folder: null });
    });
    change.addEventListener('click', () => {
      this.#send({ type: 'chooseDownloadFolder' });
    });
    return createBox(
      's2g-setting-row',
      createBox('s2g-setting-row-text', title, this.#folder),
      createBox('s2g-setting-row-control meow-row-buttons', this.#reset, change),
    );
  }

  #change(change: Partial<DownloadSettings>): void {
    if (!this.#settings) return;
    this.#settings = { ...this.#settings, ...change };
    this.#send({ type: 'setDownloadSettings', settings: this.#settings });
  }
}

function createButton(text: 'change' | 'systemFolder'): HTMLButtonElement {
  const button = document.createElement('button');
  button.id = `${text}-download-folder`;
  button.type = 'button';
  button.className = 's2g-button';
  button.dataset['text'] = text;
  return button;
}
