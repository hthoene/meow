import { byId, setIcon, setLabel } from '../dom.ts';
import type { SendCommand } from '../host.ts';
import { texts } from '../language.ts';
import type { BrowserState, TabId } from '../protocol.ts';
import { activeTab } from './state.ts';

/** Back, forward, reload and settings. */
export class Toolbar {
  readonly #back = byId('back', HTMLButtonElement);
  readonly #forward = byId('forward', HTMLButtonElement);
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
    onTab(this.#forward, () => 'forward');
    onTab(this.#reload, () => (this.#loading ? 'stop' : 'reload'));
    byId('settings', HTMLButtonElement).addEventListener('click', () => {
      send({ type: 'openSettings', place: 'anywhere' });
    });
  }

  render(state: BrowserState): void {
    const tab = activeTab(state);
    this.#tab = tab?.id ?? null;
    this.#loading = tab?.loading ?? false;
    this.#back.disabled = !tab?.canGoBack;
    this.#forward.disabled = !tab?.canGoForward;
    this.#reload.disabled = !tab?.url;
    setIcon(this.#reload, this.#loading ? 'close' : 'reload');
    setLabel(this.#reload, this.#loading ? texts().stop : texts().reload);
  }
}
