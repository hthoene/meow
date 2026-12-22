import { byId, setText } from '../dom.ts';
import { describeAccess } from '../extension-access.ts';
import type { SendCommand } from '../host.ts';
import { texts } from '../language.ts';
import type { ExtensionSettings, ExternalExtension } from '../protocol.ts';
import { createBox, createRow, createSwitch } from './row.ts';

interface Row {
  element: HTMLElement;
  input: HTMLInputElement;
  hint: HTMLElement;
  error: HTMLElement;
}

/** Whether Meow asks about extensions of other programs, and a list to change each decision. */
export class ExtensionSection {
  readonly #send: SendCommand;
  readonly #ask = createSwitch();
  readonly #list = byId('external-extensions', HTMLElement);
  readonly #hint = byId('external-extensions-hint', HTMLElement);
  readonly #empty = byId('no-external-extensions', HTMLElement);
  readonly #rows = new Map<string, Row>();
  #extensions: ExternalExtension[] = [];

  constructor(send: SendCommand) {
    this.#send = send;
    byId('extension-questions', HTMLElement).append(createRow('askExternal', this.#ask));
    this.#ask.addEventListener('change', () => {
      send({ type: 'setExtensionSettings', settings: { askAboutExternal: this.#ask.checked } });
    });
  }

  showSettings(settings: ExtensionSettings): void {
    this.#ask.checked = settings.askAboutExternal;
  }

  show(extensions: ExternalExtension[]): void {
    this.#extensions = extensions;
    this.#list.hidden = extensions.length === 0;
    this.#hint.hidden = extensions.length === 0;
    this.#empty.hidden = extensions.length > 0;
    for (const [id, row] of this.#rows) {
      if (extensions.some((extension) => extension.id === id)) continue;
      row.element.remove();
      this.#rows.delete(id);
    }
    for (const extension of extensions) this.#showRow(extension);
  }

  /** Writes the texts again after the language changed. */
  translate(): void {
    for (const row of this.#rows.values()) row.element.remove();
    this.#rows.clear();
    this.show(this.#extensions);
  }

  #showRow(extension: ExternalExtension): void {
    let row = this.#rows.get(extension.id);
    if (!row) {
      row = this.#createRow(extension);
      this.#rows.set(extension.id, row);
      this.#list.append(row.element);
    }
    row.input.checked = extension.enabled;
    setText(row.hint, describeAccess(extension.access));
    setText(row.error, extension.hasFailed ? texts().extensionFailed : '');
  }

  #createRow({ id, name, icon }: ExternalExtension): Row {
    const title = document.createElement('label');
    title.className = 'meow-row-label';
    title.htmlFor = `extension-${id}`;
    if (icon !== null) {
      const image = new Image();
      image.alt = '';
      image.src = icon;
      image.className = 'meow-row-icon';
      title.append(image);
    }
    title.append(name);
    const hint = createBox('s2g-form-field-hint');
    hint.id = `extension-${id}-hint`;
    const error = createBox('s2g-form-field-error');
    error.dataset['part'] = 'error';
    error.setAttribute('aria-live', 'polite');

    const input = createSwitch();
    input.id = title.htmlFor;
    input.setAttribute('aria-describedby', hint.id);
    input.addEventListener('change', () => {
      this.#send({ type: 'setExtensionEnabled', id, enabled: input.checked });
    });
    const remove = document.createElement('button');
    remove.type = 'button';
    remove.className = 's2g-button';
    remove.textContent = texts().remove;
    remove.setAttribute('aria-label', texts().removeExtension(name));
    remove.addEventListener('click', () => {
      this.#send({ type: 'removeExtension', id });
    });
    const element = createBox(
      's2g-setting-row',
      createBox('s2g-setting-row-text', title, hint, error),
      createBox('s2g-setting-row-control meow-row-actions', remove, input),
    );
    return { element, input, hint, error };
  }
}
