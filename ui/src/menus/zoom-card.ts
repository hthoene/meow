import { activeTab, applyEvent } from '../browser/state.ts';
import { texts } from '../language.ts';
import type { BrowserState, UiEvent } from '../protocol.ts';
import { Menu } from './menu.ts';
import { ZoomControl, zoomCommand } from './zoom-control.ts';

let state: BrowserState | null = null;
let reset: HTMLButtonElement | null = null;
const menu = new Menu(receive);
const zoom = new ZoomControl(menu);

function receive(event: UiEvent): void {
  if (event.type === 'snapshot') state = event.state;
  if (!state) return;
  state = applyEvent(state, event);
  if (event.type === 'snapshot') {
    reset = menu.createEntry(zoomCommand(state, 'reset'), texts().resetZoom);
    reset.className = 'meow-zoom-reset';
    menu.showContext(zoom.create(state, reset));
  }
  zoom.render(state);
  if (reset) reset.ariaDisabled = String(!activeTab(state)?.zoom.changed);
}
