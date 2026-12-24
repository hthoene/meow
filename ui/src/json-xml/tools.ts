/** The symbols at the upper right corner. */

import { create, createButton, createIcon, nameButton } from './elements.ts';
import type { Texts } from './texts.ts';

const CONFIRMATION_MS = 1500;

export interface ToolActions {
  search: () => void;
  copy: () => boolean;
  /** None if the original text is all there is. */
  showOriginal: ((isShown: boolean) => void) | null;
}

export class Tools {
  readonly element = create('div', 'meow-json-xml-tools');
  private readonly search: HTMLButtonElement;
  private readonly copy: HTMLButtonElement;
  private readonly original: HTMLButtonElement;
  private readonly status = create('span', 'meow-json-xml-status');
  private texts: Texts;
  /** Only waits. A timer would never end where a website forbids scripts. */
  private pause: Animation | undefined;

  constructor(texts: Texts, actions: ToolActions) {
    this.texts = texts;
    this.search = createButton('meow-json-xml-tool', texts.search, 'search');
    this.search.addEventListener('click', actions.search);
    this.copy = createButton('meow-json-xml-tool', texts.copy, 'copy');
    this.copy.addEventListener('click', () => {
      if (actions.copy()) this.confirmCopy();
    });
    this.original = createButton('meow-json-xml-tool', texts.original, 'original');
    this.original.ariaPressed = 'false';
    this.original.addEventListener('click', () => {
      const isShown = this.original.ariaPressed !== 'true';
      this.original.ariaPressed = String(isShown);
      actions.showOriginal?.(isShown);
    });
    this.status.role = 'status';
    this.element.append(this.search, this.copy, this.status);
    if (actions.showOriginal) this.element.append(this.original);
    // A selection has to stay for the button that copies it.
    this.element.addEventListener('pointerdown', (event) => {
      event.preventDefault();
    });
  }

  rename(texts: Texts): void {
    this.texts = texts;
    nameButton(this.search, texts.search);
    nameButton(this.copy, texts.copy);
    nameButton(this.original, texts.original);
  }

  private confirmCopy(): void {
    this.copy.replaceChildren(createIcon('check'));
    this.status.textContent = this.texts.copied;
    this.pause?.cancel();
    this.pause = this.copy.animate([], CONFIRMATION_MS);
    this.pause.onfinish = () => {
      this.copy.replaceChildren(createIcon('copy'));
      this.status.textContent = '';
    };
  }
}
