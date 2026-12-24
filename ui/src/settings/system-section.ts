import { byId, setText } from '../dom.ts';
import type { SendCommand } from '../host.ts';
import { texts } from '../language.ts';
import type { DefaultBrowser, Platform } from '../protocol.ts';
import { createBox, createTitle } from './row.ts';

/** How often Meow looks whether the user has confirmed their choice in another window. */
const CHECK_MILLISECONDS = 2000;

/** Whether links from other programs open in Meow. */
export class SystemSection {
  readonly #send: SendCommand;
  readonly #section = byId('system', HTMLElement);
  readonly #status = createBox('s2g-form-field-hint');
  readonly #choose = document.createElement('button');
  readonly #row = this.#createRow();
  #platform: Platform | null = null;
  #browser: DefaultBrowser | null = null;
  #timer: ReturnType<typeof setInterval> | undefined;

  constructor(send: SendCommand) {
    this.#send = send;
    // It is not known yet what to say.
    this.#row.hidden = true;
    const options = createBox('meow-rows', this.#row);
    options.id = 'system-options';
    this.#section.append(createTitle('system'), options);
    this.#choose.addEventListener('click', () => {
      // The answer replaces the last failure, even if it is the same again.
      this.#browser = null;
      send({ type: 'becomeDefaultBrowser' });
      this.#watch();
    });
  }

  /** Asks the system from now on, whenever the user looks at this. Private windows never do. */
  start(platform: Platform): void {
    if (this.#platform !== null) return;
    this.#platform = platform;
    new IntersectionObserver(() => {
      this.#check();
    }).observe(this.#section);
    addEventListener('focus', () => {
      this.#check();
    });
  }

  show(browser: DefaultBrowser): void {
    // The user needs to know about a failure until something else is true.
    if (this.#browser === 'failed' && browser === 'another') return;
    this.#browser = browser;
    if (browser !== 'another') clearInterval(this.#timer);
    this.translate();
  }

  /** Writes the texts again after the language changed. */
  translate(): void {
    const browser = this.#browser;
    if (browser === null || this.#platform === null) return;
    const { confirmDefault, linksOpenIn } = texts();
    const sentences = [linksOpenIn[browser]];
    if (browser === 'another') sentences.push(confirmDefault[this.#platform]);
    setText(this.#status, sentences.join(' ').trim());
    this.#choose.hidden = browser === 'meow' || browser === 'notInstalled';
    this.#row.hidden = false;
  }

  #createRow(): HTMLElement {
    const title = createBox('meow-row-label');
    title.id = 'default-browser-title';
    title.dataset['text'] = 'defaultBrowser';
    this.#status.id = 'default-browser-status';
    this.#status.role = 'status';
    this.#choose.id = 'make-default';
    this.#choose.type = 'button';
    this.#choose.className = 's2g-button';
    this.#choose.dataset['text'] = 'makeDefault';
    this.#choose.setAttribute('aria-describedby', `${title.id} ${this.#status.id}`);
    return createBox(
      's2g-setting-row',
      createBox('s2g-setting-row-text', title, this.#status),
      createBox('s2g-setting-row-control', this.#choose),
    );
  }

  #watch(): void {
    clearInterval(this.#timer);
    this.#timer = setInterval(() => {
      if (this.#section.hidden) clearInterval(this.#timer);
      else this.#check();
    }, CHECK_MILLISECONDS);
  }

  #check(): void {
    if (!this.#section.hidden) this.#send({ type: 'checkDefaultBrowser' });
  }
}
