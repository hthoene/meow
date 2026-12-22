import { byId, setIcon, setLabel } from '../dom.ts';
import type { SendCommand } from '../host.ts';
import type { BrowserState } from '../protocol.ts';
import { MAXIMIZE_LABEL, RESTORE_LABEL } from '../strings.ts';

/** Minimize, maximize and close for the frameless window. macOS draws its own buttons. */
export class WindowControls {
  readonly #maximize = byId('maximize', HTMLButtonElement);

  constructor(send: SendCommand) {
    byId('minimize', HTMLButtonElement).addEventListener('click', () => {
      send({ type: 'minimizeWindow' });
    });
    this.#maximize.addEventListener('click', () => {
      send({ type: 'toggleMaximizeWindow' });
    });
    byId('close-window', HTMLButtonElement).addEventListener('click', () => {
      send({ type: 'closeWindow' });
    });
  }

  render({ platform, window: { maximized, focused } }: BrowserState): void {
    const root = document.documentElement;
    root.dataset['platform'] = platform;
    root.toggleAttribute('data-unfocused', !focused);
    byId('window-controls', HTMLElement).hidden = platform === 'macOs';
    setIcon(this.#maximize, maximized ? 'restore' : 'maximize');
    setLabel(this.#maximize, maximized ? RESTORE_LABEL : MAXIMIZE_LABEL);
  }
}
