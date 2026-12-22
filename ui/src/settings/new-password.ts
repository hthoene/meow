import { texts } from '../language.ts';
import { createNotice } from '../profiles/notice.ts';
import { PasswordField } from '../profiles/password-field.ts';
import { createBox } from './row.ts';

/** Where the user sets a password: twice, and with the warning what forgetting it means. */
export class NewPassword {
  readonly element = createBox('meow-new-password');
  readonly #first: PasswordField;
  readonly #second: PasswordField;
  readonly #warning = document.createElement('div');

  /** `id` is unique in the page. */
  constructor(id: string) {
    const autocomplete = 'new-password';
    this.#first = new PasswordField({ id, label: 'newPassword', autocomplete });
    this.#second = new PasswordField({
      id: `${id}-again`,
      label: 'repeatPassword',
      autocomplete,
    });
    this.element.append(this.#first.element, this.#second.element, this.#warning);
  }

  /** Shows it empty and in the current language. */
  reset(): void {
    this.clear();
    const { passwordLoss, passwordLossHint } = texts();
    this.#warning.replaceChildren(createNotice('warning', passwordLoss, passwordLossHint));
  }

  focus(): void {
    this.#first.focus();
  }

  clear(): void {
    this.#first.clear();
    this.#second.clear();
  }

  /** Whether both are the same. If not, it says so. */
  check(): boolean {
    if (!this.#first.check()) return false;
    if (this.#second.value === this.#first.value) return true;
    this.#second.reject(texts().passwordsDiffer);
    return false;
  }

  /** Returns the password and forgets it. */
  take(): string {
    const password = this.#first.value;
    this.clear();
    return password;
  }
}
