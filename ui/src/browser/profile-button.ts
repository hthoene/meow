import { byId, setLabel } from '../dom.ts';
import type { SendCommand } from '../host.ts';
import { texts } from '../language.ts';
import { createDrawing, createMark, profileName } from '../profiles/mark.ts';
import { EYE_CROSSED } from '../profiles/symbols.ts';
import type { Anchor, BrowserState, Profiles, UiEvent } from '../protocol.ts';
import { anchorOf, onMenuClick } from './anchor.ts';

/** Shows the profile of the window and opens the menu with all of them. Private windows have no menu. */
export class ProfileButton {
  readonly #button = byId('profile', HTMLButtonElement);
  readonly #private = byId('private', HTMLElement);
  readonly #menu = byId('main-menu', HTMLButtonElement);
  readonly #send: SendCommand;
  #profiles: Profiles | null = null;
  #language: string | null = null;

  constructor(send: SendCommand) {
    this.#send = send;
    this.#private.prepend(createDrawing(EYE_CROSSED));
    onMenuClick(this.#button, (anchor) => {
      this.#open(anchor);
    });
  }

  render({ profiles, appearance: { language } }: BrowserState, event: UiEvent): void {
    if (profiles !== this.#profiles || language !== this.#language) {
      this.#profiles = profiles;
      this.#language = language;
      this.#show(profiles);
    }
    if (event.type === 'profileMenuRequested' && profiles.current !== null) {
      // The shortcut works without the button too.
      this.#open(anchorOf(this.#button.hidden ? this.#menu : this.#button));
    }
  }

  #show({ current, all, options: { button } }: Profiles): void {
    this.#private.hidden = current !== null;
    const profile = all.find(({ id }) => id === current);
    this.#button.hidden =
      !profile || button === 'never' || (button === 'automatic' && all.length < 2);
    if (!profile) return;
    this.#button.replaceChildren(createMark(profile));
    setLabel(this.#button, texts().currentProfile(profileName(profile)));
  }

  #open(anchor: Anchor): void {
    this.#send({ type: 'openMenu', menu: 'profiles', anchor });
  }
}
