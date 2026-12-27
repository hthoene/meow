/** The tab or folded group that a key moves the focus to, if it is one for that. */
export function focusTarget(
  list: HTMLElement,
  from: HTMLButtonElement,
  event: KeyboardEvent,
): HTMLButtonElement | undefined {
  if (event.altKey || event.ctrlKey || event.metaKey) return undefined;
  const isVertical = list.ariaOrientation === 'vertical';
  const previous = isVertical ? 'ArrowUp' : 'ArrowLeft';
  const next = isVertical ? 'ArrowDown' : 'ArrowRight';
  const tabs = [...list.querySelectorAll<HTMLButtonElement>('[role="tab"]')];
  const step = isVertical || getComputedStyle(list).direction === 'ltr' ? 1 : -1;
  const index = tabs.indexOf(from);
  switch (event.key) {
    case 'Home':
      return tabs[0];
    case 'End':
      return tabs.at(-1);
    case previous:
      return tabs.at((index - step) % tabs.length);
    case next:
      return tabs.at((index + step) % tabs.length);
    default:
      return undefined;
  }
}

/** Keeps exactly one tab reachable with the Tab key: the focused one, otherwise the visible one. */
export class TabStop {
  readonly #list: HTMLElement;
  #button: HTMLButtonElement | undefined;

  constructor(list: HTMLElement, active: () => HTMLButtonElement | undefined) {
    this.#list = list;
    list.addEventListener('focusin', ({ target }) => {
      this.set(target);
    });
    list.addEventListener('focusout', ({ relatedTarget }) => {
      if (!list.contains(relatedTarget as Node | null)) this.set(active());
    });
  }

  set(target: EventTarget | null | undefined): void {
    if (target === this.#button) return;
    if (this.#button) this.#button.tabIndex = -1;
    const button = target instanceof HTMLButtonElement ? target : undefined;
    if (button) button.tabIndex = 0;
    this.#button = button;
  }

  /** The place of the focused tab or head among all that are shown, or -1. */
  focusedIndex(): number {
    const focused = document.activeElement?.closest('.meow-tab');
    return focused ? this.#shownParts().indexOf(focused) : -1;
  }

  /** Moves the focus to the neighbour when the focused tab was closed. */
  focusNear(index: number): void {
    const tabs = this.#shownParts();
    (tabs[index] ?? tabs.at(-1))?.querySelector('button')?.focus();
  }

  #shownParts(): Element[] {
    return [...this.#list.querySelectorAll('.meow-tab')];
  }
}
