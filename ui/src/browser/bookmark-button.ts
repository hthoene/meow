import { byId, setLabel } from '../dom.ts';
import type { SendCommand } from '../host.ts';
import { texts } from '../language.ts';
import type { Anchor, BookmarkMenuTopic, BrowserState, UiEvent } from '../protocol.ts';
import { anchorOf, onMenuClick } from './anchor.ts';

/**
 * The star, which tells whether the visible page is a bookmark and opens the menu with all of them. Private
 * windows have no bookmarks.
 */
export class BookmarkButton {
  readonly #button = byId('bookmarks', HTMLButtonElement);
  readonly #send: SendCommand;

  constructor(send: SendCommand) {
    this.#send = send;
    onMenuClick(this.#button, (anchor) => {
      this.#open({ type: 'all' }, anchor);
    });
  }

  render({ pageSaved, profiles }: BrowserState, event: UiEvent): void {
    this.#button.hidden = profiles.current === null;
    this.#button.toggleAttribute('data-on', pageSaved);
    setLabel(this.#button, texts().bookmarkButton(pageSaved));
    if (event.type === 'bookmarkMenuRequested') this.#open(event.topic, anchorOf(this.#button));
    if (event.type === 'menuShown') {
      const isOwn = event.menu?.type === 'bookmarks' && !isOfBar(event.menu.topic);
      this.#button.toggleAttribute('data-open', isOwn);
    }
  }

  #open(topic: BookmarkMenuTopic, anchor: Anchor): void {
    this.#send({ type: 'bookmarks', command: { type: 'openMenu', topic, anchor } });
  }
}

/** Whether a menu opens at the bookmarks bar instead of the star. */
function isOfBar({ type }: BookmarkMenuTopic): boolean {
  return type === 'folder' || type === 'rest' || type === 'actions';
}
