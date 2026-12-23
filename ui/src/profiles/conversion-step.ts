import { byId, setText } from '../dom.ts';
import type { SendCommand } from '../host.ts';
import { texts } from '../language.ts';
import type { ProfileEntry, ProfileStep } from '../protocol.ts';
import { createMark, profileName } from './mark.ts';
import { createRemainsNotice } from './notice.ts';
import { createProblem } from './password-problem.ts';

type Running = Extract<ProfileStep, { type: 'convert' }>;
type Failed = Extract<ProfileStep, { type: 'failed' }>;
type Exposed = Extract<ProfileStep, { type: 'exposed' }>;
type Step = Running | Failed | Exposed;

/** Shows how far a profile is encrypted or made readable, and what the user has to know about its end. */
export class ConversionStep {
  readonly #running = byId('convert', HTMLElement);
  readonly #progress = byId('convert-progress', HTMLProgressElement);
  readonly #end = byId('end', HTMLElement);
  readonly #close = byId('end-close', HTMLButtonElement);
  #shown: Step | null = null;

  constructor(send: SendCommand) {
    this.#close.addEventListener('click', () => {
      send({ type: 'closeWindow' });
    });
    document.addEventListener('keydown', (event) => {
      const hasEnded = this.#shown !== null && this.#shown.type !== 'convert';
      if (event.key === 'Escape' && hasEnded) send({ type: 'closeWindow' });
    });
  }

  /** Hides it without a step. The browser repeats the step with each progress. */
  show(step: Step | null, profiles: ProfileEntry[], isExposed: boolean): void {
    const isNew = this.#shown?.type !== step?.type;
    this.#shown = step;
    this.#running.hidden = step?.type !== 'convert';
    this.#end.hidden = step === null || step.type === 'convert';
    const profile = profiles.find(({ id }) => id === step?.profile);
    if (!step || !profile) return;
    if (isNew) {
      const mark = step.type === 'convert' ? 'convert-mark' : 'end-mark';
      byId(mark, HTMLElement).replaceChildren(createMark(profile));
    }
    if (step.type === 'convert') this.#showProgress(step, profileName(profile));
    else if (isNew) this.#showEnd(step, profileName(profile), isExposed);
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

  #showEnd(step: Failed | Exposed, name: string, isExposed: boolean): void {
    const hasFailed = step.type === 'failed';
    const title = hasFailed ? textsOf(step.action).failure : texts().hasPasswordNow(name);
    const notices = [];
    if (hasFailed) {
      // The password was already checked, so it cannot be wrong here.
      notices.push(createProblem(step.problem === 'wrong' ? 'failed' : step.problem));
    }
    if (isExposed) notices.push(createRemainsNotice());
    byId('end-title', HTMLElement).textContent = title;
    byId('end-notices', HTMLElement).replaceChildren(...notices);
    byId('end-undone', HTMLElement).hidden = !hasFailed || isExposed;
    this.#close.focus();
  }
}

/** Only protecting and unprotecting take time. */
function textsOf(action: Running['action']) {
  const { protect, unprotect } = texts().conversions;
  return action === 'unprotect' ? unprotect : protect;
}
