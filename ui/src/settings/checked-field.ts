import { createBox, createRow, type SettingName } from './row.ts';

interface CheckedFieldOptions {
  name: SettingName;
  control: HTMLInputElement | HTMLTextAreaElement;
  /** Uses what was entered and returns what is wrong with it, or an empty text. */
  onChange: (value: string) => string;
}

/** A text over the whole width of its row. What someone types stays, even if it is wrong. */
export class CheckedField {
  readonly element: HTMLElement;
  readonly #control: CheckedFieldOptions['control'];
  readonly #error = createBox('s2g-form-field-error');

  constructor({ name, control, onChange }: CheckedFieldOptions) {
    this.#control = control;
    this.element = createRow(name, control);
    this.element.classList.add('meow-wide-row');
    this.#error.id = `${name}-error`;
    this.#error.dataset['part'] = 'error';
    this.#error.ariaLive = 'polite';
    const field = createBox('s2g-form-field');
    control.replaceWith(field);
    field.append(control, this.#error);
    control.setAttribute('aria-errormessage', this.#error.id);
    control.spellcheck = false;
    control.addEventListener('change', () => {
      const entered = control.value;
      this.#showError('');
      const error = onChange(entered);
      if (error === '') return;
      control.value = entered;
      this.#showError(error);
    });
  }

  show(value: string): void {
    if (this.#error.textContent !== '' || document.activeElement === this.#control) return;
    this.#control.value = value;
  }

  #showError(error: string): void {
    this.#error.textContent = error;
    this.#control.ariaInvalid = String(error !== '');
  }
}
