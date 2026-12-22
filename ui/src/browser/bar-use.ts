import type { SendCommand } from '../host.ts';

/** The pointer often leaves the bar for a moment on its way to another tab. */
const REST = 2000;

/** Tells the browser while someone is about to use the tab bar, so that nothing moves there by itself. */
export class BarUse {
  readonly #send: SendCommand;
  readonly #uses = new Set<string>();
  #isBusy = false;
  #timer: ReturnType<typeof setTimeout> | undefined;

  constructor(row: HTMLElement, list: HTMLElement, send: SendCommand) {
    this.#send = send;
    row.addEventListener('pointerenter', () => {
      this.#change('pointer', true);
    });
    row.addEventListener('pointerleave', () => {
      this.#change('pointer', false);
    });
    list.addEventListener('focusin', () => {
      this.#change('focus', true);
    });
    list.addEventListener('focusout', () => {
      this.#change('focus', false);
    });
  }

  #change(use: string, starts: boolean): void {
    if (starts) this.#uses.add(use);
    else this.#uses.delete(use);
    clearTimeout(this.#timer);
    if (this.#uses.size > 0) {
      this.#report(true);
      return;
    }
    this.#timer = setTimeout(() => {
      this.#report(false);
    }, REST);
  }

  #report(busy: boolean): void {
    if (busy === this.#isBusy) return;
    this.#isBusy = busy;
    this.#send({ type: 'setTabBarBusy', busy });
  }
}
