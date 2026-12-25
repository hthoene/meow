import { byId, setText } from '../dom.ts';
import type { SendCommand } from '../host.ts';
import { texts } from '../language.ts';
import type { Suggestion, SuggestionCommand, SuggestionList, TabId, UiEvent } from '../protocol.ts';
import { isRemovable } from '../suggestions/words.ts';
import { Completion } from './completion.ts';

/** Someone who only passes by, for example with a new tab, needs no list. */
const PREPARE_DELAY_MS = 200;

/** The list below the address bar. A window of its own shows it, and the keyboard stays here. */
export class Suggestions {
  readonly #send: SendCommand;
  readonly #form = byId('address-form', HTMLFormElement);
  readonly #input = byId('address', HTMLInputElement);
  readonly #status = byId('address-status', HTMLElement);
  readonly #completion = new Completion(this.#input);
  /** Counts the questions, because an answer may come after the next letter. */
  #number = 0;
  #isAsked = false;
  #tab: TabId | null = null;
  /** What the address bar has completed, and the page that it opens. */
  #completed: { text: string; url: string } | null = null;
  #list: SuggestionList | null = null;
  #selected: number | null = null;

  constructor(send: SendCommand) {
    this.#send = send;
    // The list would stay at the old place.
    window.addEventListener('resize', () => {
      this.hide();
    });
  }

  /** What the user has typed, without what is completed. */
  get typed(): string {
    return this.#completion.typed;
  }

  /** The user may type soon, and the first list shall appear as fast as the others. An unfinished text gets its
      list back, which went when the address bar lost the focus. */
  prepare(unfinished: TabId | null): void {
    setTimeout(() => {
      if (document.activeElement !== this.#input) return;
      if (unfinished === null) this.#command({ type: 'prepare' });
      else if (!this.#isAsked) this.#find(unfinished, false);
    }, PREPARE_DELAY_MS);
  }

  /** Suggests something for what the user has typed. */
  update(tab: TabId, event: Event): void {
    const completes = this.#completion.read(event);
    this.#find(tab, completes);
  }

  /** Returns whether the user has just made the completed address their own text. */
  accept(): boolean {
    if (!this.#completion.isAccepted() || this.#tab === null) return false;
    this.#completion.keep();
    this.#find(this.#tab, false);
    return true;
  }

  /** Something opens, so the text stays until the page is there. */
  keep(): void {
    this.#completion.keep();
  }

  #find(tab: TabId, completes: boolean): void {
    const text = this.typed;
    if (text.trim() === '') {
      this.hide();
      return;
    }
    this.#number += 1;
    this.#isAsked = true;
    this.#tab = tab;
    // As long as the rest still fits, the Enter key opens what it says, even before the answer.
    const isCompleted = this.#input.value !== text;
    if (!isCompleted) this.#completed = null;
    this.#selected = isCompleted ? 0 : null;
    const { x, y, width, height } = this.#form.getBoundingClientRect();
    const place = { x, y, width, height };
    this.#command({ type: 'find', tab, number: this.#number, text, completes, place });
  }

  receive(event: UiEvent): void {
    if (event.type === 'suggestionSelected') this.#select(event.index);
    if (event.type !== 'suggestions' || !this.#isAsked) return;
    if (event.list.number !== this.#number) return;
    // Whatever the user has selected in this list by now stays selected.
    const isNew = this.#list?.number !== event.list.number;
    const { completed, entries } = event.list;
    this.#list = event.list;
    this.#input.ariaExpanded = 'true';
    const [first] = entries;
    if (completed !== null && first) this.#completed = { text: completed, url: first.url };
    else this.#completed = null;
    if (isNew || this.#selected === null) this.#select(event.list.selected);
    // The user has moved the caret in the meantime, so the Enter key belongs to what is there.
    if (isNew && this.#completed && !this.#completion.isShown) {
      this.#select(null);
      this.#command({ type: 'select', index: null });
    }
    if (this.#selected === null) setText(this.#status, texts().suggestionCount(entries.length));
    else this.#describeSelected();
  }

  /** Returns whether there was a list. */
  hide(): boolean {
    if (!this.#isAsked) return false;
    this.#isAsked = false;
    this.#list = null;
    this.#select(null);
    this.#completed = null;
    this.#input.ariaExpanded = 'false';
    setText(this.#status, '');
    this.#command({ type: 'hide' });
    return true;
  }

  /** Moves the selection over all entries and what the user has typed. Without a list, an unfinished text gets
      it back. */
  move(step: 1 | -1, unfinished: TabId | null): void {
    if (!this.#isAsked && unfinished !== null) this.#find(unfinished, false);
    if (!this.#list) return;
    const { entries } = this.#list;
    const count = entries.length + 1;
    const position = this.#selected === null ? 0 : this.#selected + 1;
    const next = (position + step + count) % count;
    this.#select(next === 0 ? null : next - 1);
    this.#command({ type: 'select', index: this.#selected });
    this.#describeSelected();
  }

  /** Opens the selected entry. Returns false if the user has not chosen any. */
  choose(): boolean {
    if (this.#selected === null) return false;
    if (this.#selected === 0 && this.#completed && this.#tab !== null) {
      this.#command({ type: 'openCompleted', tab: this.#tab, url: this.#completed.url });
      return true;
    }
    this.#command({ type: 'choose', number: this.#number, index: this.#selected });
    return true;
  }

  /** Forgets the selected entry. Returns false if that is not possible. */
  remove(): boolean {
    if (this.#selected === null) return false;
    const entry = this.#list?.entries[this.#selected];
    if (!entry || !isRemovable(entry)) return false;
    this.#command({ type: 'remove', number: this.#number, index: this.#selected });
    return true;
  }

  /** The completed address is there as long as its entry is selected. */
  #select(index: number | null): void {
    this.#selected = index;
    this.#completion.show(index === 0 ? (this.#completed?.text ?? null) : null);
  }

  #describeSelected(): void {
    const entry = this.#selected === null ? undefined : this.#list?.entries[this.#selected];
    const parts = entry ? [entry.title, entry.url, meaningOf(entry)] : [this.#input.value];
    setText(this.#status, parts.filter((part) => part !== '').join(', '));
  }

  #command(command: SuggestionCommand): void {
    this.#send({ type: 'suggestions', command });
  }
}

/** What only the icon of an entry says to those who see it. */
function meaningOf({ kind }: Suggestion): string {
  if (kind === 'tab') return texts().switchToTab;
  return kind === 'earlierSearch' ? texts().earlierSearch : '';
}
