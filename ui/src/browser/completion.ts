import { continued } from './continued.ts';

/** The rest of an address behind what the user types. It is selected, so the next letter replaces it. */
export class Completion {
  readonly #input: HTMLInputElement;
  /** What the user typed themselves. */
  #typed = '';
  /** The whole text, or null if nothing is completed. */
  #text: string | null = null;
  #isComposing = false;

  constructor(input: HTMLInputElement) {
    this.#input = input;
    input.addEventListener('compositionstart', () => {
      this.#isComposing = true;
    });
    input.addEventListener('compositionend', () => {
      this.#isComposing = false;
    });
  }

  /** What the user typed, without the rest. */
  get typed(): string {
    return this.#text === null ? this.#input.value : this.#typed;
  }

  get isShown(): boolean {
    return this.#text !== null;
  }

  /** The user changed the text. Returns whether something can be added to it. */
  read(event: Event): boolean {
    const before = this.#text;
    this.#text = null;
    this.#typed = this.#input.value;
    // Whoever deletes, pastes or composes something wants to see exactly that.
    const isLetter = event instanceof InputEvent && event.inputType === 'insertText';
    if (!isLetter || !this.#hasRoom() || /\s/.test(this.#typed)) return false;
    // The answer to this letter is still on its way, and the rest would disappear until then.
    const text = continued(before, this.#typed);
    if (text !== null) this.show(text);
    return true;
  }

  /** Shows the text, or only what the user typed. An answer to an older text has to be sorted out before. */
  show(text: string | null): void {
    if (text === this.#text) return;
    if (text === null) {
      this.#text = null;
      this.#input.value = this.#typed;
      return;
    }
    if (this.#text === null && !this.#hasRoom()) return;
    this.#text = text;
    this.#input.value = text;
    // The caret stays behind the last letter, so a long address does not scroll.
    this.#input.setSelectionRange(this.#typed.length, text.length, 'backward');
  }

  /** The rest now belongs to what the user typed. */
  keep(): void {
    this.#text = null;
    this.#typed = this.#input.value;
  }

  /** Whether the user has moved the caret, which accepts the rest. */
  isAccepted(): boolean {
    if (this.#text === null) return false;
    const { selectionStart, selectionEnd } = this.#input;
    return selectionStart !== this.#typed.length || selectionEnd !== this.#text.length;
  }

  #hasRoom(): boolean {
    const { value, selectionStart, selectionEnd } = this.#input;
    return !this.#isComposing && selectionStart === value.length && selectionEnd === value.length;
  }
}
