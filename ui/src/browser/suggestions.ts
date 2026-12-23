import { byId, setText } from '../dom.ts';
import type { SendCommand } from '../host.ts';
import { texts } from '../language.ts';
import type { SuggestionCommand, SuggestionList, TabId, UiEvent } from '../protocol.ts';

const MIN_CHARACTERS = 2;

/** The list below the address bar. A window of its own shows it, and the keyboard stays here. */
export class Suggestions {
  readonly #send: SendCommand;
  readonly #form = byId('address-form', HTMLFormElement);
  readonly #input = byId('address', HTMLInputElement);
  readonly #status = byId('address-status', HTMLElement);
  /** Counts the questions, because an answer may come after the next letter. */
  #number = 0;
  #isAsked = false;
  #list: SuggestionList | null = null;
  #selected: number | null = null;

  constructor(send: SendCommand) {
    this.#send = send;
    // The list would stay at the old place.
    window.addEventListener('resize', () => {
      this.hide();
    });
  }

  /** Suggests something for what the user has typed. */
  update(tab: TabId): void {
    const text = this.#input.value;
    const { length } = text.trim();
    if (length < MIN_CHARACTERS) {
      this.hide();
      if (length > 0) this.#command({ type: 'prepare' });
      return;
    }
    this.#number += 1;
    this.#isAsked = true;
    this.#selected = null;
    const { x, y, width, height } = this.#form.getBoundingClientRect();
    const place = { x, y, width, height };
    this.#command({ type: 'find', tab, number: this.#number, text, place });
  }

  receive(event: UiEvent): void {
    if (event.type !== 'suggestions' || !this.#isAsked) return;
    if (event.list.number !== this.#number) return;
    this.#list = event.list;
    this.#input.ariaExpanded = 'true';
    if (this.#selected === null) {
      setText(this.#status, texts().suggestionCount(event.list.entries.length));
    }
  }

  /** Returns whether there was a list. */
  hide(): boolean {
    if (!this.#isAsked) return false;
    this.#isAsked = false;
    this.#list = null;
    this.#selected = null;
    this.#input.ariaExpanded = 'false';
    setText(this.#status, '');
    this.#command({ type: 'hide' });
    return true;
  }

  /** Moves the selection over all entries and what the user has typed. */
  move(step: 1 | -1): void {
    if (!this.#list) return;
    const { entries } = this.#list;
    const count = entries.length + 1;
    const position = this.#selected === null ? 0 : this.#selected + 1;
    const next = (position + step + count) % count;
    this.#selected = next === 0 ? null : next - 1;
    this.#command({ type: 'select', index: this.#selected });
    const entry = this.#selected === null ? undefined : entries[this.#selected];
    const ending = entry?.kind === 'tab' ? texts().switchToTab : '';
    const parts = entry ? [entry.title, entry.url, ending] : [this.#input.value];
    setText(this.#status, parts.filter((part) => part !== '').join(', '));
  }

  /** Opens the selected entry. Returns false if the user has not chosen any. */
  choose(): boolean {
    if (this.#selected === null) return false;
    this.#command({ type: 'choose', number: this.#number, index: this.#selected });
    return true;
  }

  #command(command: SuggestionCommand): void {
    this.#send({ type: 'suggestions', command });
  }
}
