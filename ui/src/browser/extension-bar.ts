import { byId, createIcon } from '../dom.ts';
import type { SendCommand } from '../host.ts';
import type { BrowserState, ExtensionAction } from '../protocol.ts';
import { onMenuClick } from './anchor.ts';
import { createToolButton } from './tool-button.ts';

/** The icons of the installed extensions. */
export class ExtensionBar {
  readonly #element = byId('extensions', HTMLElement);
  readonly #send: SendCommand;
  #extensions: ExtensionAction[] | null = null;

  constructor(send: SendCommand) {
    this.#send = send;
  }

  render({ extensions }: BrowserState): void {
    if (extensions === this.#extensions) return;
    this.#extensions = extensions;
    this.#element.hidden = extensions.length === 0;
    const focused = document.activeElement?.getAttribute('data-extension');
    const buttons = extensions.map((extension) => this.#createButton(extension));
    this.#element.replaceChildren(...buttons);
    buttons.find((button) => button.dataset['extension'] === focused)?.focus();
  }

  #createButton(extension: ExtensionAction): HTMLButtonElement {
    const button = createToolButton(extension, createExtensionIcon(extension.icon));
    button.dataset['extension'] = extension.id;
    button.disabled = !extension.enabled;
    onMenuClick(button, (anchor) => {
      this.#send({ type: 'activateExtension', id: extension.id, anchor });
    });
    return button;
  }
}

function createExtensionIcon(address: string | null): Element {
  if (address === null) return createIcon('puzzle');
  const image = new Image();
  image.alt = '';
  image.src = address;
  return image;
}
