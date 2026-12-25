import { byId, setText } from '../dom.ts';
import type { SendCommand } from '../host.ts';
import type { BrowserState, TabId, UiEvent, WebsiteName } from '../protocol.ts';
import { splitAddress } from './address.ts';
import { activeTab } from './state.ts';
import { Suggestions } from './suggestions.ts';
import { WebsiteSign } from './website-sign.ts';

/** Shows the address of the active tab and keeps unfinished input for each tab. */
export class AddressBar {
  readonly #form = byId('address-form', HTMLFormElement);
  readonly #input = byId('address', HTMLInputElement);
  readonly #display = byId('address-display', HTMLElement);
  readonly #sign: WebsiteSign;
  readonly #suggestions: Suggestions;
  readonly #drafts = new Map<TabId, string>();
  #tab: TabId | null = null;
  #url = '';
  #loading = false;
  #website: WebsiteName | null = null;
  #entered = false;

  constructor(send: SendCommand) {
    this.#sign = new WebsiteSign(send);
    this.#suggestions = new Suggestions(send);
    this.#input.addEventListener('input', (event) => {
      this.#showState();
      if (this.#tab === null) return;
      this.#suggestions.update(this.#tab, event);
      this.#drafts.set(this.#tab, this.#suggestions.typed);
    });
    document.addEventListener('selectionchange', () => {
      if (this.#tab === null || !this.#suggestions.accept()) return;
      this.#drafts.set(this.#tab, this.#suggestions.typed);
    });
    this.#input.addEventListener('focus', () => {
      this.#entered = true;
      this.#input.select();
      this.#suggestions.prepare(this.#unfinished());
    });
    // Returning from the page, `focus` comes before the press, and pressing on a selection drops it after
    // `click`. Without one, the press sets the caret and the click can select everything again.
    this.#input.addEventListener('mousedown', () => {
      if (this.#entered) this.#input.setSelectionRange(0, 0);
    });
    this.#input.addEventListener('click', () => {
      const { selectionStart, selectionEnd } = this.#input;
      if (this.#entered && selectionStart === selectionEnd) this.#input.select();
      this.#entered = false;
    });
    // Chromium keeps painting the selection when the focus moves to the page, over the resting address.
    this.#input.addEventListener('blur', () => {
      this.#suggestions.hide();
      this.#input.setSelectionRange(0, 0);
    });
    this.#input.addEventListener('keydown', (event) => {
      this.#entered = false;
      if (event.isComposing) return;
      if (event.key === 'Escape' && !this.#suggestions.hide()) this.#reset();
      // Without a selected suggestion, these keys cut text.
      if (event.key === 'Delete' && event.shiftKey && this.#suggestions.remove()) {
        event.preventDefault();
      }
      if (event.key !== 'ArrowDown' && event.key !== 'ArrowUp') return;
      // The caret would jump to one end of the text.
      event.preventDefault();
      this.#suggestions.move(event.key === 'ArrowDown' ? 1 : -1, this.#unfinished());
    });
    this.#form.addEventListener('submit', (event) => {
      event.preventDefault();
      if (this.#suggestions.choose()) return;
      const input = this.#input.value.trim();
      if (this.#tab === null || input === '') return;
      send({ type: 'navigate', id: this.#tab, input });
      this.#leave(this.#tab);
    });
  }

  render(state: BrowserState, event: UiEvent): void {
    this.#suggestions.receive(event);
    if (event.type === 'suggestionChosen' && this.#tab !== null) this.#leave(this.#tab);
    const tab = activeTab(state);
    this.#sign.render(tab, event);
    const id = tab?.id ?? null;
    const url = tab?.url ?? '';
    for (const draft of this.#drafts.keys()) {
      if (!state.tabs.some((open) => open.id === draft)) this.#drafts.delete(draft);
    }
    const switched = id !== this.#tab;
    // What the user entered did not replace the page, for example because they stay on it.
    const gaveUp = this.#loading && !tab?.loading;
    this.#loading = tab?.loading ?? false;
    if (!switched && url === this.#url && !gaveUp) return;
    if (switched) this.#suggestions.hide();
    this.#tab = id;
    this.#url = url;
    this.#website = tab?.website ?? null;
    this.#input.disabled = id === null;
    this.#showValue();
    if (switched && document.activeElement === this.#input) this.#input.select();
  }

  focus(): void {
    this.#input.focus();
    this.#input.select();
  }

  /** The tab, if the user has typed something for it that they have not opened. */
  #unfinished(): TabId | null {
    return this.#tab !== null && this.#drafts.has(this.#tab) ? this.#tab : null;
  }

  /** Something opens, so the page gets the keyboard. */
  #leave(tab: TabId): void {
    this.#drafts.delete(tab);
    this.#suggestions.keep();
    this.#input.blur();
    this.#showState();
  }

  /** Drops unfinished input and shows the address of the page again. */
  #reset(): void {
    if (this.#tab !== null) this.#drafts.delete(this.#tab);
    this.#showValue();
    this.#input.select();
  }

  #showValue(): void {
    const draft = this.#tab === null ? undefined : this.#drafts.get(this.#tab);
    const value = draft ?? this.#url;
    if (this.#input.value !== value) this.#input.value = value;
    this.#showState();
  }

  #showState(): void {
    const editing = this.#input.value !== this.#url;
    this.#form.toggleAttribute('data-editing', editing);
    this.#sign.showEditing(editing);
    const { before, host, after } = splitAddress(this.#url, this.#website);
    const [prefix, site, path] = this.#display.children;
    if (prefix) setText(prefix, before);
    if (site) setText(site, host);
    if (path) setText(path, after);
  }
}
