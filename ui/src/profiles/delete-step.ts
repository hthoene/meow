import { byId } from '../dom.ts';
import type { SendCommand } from '../host.ts';
import { texts } from '../language.ts';
import type { ProfileEntry } from '../protocol.ts';
import { createMark, profileName } from './mark.ts';

/** Asks before a profile is deleted. The browser does not know about this question. */
export class DeleteStep {
  readonly #section = byId('delete', HTMLElement);
  readonly #title = byId('delete-title', HTMLElement);
  readonly #keep = byId('keep', HTMLButtonElement);
  readonly #close: () => void;
  #profile: ProfileEntry | null = null;

  /** `close` shows the list again. */
  constructor(send: SendCommand, close: () => void) {
    this.#close = close;
    this.#keep.addEventListener('click', close);
    byId('delete-forever', HTMLButtonElement).addEventListener('click', ({ detail }) => {
      if (!this.#profile || detail > 1) return;
      send({ type: 'deleteProfile', id: this.#profile.id });
      close();
    });
    // The second click of a double click was meant for the list. It must not take the focus either.
    document.addEventListener('mousedown', (event) => {
      if (this.#profile && event.detail > 1) event.preventDefault();
    });
    document.addEventListener('keydown', (event) => {
      if (event.key === 'Escape' && this.#profile) this.#close();
    });
  }

  /** Hides it without a profile. Returns the title. */
  show(profile: ProfileEntry | null): string {
    const isNew = this.#profile?.id !== profile?.id;
    this.#profile = profile;
    this.#section.hidden = profile === null;
    if (!profile) return '';
    const title = texts().deleteQuestion(profileName(profile));
    this.#title.textContent = title;
    byId('delete-mark', HTMLElement).replaceChildren(createMark(profile));
    if (isNew) this.#keep.focus();
    return title;
  }
}
