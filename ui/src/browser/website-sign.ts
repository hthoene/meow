import { byId, setIcon, setLabel, setText } from '../dom.ts';
import type { SendCommand } from '../host.ts';
import { texts } from '../language.ts';
import type { Tab, UiEvent } from '../protocol.ts';
import { isWebsite } from './address.ts';
import { anchorOf, onMenuClick } from './anchor.ts';

/**
 * Tells in front of the address whether the connection is secure, and opens a card about the website. A
 * question of the page takes its place, but never the one of the warning.
 */
export class WebsiteSign {
  readonly #button = byId('website', HTMLButtonElement);
  readonly #icon = byId('website-icon', SVGSVGElement);
  readonly #warning = byId('website-warning', HTMLElement);
  #tab: Tab | undefined;
  #isEditing = false;

  constructor(send: SendCommand) {
    const form = byId('address-form', HTMLFormElement);
    onMenuClick(this.#button, ({ pressedAt }) => {
      send({ type: 'openMenu', menu: 'website', anchor: anchorOf(form, pressedAt) });
    });
  }

  render(tab: Tab | undefined, event: UiEvent): void {
    if (event.type === 'menuShown')
      this.#button.toggleAttribute('data-open', event.menu?.type === 'website');
    this.#tab = tab;
    this.#show();
  }

  /** What someone types belongs to no website yet. */
  showEditing(isEditing: boolean): void {
    this.#isEditing = isEditing;
    this.#show();
  }

  #show(): void {
    const { url = '', connection = null, question = null } = this.#tab ?? {};
    const shown = this.#isEditing ? null : connection;
    const isInsecure = shown === 'insecure';
    this.#button.hidden = !isWebsite(url) || (question !== null && !isInsecure);
    this.#button.disabled = this.#isEditing;
    this.#button.toggleAttribute('data-insecure', isInsecure);
    this.#warning.hidden = !isInsecure;
    const { secureConnection, noConnection, notSecure, aboutWebsite } = texts();
    setIcon(this.#icon, isInsecure ? 'warning' : shown === 'secure' ? 'lock' : 'globe');
    setText(this.#warning, notSecure);
    const text = isInsecure ? notSecure : shown === 'secure' ? secureConnection : noConnection;
    setLabel(this.#button, aboutWebsite(text));
  }
}
