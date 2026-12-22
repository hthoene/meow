import type { SendCommand } from './host.ts';
import { texts } from './language.ts';
import type { UiCommand, UpdateStatus } from './protocol.ts';

/** What the user can do next, as the command for it. */
const NEXT_STEPS = {
  unknown: 'checkForUpdate',
  impossible: null,
  checking: 'checkForUpdate',
  upToDate: 'checkForUpdate',
  available: 'installUpdate',
  downloading: 'installUpdate',
  ready: 'restartToUpdate',
  failed: 'checkForUpdate',
} as const satisfies Record<UpdateStatus['type'], UiCommand['type'] | null>;

type NextStep = Exclude<(typeof NEXT_STEPS)[UpdateStatus['type']], null>;

/** Describes a status in a sentence, or not at all if there is nothing to tell. */
export function describeUpdate(status: UpdateStatus): string {
  const all = texts();
  switch (status.type) {
    case 'unknown':
      return '';
    case 'impossible':
      return all.updateObstacles[status.obstacle];
    case 'checking':
      return all.checkingForUpdate;
    case 'upToDate':
      return all.noUpdate;
    case 'available':
      return all.updateAvailable(status.version);
    case 'downloading':
      return all.updateDownloading(status.version);
    case 'ready':
      return all.updateReady(status.version);
    case 'failed':
      return status.version === null ? all.checkFailed : all.updateFailed(status.version);
  }
}

/** The button that continues an update. */
export class UpdateAction {
  readonly #button: HTMLButtonElement;
  #next: NextStep | null = null;
  #isBusy = false;

  constructor(button: HTMLButtonElement, send: SendCommand) {
    this.#button = button;
    button.addEventListener('click', () => {
      if (this.#next && !this.#isBusy) send({ type: this.#next });
    });
  }

  show(status: UpdateStatus): void {
    const isFailedDownload = status.type === 'failed' && status.version !== null;
    this.#next = isFailedDownload ? 'installUpdate' : NEXT_STEPS[status.type];
    this.#isBusy = status.type === 'checking' || status.type === 'downloading';
    this.#button.hidden = this.#next === null;
    // Unlike a disabled button, it keeps the keyboard focus.
    this.#button.ariaDisabled = String(this.#isBusy);
    const isOffer = this.#next !== 'checkForUpdate' && !this.#isBusy;
    this.#button.dataset['variant'] = isOffer ? 'primary' : 'secondary';
    if (this.#next) this.#button.textContent = texts().updateSteps[this.#next];
  }
}
