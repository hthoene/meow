import { byId, setText } from '../dom.ts';
import type { SendCommand } from '../host.ts';
import type { BrowserState, TabId, UiEvent, WebsiteName } from '../protocol.ts';
import { splitAddress } from './address.ts';
import { activeTab } from './state.ts';
import { WebsiteSign } from './website-sign.ts';

/** Shows the address of the active tab and keeps unfinished input for each tab. */
export class AddressBar {
  readonly #form = byId('address-form', HTMLFormElement);
  readonly #input = byId('address', HTMLInputElement);
  readonly #display = byId('address-display', HTMLElement);
  readonly #sign: WebsiteSign;
  readonly #drafts = new Map<TabId, string>();
  #tab: TabId | null = null;
  #url = '';
  #website: WebsiteName | null = null;
  #entered = false;

  constructor(send: SendCommand) {
    this.#sign = new WebsiteSign(send);
    this.#input.addEventListener('input', () => {
      if (this.#tab !== null) this.#drafts.set(this.#tab, this.#input.value);
      this.#showState();
    });
    this.#input.addEventListener('focus', () => {
      this.#entered = true;
      this.#input.select();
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
      this.#input.setSelectionRange(0, 0);
    });
    this.#input.addEventListener('keydown', (event) => {
      this.#entered = false;
      if (event.key === 'Escape' && !event.isComposing) this.#reset();
    });
    this.#form.addEventListener('submit', (event) => {
      event.preventDefault();
      const input = this.#input.value.trim();
      if (this.#tab === null || input === '') return;
      send({ type: 'navigate', id: this.#tab, input });
      this.#drafts.delete(this.#tab);
      this.#input.blur();
      this.#showState();
    });
  }

  render(state: BrowserState, event: UiEvent): void {
    const tab = activeTab(state);
    this.#sign.render(tab, event);
    const id = tab?.id ?? null;
    const url = tab?.url ?? '';
    for (const draft of this.#drafts.keys()) {
      if (!state.tabs.some((open) => open.id === draft)) this.#drafts.delete(draft);
    }
    if (id === this.#tab && url === this.#url) return;
    const switched = id !== this.#tab;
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
