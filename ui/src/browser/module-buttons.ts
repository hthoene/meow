import { byId, createIcon } from '../dom.ts';
import type { SendCommand } from '../host.ts';
import type { BrowserState, ModuleButton, UiEvent } from '../protocol.ts';
import { anchorOf, onMenuClick } from './anchor.ts';
import { createToolButton } from './tool-button.ts';

/** The buttons of modules, as they look for the visible tab. */
export class ModuleButtons {
  readonly #element = byId('module-buttons', HTMLElement);
  readonly #send: SendCommand;
  #shown: ModuleButton[] | null = null;

  constructor(send: SendCommand) {
    this.#send = send;
  }

  render({ moduleButtons }: BrowserState, event: UiEvent): void {
    if (moduleButtons !== this.#shown) this.#show(moduleButtons);
    if (event.type === 'modulePanelRequested') this.#openPanel(event);
  }

  #show(moduleButtons: ModuleButton[]): void {
    this.#shown = moduleButtons;
    this.#element.hidden = moduleButtons.length === 0;
    const focused = document.activeElement?.getAttribute('data-command');
    const buttons = moduleButtons.map((button) => this.#createButton(button));
    this.#element.replaceChildren(...buttons);
    buttons.find((button) => button.dataset['command'] === focused)?.focus();
  }

  #openPanel({ module, command }: { module: string; command: string }): void {
    const buttons = [...this.#element.querySelectorAll('button')];
    const button = buttons.find(({ dataset }) => dataset['command'] === `${module}/${command}`);
    if (button) {
      this.#send({ type: 'pressModuleButton', module, command, anchor: anchorOf(button) });
    }
  }

  #createButton({ module, command, ...look }: ModuleButton): HTMLButtonElement {
    const button = createToolButton(look, createModuleIcon(module, look.icon));
    button.dataset['command'] = `${module}/${command}`;
    button.disabled = look.disabled;
    if (look.checked) button.ariaPressed = 'true';
    onMenuClick(button, (anchor) => {
      this.#send({ type: 'pressModuleButton', module, command, anchor });
    });
    return button;
  }
}

/** Draws files of the module in the colour of the text, like the icons of Meow. */
function createModuleIcon(module: string, name: string | null): Element {
  if (name?.endsWith('.svg')) {
    const icon = document.createElement('span');
    icon.className = 'meow-module-icon';
    icon.style.maskImage = `url("${encodeURI(`meow://${module}/${name}`)}")`;
    return icon;
  }
  const isKnown = name !== null && document.getElementById(`icon-${name}`) !== null;
  return createIcon(isKnown ? name : 'puzzle');
}
