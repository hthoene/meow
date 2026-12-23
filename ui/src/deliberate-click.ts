/**
 * A page could ask for a double click where a dangerous button is going to be, and press it with the
 * second one.
 */
const IGNORED_MILLISECONDS = 700;

/** Calls `action` for clicks on a button that has just appeared, except for the first moment. */
export function onDeliberateClick(button: HTMLButtonElement, action: () => void): void {
  const shownAt = performance.now();
  button.addEventListener('click', () => {
    if (performance.now() - shownAt > IGNORED_MILLISECONDS) action();
  });
}
