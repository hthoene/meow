import { byId, createIcon, setLabel } from '../dom.ts';
import type { SendCommand } from '../host.ts';
import type { BrowserState, ExtensionAction } from '../protocol.ts';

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
    const button = document.createElement('button');
    button.type = 'button';
    button.className = 'meow-tool';
    button.dataset['extension'] = extension.id;
    button.disabled = !extension.enabled;
    const { title, badge } = extension;
    setLabel(button, badge ? `${title} (${badge})` : title);
    button.append(createExtensionIcon(extension.icon));
    if (badge) {
      const label = document.createElement('span');
      label.className = 'meow-badge';
      label.textContent = badge;
      button.append(label);
    }
    button.addEventListener('click', () => {
      const { x, y, width, height } = button.getBoundingClientRect();
      this.#send({ type: 'activateExtension', id: extension.id, anchor: { x, y, width, height } });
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
