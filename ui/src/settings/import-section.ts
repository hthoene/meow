import { connectDialog } from '@slop2gether/theme/components/dialog.mjs';
import { connectSelect } from '@slop2gether/theme/components/select.mjs';

import { byId, setText } from '../dom.ts';
import type { SendCommand } from '../host.ts';
import { texts } from '../language.ts';
import type { BrowserKind, OtherProfile, UiEvent } from '../protocol.ts';
import { ImportSummary } from './import-summary.ts';
import { createBox, createButton, createCheckbox, createRow } from './row.ts';

/** The browsers with their names, and where the user gets a file with the passwords. */
const BROWSERS = {
  chrome: { name: 'Chrome', steps: 'chromium', address: 'chrome://password-manager/settings' },
  edge: { name: 'Edge', steps: 'edge', address: 'edge://settings/autofill/passwords' },
  firefox: { name: 'Firefox', steps: 'firefox', address: 'about:logins' },
  brave: { name: 'Brave', steps: 'chromium', address: 'brave://password-manager/settings' },
  vivaldi: { name: 'Vivaldi', steps: 'chromium', address: 'vivaldi://password-manager/settings' },
  chromium: { name: 'Chromium', steps: 'chromium', address: 'chrome://password-manager/settings' },
} as const satisfies Record<BrowserKind, { name: string; steps: string; address: string }>;

/** The row that opens the dialog in which the user copies the data of another browser. */
export class ImportSection {
  readonly #send: SendCommand;
  readonly #dialog = document.createElement('dialog');
  readonly #title = document.createElement('h2');
  readonly #form = document.createElement('form');
  readonly #source = document.createElement('select');
  readonly #sourceField = this.#createSourceField();
  readonly #nothingFound = createBox('s2g-form-field-hint');
  readonly #bookmarks = createCheckbox('import-bookmarks', 'bookmarks');
  readonly #history = createCheckbox('import-history', 'history');
  readonly #passwords = createCheckbox('import-passwords', 'passwords');
  readonly #steps = document.createElement('ol');
  readonly #choose = createButton('button');
  readonly #fileName = document.createElement('span');
  readonly #fileBox = this.#createFileBox();
  readonly #accept = createButton('submit');
  readonly #summary = new ImportSummary(() => {
    this.#dialog.close();
  });
  readonly #picker: ReturnType<typeof connectSelect>;
  /** Null until Meow has looked for them. */
  #profiles: OtherProfile[] | null = null;
  #file: string | null = null;
  #isRunning = false;

  constructor(send: SendCommand) {
    this.#send = send;
    const button = createButton('button');
    button.dataset['text'] = 'importOpen';
    button.setAttribute('aria-haspopup', 'dialog');
    byId('system-options', HTMLElement).append(createRow('importData', button));
    button.addEventListener('click', () => {
      this.#open();
    });
    this.#createDialog();
    this.#picker = connectSelect(this.#source);
    this.#listen();
  }

  receive(event: UiEvent): void {
    if (event.type === 'otherProfilesFound') this.#showProfiles(event.profiles);
    if (event.type === 'passwordFileChosen') this.#file = event.name;
    if (event.type === 'importFinished') {
      this.#isRunning = false;
      this.#form.hidden = true;
      this.#summary.show(event.result, this.#file);
    }
    this.translate();
  }

  /** Writes the texts that are not the same all the time. */
  translate(): void {
    const { importStart, importing, importFinished, importData, noFileChosen } = texts();
    setText(this.#title, this.#form.hidden ? importFinished : importData);
    setText(this.#nothingFound, texts().noOtherBrowser);
    setText(this.#bookmarks.hint, texts().importBookmarksHint);
    setText(this.#history.hint, texts().importHistoryHint);
    setText(this.#passwords.hint, texts().importPasswordsHint);
    setText(this.#fileName, this.#file ?? noFileChosen);
    setText(this.#accept, this.#isRunning ? importing : importStart);
    this.#showSteps();
    this.#update();
    this.#summary.translate();
  }

  #open(): void {
    if (this.#dialog.open) return;
    if (!this.#isRunning && !this.#summary.isUnread) {
      this.#form.hidden = false;
      this.#summary.hide();
      this.#profiles = null;
      this.#bookmarks.input.checked = true;
      this.#history.input.checked = true;
      this.#passwords.input.checked = false;
      this.#send({ type: 'import', command: { type: 'findBrowsers' } });
    }
    this.translate();
    this.#dialog.showModal();
    this.#summary.opened();
  }

  #showProfiles(profiles: OtherProfile[]): void {
    this.#profiles = profiles;
    const options = profiles.map(({ id, browser, name }) => {
      const isOnly = profiles.filter((other) => other.browser === browser).length === 1;
      const { name: title } = BROWSERS[browser];
      return new Option(isOnly ? title : texts().importSource(title, name), String(id));
    });
    this.#source.replaceChildren(...options);
    this.#picker.update();
    if (profiles.length > 0) return;
    this.#bookmarks.input.checked = false;
    this.#history.input.checked = false;
  }

  /** Shows what the user can do now. */
  #update(): void {
    const isMissing = this.#profiles?.length === 0;
    const { input: bookmarks } = this.#bookmarks;
    const { input: history } = this.#history;
    const { input: passwords } = this.#passwords;
    this.#sourceField.hidden = isMissing;
    this.#nothingFound.hidden = !isMissing;
    for (const input of [bookmarks, history]) input.disabled = isMissing || this.#isRunning;
    passwords.disabled = this.#isRunning;
    this.#source.disabled = this.#isRunning;
    this.#choose.disabled = this.#isRunning;
    this.#fileBox.hidden = !passwords.checked;
    const wantsProfile = bookmarks.checked || history.checked;
    const isReady =
      (wantsProfile || passwords.checked) &&
      (!wantsProfile || this.#source.value !== '') &&
      (!passwords.checked || this.#file !== null);
    this.#accept.disabled = this.#isRunning || !isReady;
  }

  #showSteps(): void {
    const { exportSteps } = texts();
    const profile = this.#profiles?.find(({ id }) => String(id) === this.#source.value);
    let steps = exportSteps.unknown();
    if (profile) {
      const { steps: kind, address, name } = BROWSERS[profile.browser];
      steps = exportSteps[kind](address, name);
    }
    const items = steps.map((step) => {
      const item = document.createElement('li');
      item.textContent = step;
      return item;
    });
    this.#steps.replaceChildren(...items);
  }

  #start(): void {
    this.#isRunning = true;
    this.#send({
      type: 'import',
      command: {
        type: 'start',
        from: this.#source.value === '' ? null : Number(this.#source.value),
        bookmarks: this.#bookmarks.input.checked,
        history: this.#history.input.checked,
        passwords: this.#passwords.input.checked,
      },
    });
    this.translate();
  }

  #createSourceField(): HTMLElement {
    const label = document.createElement('label');
    label.htmlFor = 'import-source';
    label.dataset['text'] = 'importFrom';
    this.#source.id = label.htmlFor;
    this.#source.className = 's2g-select';
    return createBox('s2g-form-field', label, this.#source);
  }

  #createFileBox(): HTMLElement {
    this.#choose.dataset['text'] = 'chooseFile';
    this.#choose.setAttribute('aria-describedby', 'import-file');
    this.#fileName.id = 'import-file';
    this.#fileName.role = 'status';
    const file = createBox('meow-chosen-file', this.#choose, this.#fileName);
    return createBox('meow-password-file', this.#steps, file);
  }

  #createDialog(): void {
    const cancel = createButton('button');
    const kinds = [this.#bookmarks.element, this.#history.element, this.#passwords.element];
    this.#title.id = 'import-title';
    this.#title.className = 's2g-dialog-title';
    cancel.dataset['text'] = 'cancel';
    this.#accept.dataset['variant'] = 'primary';
    this.#form.className = 's2g-dialog-form';
    this.#form.append(
      createBox(
        's2g-dialog-body',
        this.#sourceField,
        this.#nothingFound,
        createBox('meow-choices', ...kinds, this.#fileBox),
      ),
      createBox('s2g-dialog-actions', cancel, this.#accept),
    );
    this.#dialog.className = 's2g-dialog meow-slim-scrollbar';
    this.#dialog.setAttribute('closedby', 'any');
    this.#dialog.setAttribute('aria-labelledby', this.#title.id);
    this.#dialog.append(this.#title, this.#form, this.#summary.element);
    document.body.append(this.#dialog);
    connectDialog(this.#dialog);
    cancel.addEventListener('click', () => {
      this.#dialog.requestClose();
    });
  }

  #listen(): void {
    this.#choose.addEventListener('click', () => {
      this.#send({ type: 'import', command: { type: 'choosePasswordFile' } });
    });
    this.#form.addEventListener('change', () => {
      this.translate();
    });
    this.#form.addEventListener('submit', (event) => {
      event.preventDefault();
      this.#start();
    });
  }
}
