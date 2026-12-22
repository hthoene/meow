import { applyAppearance } from '../appearance.ts';
import { byId } from '../dom.ts';
import { connectHost } from '../host.ts';
import type { BrowserState, UiEvent } from '../protocol.ts';
import { AddressBar } from './address-bar.ts';
import { ExtensionBar } from './extension-bar.ts';
import { applyEvent } from './state.ts';
import { TabBar } from './tab-bar.ts';
import { Toolbar } from './toolbar.ts';
import { WindowControls } from './window-controls.ts';

const bar = byId('bar', HTMLElement);
let state: BrowserState | null = null;

const send = connectHost(receive);
const addressBar = new AddressBar(send);
const parts = [
  new TabBar(send),
  new Toolbar(send),
  addressBar,
  new ExtensionBar(send),
  new WindowControls(send),
];
send({ type: 'ready' });

function receive(event: UiEvent): void {
  if (event.type === 'snapshot') state = event.state;
  if (!state) return;
  const previous = state.appearance;
  state = applyEvent(state, event);
  if (event.type === 'snapshot' || state.appearance !== previous) applyAppearance(state.appearance);
  for (const part of parts) part.render(state);
  if (event.type === 'focusAddressBar') addressBar.focus();
  if (event.type === 'snapshot') show();
}

/** Shows the bar once it has its content and keeps the browser informed about its height. */
function show(): void {
  if (!bar.hidden) return;
  bar.hidden = false;
  new ResizeObserver(() => {
    send({ type: 'resized', height: bar.getBoundingClientRect().height });
  }).observe(bar);
}
