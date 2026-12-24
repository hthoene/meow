import { byId, setIcon, setLabel } from '../dom.ts';
import type { SendCommand } from '../host.ts';
import { texts } from '../language.ts';
import type { BrowserState, TabId, UiEvent } from '../protocol.ts';
import { onContextMenu } from './anchor.ts';
import { activeTab } from './state.ts';

/** Back, forward and reload. */
export class Toolbar {
  readonly #back = byId('back', HTMLButtonElement);
  /** Windows of apps have none. */
  readonly #forward = document.querySelector<HTMLButtonElement>('#forward');
  readonly #reload = byId('reload', HTMLButtonElement);
  #tab: TabId | null = null;
  #loading = false;

  constructor(send: SendCommand) {
    const onTab = (
      button: HTMLButtonElement,
      type: () => 'back' | 'forward' | 'reload' | 'stop',
    ) => {
      button.addEventListener('click', () => {
        if (this.#tab !== null) send({ type: type(), id: this.#tab });
      });
    };
    onTab(this.#back, () => 'back');
    onContextMenu(this.#back, (anchor) => {
      send({ type: 'openMenu', menu: 'back', anchor });
    });
    if (this.#forward) {
      onTab(this.#forward, () => 'forward');
      onContextMenu(this.#forward, (anchor) => {
        send({ type: 'openMenu', menu: 'forward', anchor });
      });
    }
    onTab(this.#reload, () => (this.#loading ? 'stop' : 'reload'));
  }

  render(state: BrowserState, event: UiEvent): void {
    const tab = activeTab(state);
    this.#tab = tab?.id ?? null;
    this.#loading = tab?.loading ?? false;
    this.#back.disabled = !tab?.canGoBack;
    if (this.#forward) this.#forward.disabled = !tab?.canGoForward;
    this.#reload.disabled = !tab?.url;
    setIcon(this.#reload, this.#loading ? 'close' : 'reload');
    setLabel(this.#reload, this.#loading ? texts().stop : texts().reload);
    if (event.type !== 'menuShown') return;
    this.#back.toggleAttribute('data-open', event.menu?.type === 'back');
    this.#forward?.toggleAttribute('data-open', event.menu?.type === 'forward');
  }
}
