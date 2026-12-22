import { createProblem } from '../profiles/password-problem.ts';
import type { PasswordProblem } from '../protocol.ts';

/** Shows on a button that the browser works on a password, and afterwards what went wrong. */
export class PendingAnswer {
  readonly #button: HTMLButtonElement;
  readonly #place: HTMLElement;

  constructor(button: HTMLButtonElement, place: HTMLElement) {
    this.#button = button;
    this.#place = place;
  }

  get isPending(): boolean {
    return this.#button.ariaBusy === 'true';
  }

  /** The button stays enabled for the browser, so that it keeps the focus. */
  begin(): void {
    this.reset();
    this.#button.ariaBusy = 'true';
    this.#button.ariaDisabled = 'true';
  }

  reset(): void {
    this.#button.ariaBusy = null;
    this.#button.ariaDisabled = null;
    this.#place.replaceChildren();
  }

  end(problem: PasswordProblem | null): void {
    this.reset();
    if (problem !== null && problem !== 'wrong') this.#place.append(createProblem(problem));
  }
}
