import { byId } from '../dom.ts';
import type { SendCommand } from '../host.ts';
import { texts } from '../language.ts';
import type { ProfileEntry, ProfileStep } from '../protocol.ts';
import { createMark, profileName } from './mark.ts';
import { PasswordField } from './password-field.ts';
import { createRemainsNotice } from './notice.ts';
import { createProblem } from './password-problem.ts';

type Step = Extract<ProfileStep, { type: 'password' }>;

/** Asks for the password that opens a profile. */
export class PasswordStep {
  readonly #send: SendCommand;
  readonly #form = byId('ask', HTMLFormElement);
  readonly #mark = byId('ask-mark', HTMLElement);
  readonly #name = byId('ask-name', HTMLElement);
  readonly #problem = byId('ask-problem', HTMLElement);
  readonly #remains = byId('ask-remains', HTMLElement);
  readonly #open = byId('open', HTMLButtonElement);
  readonly #field = new PasswordField({
    id: 'password',
    label: 'password',
    autocomplete: 'current-password',
  });
  #step: Step | null = null;

  constructor(send: SendCommand) {
    this.#send = send;
    byId('ask-password', HTMLElement).append(this.#field.element);
    byId('leave', HTMLButtonElement).addEventListener('click', () => {
      this.#goBack();
    });
    this.#form.addEventListener('submit', (event) => {
      event.preventDefault();
      this.#submit();
    });
    document.addEventListener('keydown', (event) => {
      if (event.key === 'Escape' && this.#step) this.#goBack();
    });
  }

  /** Hides it without a step. The browser repeats a step, for example when a link waits as well. */
  show(step: Step | null, profiles: ProfileEntry[], isExposed: boolean): void {
    const known = this.#step;
    this.#step = step;
    this.#form.hidden = step === null;
    if (!step) {
      this.#field.clear();
      return;
    }
    if (known?.profile !== step.profile) {
      this.#field.clear();
      this.#field.focus();
      this.#remains.replaceChildren(...(isExposed ? [createRemainsNotice()] : []));
    }
    const profile = profiles.find(({ id }) => id === step.profile);
    if (profile) {
      this.#mark.replaceChildren(createMark(profile));
      this.#name.textContent = profileName(profile);
    }
    this.#open.ariaBusy = step.isChecking ? 'true' : null;
    this.#open.ariaDisabled = this.#open.ariaBusy;
    if (known?.isChecking !== step.isChecking || known.problem !== step.problem) {
      this.#showProblem(step);
    }
  }

  #showProblem({ problem }: Step): void {
    this.#problem.replaceChildren();
    this.#field.showError('');
    if (problem === 'wrong') this.#field.reject(texts().wrongPassword);
    else if (problem) this.#problem.append(createProblem(problem));
  }

  #submit(): void {
    if (!this.#step || this.#step.isChecking || !this.#field.check()) return;
    const password = this.#field.value;
    this.#field.clear();
    this.#send({ type: 'unlockProfile', id: this.#step.profile, password });
  }

  #goBack(): void {
    this.#send({ type: 'leaveQuestion' });
  }
}
