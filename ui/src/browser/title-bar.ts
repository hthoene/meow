import type { BrowserState, UiEvent } from '../protocol.ts';

/**
 * Hands a right click on a part that moves the window to what is there. The page gets no event for those, so
 * the browser reports them.
 */
export class TitleBar {
  render(_state: BrowserState, event: UiEvent): void {
    if (event.type !== 'titleBarClicked') return;
    const { x, y } = event.pointer;
    const click = new MouseEvent('contextmenu', { bubbles: true, clientX: x, clientY: y });
    document.elementFromPoint(x, y)?.dispatchEvent(click);
  }
}
