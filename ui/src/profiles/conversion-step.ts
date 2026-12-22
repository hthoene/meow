import { byId, setText } from '../dom.ts';
import type { SendCommand } from '../host.ts';
import { texts } from '../language.ts';
import type { ProfileEntry, ProfileStep } from '../protocol.ts';
import { createMark, profileName } from './mark.ts';
import { createProblem } from './password-problem.ts';

type Running = Extract<ProfileStep, { type: 'convert' }>;
type Failed = Extract<ProfileStep, { type: 'failed' }>;

/** Shows how far a profile is encrypted or made readable, and why it was not. */
export class ConversionStep {
  readonly #running = byId('convert', HTMLElement);
  readonly #progress = byId('convert-progress', HTMLProgressElement);
  readonly #failed = byId('failed', HTMLElement);
  readonly #close = byId('failed-close', HTMLButtonElement);
  #shown: Running | Failed | null = null;

  constructor(send: SendCommand) {
    this.#close.addEventListener('click', () => {
      send({ type: 'closeWindow' });
    });
    document.addEventListener('keydown', (event) => {
      if (event.key === 'Escape' && this.#shown?.type === 'failed') send({ type: 'closeWindow' });
    });
  }

  /** Hides it without a step. The browser repeats the step with each progress. */
  show(step: Running | Failed | null, profiles: ProfileEntry[]): void {
    const isNew = this.#shown?.type !== step?.type;
    this.#shown = step;
    this.#running.hidden = step?.type !== 'convert';
    this.#failed.hidden = step?.type !== 'failed';
    const profile = profiles.find(({ id }) => id === step?.profile);
    if (!step || !profile) return;
    if (isNew) {
      byId(`${step.type}-mark`, HTMLElement).replaceChildren(createMark(profile));
    }
    if (step.type === 'convert') this.#showProgress(step, profileName(profile));
    else if (isNew) this.#showFailure(step);
  }

  #showProgress({ action, percent }: Running, name: string): void {
    const { title, step } = textsOf(action);
    setText(byId('convert-title', HTMLElement), title(name));
    // Before that, the browser waits until nothing uses the files any more.
    const hasBegun = percent > 0;
    setText(byId('convert-step', HTMLElement), hasBegun ? step : texts().conversionStarts);
    setText(byId('convert-percent', HTMLElement), hasBegun ? `${String(percent)} %` : '');
    if (hasBegun) this.#progress.value = percent;
    else this.#progress.removeAttribute('value');
  }

  #showFailure({ action, problem }: Failed): void {
    byId('failed-title', HTMLElement).textContent = textsOf(action).failure;
    byId('failed-problem', HTMLElement).replaceChildren(
      // The password was already checked, so it cannot be wrong here.
      createProblem(problem === 'wrong' ? 'failed' : problem),
    );
    this.#close.focus();
  }
}

/** Only protecting and unprotecting take time. */
function textsOf(action: Running['action']) {
  const { protect, unprotect } = texts().conversions;
  return action === 'unprotect' ? unprotect : protect;
}
