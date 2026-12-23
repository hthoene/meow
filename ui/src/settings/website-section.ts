import { byId, setText } from '../dom.ts';
import type { SendCommand } from '../host.ts';
import { setTextName, texts } from '../language.ts';
import type { DecidedWebsite, Decision } from '../protocol.ts';
import { createName, fullName } from '../question.ts';
import { createBox, createText } from './row.ts';

/** What the user decided for websites. Chromium keeps it, so the page asks for the list. */
export class WebsiteSection {
  readonly #send: SendCommand;
  readonly #section = byId('websites', HTMLElement);
  readonly #list = createBox('meow-rows');
  readonly #empty = createText('p', 'caption', '');
  readonly #hint = createText('p', 'caption', '');
  #websites: DecidedWebsite[] = [];

  constructor(send: SendCommand) {
    this.#send = send;
    const title = createText('h2', 'heading', '');
    title.id = 'websites-title';
    setTextName(title, 'websites');
    setTextName(this.#hint, 'websitesHint');
    setTextName(this.#empty, 'noWebsites');
    this.#list.id = 'website-list';
    this.#empty.hidden = true;
    this.#section.append(createBox('', title, this.#hint), this.#list, this.#empty);
    // Answers to questions of pages do not arrive here.
    addEventListener('focus', () => {
      this.#ask();
    });
    this.#ask();
  }

  show(websites: DecidedWebsite[]): void {
    this.#websites = websites;
    const focused = document.activeElement?.closest('.meow-website-row');
    const index = focused ? [...this.#list.children].indexOf(focused) : -1;
    this.#list.replaceChildren(...websites.map((website) => this.#createRow(website)));
    this.#list.hidden = websites.length === 0;
    this.#hint.hidden = websites.length === 0;
    this.#empty.hidden = websites.length > 0;
    if (index < 0) return;
    const next = this.#list.children[Math.min(index, websites.length - 1)];
    (next?.querySelector('button') ?? this.#section).focus();
  }

  /** Writes the texts again after the language changed. */
  translate(): void {
    this.show(this.#websites);
  }

  #ask(): void {
    this.#send({ type: 'website', command: { type: 'list' } });
  }

  #createRow({ website, permissions }: DecidedWebsite): HTMLElement {
    const all = texts();
    const name = createBox('meow-website-name');
    name.dir = 'ltr';
    name.append(...createName(website));
    const describe = (wanted: Decision, sentence: (names: string) => string): HTMLElement[] => {
      const names = permissions
        .filter(({ decision }) => decision === wanted)
        .map(({ permission }) => all.permissionNames[permission]);
      if (names.length === 0) return [];
      const hint = createBox('s2g-form-field-hint');
      setText(hint, sentence(names.join(', ')));
      return [hint];
    };
    const reset = document.createElement('button');
    reset.type = 'button';
    reset.className = 's2g-button';
    reset.textContent = all.resetWebsite;
    reset.setAttribute('aria-label', all.resetWebsiteLabel(fullName(website)));
    reset.addEventListener('click', () => {
      this.#send({ type: 'website', command: { type: 'reset', website } });
    });
    return createBox(
      's2g-setting-row meow-website-row',
      createBox(
        's2g-setting-row-text',
        name,
        ...describe('allowed', all.allowedList),
        ...describe('blocked', all.blockedList),
        ...describe('ask', all.askList),
      ),
      createBox('s2g-setting-row-control', reset),
    );
  }
}
