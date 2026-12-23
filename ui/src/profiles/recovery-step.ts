import { byId, setText } from '../dom.ts';
import type { SendCommand } from '../host.ts';
import { texts } from '../language.ts';
import type { ProfileEntry, ProfileStep } from '../protocol.ts';
import { createMark, profileName } from './mark.ts';
import { createNotice } from './notice.ts';

type Step = Extract<ProfileStep, { type: 'displaced' }>;

/** Says that a profile cannot open yet, and lets the user try again or choose another one. */
export class RecoveryStep {
  readonly #send: SendCommand;
  readonly #section = byId('displaced', HTMLElement);
  readonly #problem = byId('displaced-problem', HTMLElement);
  readonly #leave = byId('displaced-leave', HTMLButtonElement);
  readonly #retry = byId('displaced-retry', HTMLButtonElement);
  #step: Step | null = null;
  #hasOthers = false;

  constructor(send: SendCommand) {
    this.#send = send;
    this.#leave.addEventListener('click', () => {
      this.#goBack();
    });
    this.#retry.addEventListener('click', () => {
      if (this.#step && !this.#step.isChecking) {
        send({ type: 'recoverProfile', id: this.#step.profile });
      }
    });
    document.addEventListener('keydown', (event) => {
      if (event.key === 'Escape' && this.#step) this.#goBack();
    });
  }

  /** Hides it without a step. The browser repeats a step, for example when a link waits as well. */
  show(step: Step | null, profiles: ProfileEntry[]): void {
    const known = this.#step;
    this.#step = step;
    this.#section.hidden = step === null;
    const profile = profiles.find(({ id }) => id === step?.profile);
    if (!step || !profile) return;
    this.#hasOthers = profiles.length > 1;
    setText(this.#leave, this.#hasOthers ? texts().allProfiles : texts().close);
    this.#retry.ariaBusy = step.isChecking ? 'true' : null;
    this.#retry.ariaDisabled = this.#retry.ariaBusy;
    const isNew = known?.profile !== step.profile;
    if (isNew) {
      byId('displaced-mark', HTMLElement).replaceChildren(createMark(profile));
      setText(byId('displaced-title', HTMLElement), texts().displaced.title(profileName(profile)));
      this.#retry.focus();
    }
    // Built anew after each try, so that screen readers tell about it.
    if (isNew || (known.isChecking && !step.isChecking)) this.#showProblem(step);
  }

  #showProblem({ hasTried }: Step): void {
    const { problem, stillProblem, advice } = texts().displaced;
    const notice = createNotice('warning', hasTried ? stillProblem : problem, advice);
    if (hasTried) notice.role = 'alert';
    this.#problem.replaceChildren(notice);
  }

  /** The list is pointless with a single profile. */
  #goBack(): void {
    this.#send({ type: this.#hasOthers ? 'leaveQuestion' : 'closeWindow' });
  }
}
