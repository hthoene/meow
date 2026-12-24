import type { Anchor } from '../protocol.ts';

/** The place of a button, for a menu that opens without a click on it. */
export function anchorOf(button: Element, pressedAt: number | null = null): Anchor {
  const { x, y, width, height } = button.getBoundingClientRect();
  return { button: { x, y, width, height }, pressedAt };
}

/**
 * For every button that opens a menu or popup of the browser. The browser needs to know when the
 * mouse went down, because that already closes what is open, and the click must not open it again.
 */
export function onMenuClick(button: HTMLElement, open: (anchor: Anchor) => void): void {
  const pressedAt = watchPresses(button);
  button.addEventListener('click', ({ detail }) => {
    const isKeyboard = detail === 0;
    open(anchorOf(button, isKeyboard ? null : pressedAt()));
  });
}

/** Like `onMenuClick` for a menu that opens with the right mouse button. */
export function onContextMenu(button: HTMLElement, open: (anchor: Anchor) => void): void {
  const pressedAt = watchPresses(button);
  button.addEventListener('contextmenu', (event) => {
    event.preventDefault();
    const isKeyboard = event.button !== 2;
    open(anchorOf(button, isKeyboard ? null : pressedAt()));
  });
}

/** Returns a function that tells when the mouse last went down. */
function watchPresses(button: HTMLElement): () => number | null {
  let pressedAt: number | null = null;
  button.addEventListener('pointerdown', ({ timeStamp }) => {
    pressedAt = Date.now() - (performance.now() - timeStamp);
  });
  return () => pressedAt;
}
