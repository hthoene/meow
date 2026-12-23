import { byId, setIcon, setLabel } from '../dom.ts';
import type { SendCommand } from '../host.ts';
import { texts } from '../language.ts';
import type { BrowserState } from '../protocol.ts';

/** Minimize, maximize and close for the frameless window. macOS draws its own buttons. */
export class WindowControls {
  readonly #maximize = byId('maximize', HTMLButtonElement);

  constructor(send: SendCommand) {
    byId('minimize', HTMLButtonElement).addEventListener('click', () => {
      send({ type: 'minimizeWindow' });
    });
    measureScreen();
    addEventListener('resize', measureScreen);
    this.#maximize.addEventListener('click', () => {
      send({ type: 'toggleMaximizeWindow' });
    });
    byId('close-window', HTMLButtonElement).addEventListener('click', () => {
      send({ type: 'closeWindow' });
    });
  }

  render({ platform, window: { maximized, focused, hiddenEdge } }: BrowserState): void {
    const root = document.documentElement;
    root.dataset['platform'] = platform;
    root.toggleAttribute('data-unfocused', !focused);
    root.style.setProperty('--hidden-edge', String(hiddenEdge));
    byId('window-controls', HTMLElement).hidden = platform === 'macOs';
    setIcon(this.#maximize, maximized ? 'restore' : 'maximize');
    setLabel(this.#maximize, maximized ? texts().restore : texts().maximize);
  }
}

/** The scaling changes with the screen, and with it the size of the window in CSS pixels. */
function measureScreen(): void {
  const pixel = `${String(1 / devicePixelRatio)}px`;
  document.documentElement.style.setProperty('--screen-pixel', pixel);
}
