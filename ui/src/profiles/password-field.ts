import { setLabelName, setTextName, texts } from '../language.ts';
import type { Texts } from '../languages/en.ts';
import { createDrawing } from './mark.ts';
import { EYE, EYE_CROSSED } from './symbols.ts';

export interface PasswordFieldOptions {
  /** Unique in the page. */
  id: string;
  label: keyof Texts;
  autocomplete: 'current-password' | 'new-password';
}

/** The PasswordField of the theme with its label and what is wrong with it. */
export class PasswordField {
  readonly element = document.createElement('div');
  readonly #input = document.createElement('input');
  readonly #reveal = document.createElement('button');
  readonly #error = document.createElement('div');

  constructor({ id, label, autocomplete }: PasswordFieldOptions) {
    const title = document.createElement('label');
    title.htmlFor = id;
    setTextName(title, label);
    this.#input.id = id;
    this.#input.className = 's2g-text-field';
    this.#input.autocomplete = autocomplete;
    this.#input.autocapitalize = 'none';
    this.#input.spellcheck = false;
    this.#input.addEventListener('input', () => {
      this.showError('');
    });
    this.#reveal.type = 'button';
    this.#reveal.className = 's2g-button';
    this.#reveal.setAttribute('aria-controls', id);
    this.#reveal.addEventListener('click', () => {
      this.#show(this.#input.type === 'password');
      this.#input.focus();
    });
    this.#error.id = `${id}-error`;
    this.#error.className = 's2g-form-field-error';
    const control = document.createElement('div');
    control.className = 's2g-password-field';
    control.append(this.#input, this.#reveal);
    this.element.className = 's2g-form-field';
    this.element.append(title, control);
    this.#show(false);
  }

  get value(): string {
    return this.#input.value;
  }

  focus(): void {
    this.#input.focus();
  }

  /** Forgets the password. */
  clear(): void {
    this.#input.value = '';
    this.#show(false);
    this.showError('');
  }

  /** Returns whether something was entered, and asks for it otherwise. */
  check(): boolean {
    if (this.value !== '') return true;
    this.reject(texts().enterPassword);
    return false;
  }

  /** Says what is wrong and lets the user enter it again. */
  reject(error: string): void {
    this.showError(error);
    this.focus();
  }

  showError(error: string): void {
    this.#error.textContent = error;
    if (error === '') {
      this.#error.remove();
      this.#input.removeAttribute('aria-invalid');
      this.#input.removeAttribute('aria-describedby');
      return;
    }
    this.element.append(this.#error);
    this.#input.ariaInvalid = 'true';
    this.#input.setAttribute('aria-describedby', this.#error.id);
  }

  #show(isReadable: boolean): void {
    this.#input.type = isReadable ? 'text' : 'password';
    setLabelName(this.#reveal, isReadable ? 'hidePassword' : 'showPassword');
    this.#reveal.replaceChildren(createDrawing(isReadable ? EYE_CROSSED : EYE));
  }
}
