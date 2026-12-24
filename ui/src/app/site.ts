import { anchorOf, onMenuClick } from '../browser/anchor.ts';
import { activeTab } from '../browser/state.ts';
import { byId, setLabel, setText } from '../dom.ts';
import type { SendCommand } from '../host.ts';
import { texts } from '../language.ts';
import type { BrowserState, UiEvent } from '../protocol.ts';
import { fullName } from '../question.ts';
import { SiteIcon } from '../site-icon.ts';

/** Shows which app the window belongs to and whose page is visible, and opens a card about that website. */
export class AppSite {
  readonly #button = byId('website', HTMLButtonElement);
  readonly #icon = new SiteIcon();
  readonly #name = byId('app-name', HTMLElement);
  readonly #warning = byId('app-warning', HTMLElement);
  readonly #address = byId('app-address', HTMLElement);

  constructor(send: SendCommand) {
    byId('app-icon', HTMLElement).replaceWith(this.#icon.element);
    onMenuClick(this.#button, ({ pressedAt }) => {
      const anchor = anchorOf(this.#button, pressedAt);
      send({ type: 'openMenu', menu: 'website', anchor });
    });
  }

  render(state: BrowserState, event: UiEvent): void {
    if (event.type === 'menuShown')
      this.#button.toggleAttribute('data-open', event.menu?.type === 'website');
    const { app } = state;
    if (!app) return;
    const { website, connection = null } = activeTab(state) ?? {};
    // Until the first page is there, and for errors.
    const shown = website ?? app.website;
    this.#icon.render(app.icon, 'globe');
    setText(this.#name, app.name);
    const [before, domain] = this.#address.querySelectorAll('small');
    if (before && domain) {
      setText(before, shown.before);
      setText(domain, shown.domain);
    }
    this.#address.toggleAttribute('data-foreign', shown.domain !== app.website.domain);
    this.#warning.hidden = connection !== 'insecure';
    const { secureConnection, noConnection, notSecure, aboutWebsite } = texts();
    const about = { secure: secureConnection, insecure: notSecure, none: noConnection };
    this.#button.disabled = !website;
    setLabel(
      this.#button,
      `${app.name}, ${fullName(shown)}. ${aboutWebsite(about[connection ?? 'none'])}`,
    );
  }
}
