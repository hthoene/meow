import { byId, setLabel } from '../dom.ts';
import { isUnfinished, progressOf } from '../downloads.ts';
import type { SendCommand } from '../host.ts';
import { texts } from '../language.ts';
import type { Anchor, BrowserState, Menu, UiEvent } from '../protocol.ts';
import { anchorOf, onMenuClick } from './anchor.ts';

/** Shows quietly how far the downloads are and opens the menu with them. */
export class DownloadButton {
  readonly #button = byId('downloads', HTMLButtonElement);
  readonly #progress = byId('download-progress', HTMLProgressElement);
  readonly #neighbour: HTMLElement;
  readonly #send: SendCommand;

  /** The menu opens at the neighbour while there is no button. */
  constructor(send: SendCommand, neighbour: HTMLElement) {
    this.#send = send;
    this.#neighbour = neighbour;
    onMenuClick(this.#button, (anchor) => {
      this.#open('downloads', anchor);
    });
  }

  render({ downloads, downloadSettings }: BrowserState, event: UiEvent): void {
    this.#button.hidden = downloads.length === 0 && downloadSettings.button === 'automatic';
    const isWaiting = downloads.some(({ state }) => state.type === 'dangerous');
    const loading = downloads.filter(
      (download) => isUnfinished(download) && download.state.type !== 'dangerous',
    );
    const progress = progressOf(loading);
    this.#progress.hidden = loading.length === 0;
    if (progress === null) this.#progress.removeAttribute('value');
    else this.#progress.value = progress;
    this.#button.toggleAttribute('data-attention', isWaiting);
    setLabel(this.#button, texts().downloadButton(loading.length, isWaiting));
    if (event.type === 'downloadMenuRequested') {
      // The shortcut works without the button too.
      const button = this.#button.hidden ? this.#neighbour : this.#button;
      this.#open(event.menu, anchorOf(button));
    }
  }

  #open(menu: Menu, anchor: Anchor): void {
    this.#send({ type: 'openMenu', menu, anchor });
  }
}
