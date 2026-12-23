import { createIcon } from './dom.ts';

/** The icon of a website, or a symbol while there is none. */
export class SiteIcon {
  readonly element = document.createElement('span');
  #source = '';

  constructor() {
    this.element.className = 'meow-site-icon';
  }

  render(address: string | null, symbol: string): void {
    const source = address ?? symbol;
    if (source === this.#source) return;
    this.#source = source;
    if (address === null) {
      this.element.replaceChildren(createIcon(symbol));
      return;
    }
    const image = new Image();
    image.alt = '';
    // Otherwise the image would be dragged instead of what it belongs to.
    image.draggable = false;
    image.src = address;
    image.addEventListener('error', () => {
      image.replaceWith(createIcon(symbol));
    });
    this.element.replaceChildren(image);
  }
}
