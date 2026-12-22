import { byId, setLabel } from '../dom.ts';
import type { SendCommand } from '../host.ts';
import { texts } from '../language.ts';
import { createMark, profileName } from '../profiles/mark.ts';
import type { Anchor, BrowserState, Profiles, UiEvent } from '../protocol.ts';
import { anchorOf, onMenuClick } from './anchor.ts';

/** Shows the profile of the window and opens the menu with all of them. */
export class ProfileButton {
  readonly #button = byId('profile', HTMLButtonElement);
  readonly #settings = byId('settings', HTMLButtonElement);
  readonly #send: SendCommand;
  #profiles: Profiles | null = null;
  #language: string | null = null;

  constructor(send: SendCommand) {
    this.#send = send;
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
    if (event.type === 'profileMenuRequested') {
      // The shortcut works without the button too.
      this.#open(anchorOf(this.#button.hidden ? this.#settings : this.#button));
    }
  }

  #show({ current, all, options: { button } }: Profiles): void {
    const isTold = all.length > 1 || current === null;
    this.#button.hidden = button === 'never' || (button === 'automatic' && !isTold);
    const profile = all.find(({ id }) => id === current) ?? null;
    this.#button.replaceChildren(createMark(profile));
    const name = profile ? profileName(profile) : texts().temporaryProfile;
    setLabel(this.#button, texts().currentProfile(name));
  }

  #open(anchor: Anchor): void {
    this.#send({ type: 'openMenu', menu: 'profiles', anchor });
  }
}
