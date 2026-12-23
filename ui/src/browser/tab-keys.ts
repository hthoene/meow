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
