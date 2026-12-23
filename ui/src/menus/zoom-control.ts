import { activeTab } from '../browser/state.ts';
import { createIcon, setLabel, setText } from '../dom.ts';
import { texts } from '../language.ts';
import { formatPercent } from '../percent.ts';
import type { BrowserState, UiCommand, ZoomStep } from '../protocol.ts';
import type { Menu } from './menu.ts';

/** The size of the visible page. The menu around it stays open while the user changes it. */
export class ZoomControl {
  readonly #menu: Menu;
  readonly #percent = document.createElement('output');
  #shrink: HTMLElement | null = null;
  #enlarge: HTMLElement | null = null;

  constructor(menu: Menu) {
    this.#menu = menu;
  }

  /** `more` stands behind the buttons for the size. */
  create(state: BrowserState, ...more: HTMLElement[]): HTMLElement {
    const name = document.createElement('span');
    name.textContent = texts().zoom;
    this.#shrink = this.createButton(zoomCommand(state, 'shrink'), 'minus', texts().zoomOut);
    this.#enlarge = this.createButton(zoomCommand(state, 'enlarge'), 'plus', texts().zoomIn);
    const row = document.createElement('div');
    row.role = 'group';
    row.ariaLabel = texts().zoom;
    row.className = 'meow-zoom';
    row.append(name, this.#shrink, this.#percent, this.#enlarge, ...more);
    return row;
  }

  createButton(command: UiCommand | false, icon: string, label: string): HTMLElement {
    const button = this.#menu.createEntry(command, createIcon(icon));
    setLabel(button, label);
    return button;
  }

  render(state: BrowserState): void {
    const zoom = activeTab(state)?.zoom;
    setText(this.#percent, formatPercent(zoom?.percent ?? 100));
    if (this.#shrink) this.#shrink.ariaDisabled = String(!zoom?.canShrink);
    if (this.#enlarge) this.#enlarge.ariaDisabled = String(!zoom?.canEnlarge);
  }
}

export function zoomCommand(state: BrowserState, step: ZoomStep): UiCommand | false {
  const tab = activeTab(state);
  return tab !== undefined && { type: 'zoom', id: tab.id, step };
}
