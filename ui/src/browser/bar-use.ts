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
    for (const type of ['pointerenter', 'pointermove']) {
      row.addEventListener(type, () => {
        if (!this.#uses.has('pointer')) this.#change('pointer', true);
      });
    }
    row.addEventListener('pointerleave', () => {
      this.#change('pointer', false);
    });
    // Someone who types an address left the pointer where it was.
    document.addEventListener('keydown', ({ target }) => {
      const isInList = target instanceof Node && list.contains(target);
      if (!isInList && this.#uses.has('pointer')) this.#change('pointer', false);
    });
    // A clicked tab keeps the focus, and gets it back for a moment whenever a page closes.
    list.addEventListener('focusin', ({ target }) => {
      if (target instanceof Element && target.matches(':focus-visible'))
        this.#change('focus', true);
    });
    list.addEventListener('focusout', () => {
      if (this.#uses.has('focus')) this.#change('focus', false);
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
