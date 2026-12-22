import { byId, createIcon } from '../dom.ts';
import type { SendCommand } from '../host.ts';
import type { BrowserState, ModuleButton } from '../protocol.ts';
import { createToolButton } from './tool-button.ts';

/** The buttons of modules, as they look for the visible tab. */
export class ModuleButtons {
  readonly #element = byId('module-buttons', HTMLElement);
  readonly #send: SendCommand;
  #shown: ModuleButton[] | null = null;

  constructor(send: SendCommand) {
    this.#send = send;
  }

  render({ moduleButtons }: BrowserState): void {
    if (moduleButtons === this.#shown) return;
    this.#shown = moduleButtons;
    this.#element.hidden = moduleButtons.length === 0;
    const focused = document.activeElement?.getAttribute('data-command');
    const buttons = moduleButtons.map((button) => this.#createButton(button));
    this.#element.replaceChildren(...buttons);
    buttons.find((button) => button.dataset['command'] === focused)?.focus();
  }

  #createButton({ module, command, ...look }: ModuleButton): HTMLButtonElement {
    const button = createToolButton(look, createModuleIcon(look.icon));
    button.dataset['command'] = `${module}/${command}`;
    button.disabled = look.disabled;
    if (look.checked) button.ariaPressed = 'true';
    button.addEventListener('click', () => {
      this.#send({ type: 'pressModuleButton', module, command });
    });
    return button;
  }
}

function createModuleIcon(name: string | null): Element {
  const isKnown = name !== null && document.getElementById(`icon-${name}`) !== null;
  return createIcon(isKnown ? name : 'puzzle');
}
