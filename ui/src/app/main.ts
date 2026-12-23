import { applyAppearance } from '../appearance.ts';
import { DownloadButton } from '../browser/download-button.ts';
import { ExtensionBar } from '../browser/extension-bar.ts';
import { HangNotice } from '../browser/hang-notice.ts';
import { watchSizes } from '../browser/layout.ts';
import { PopupSign } from '../browser/popup-sign.ts';
import { QuestionSign } from '../browser/question-sign.ts';
import { applyEvent } from '../browser/state.ts';
import { Toolbar } from '../browser/toolbar.ts';
import { WindowControls } from '../browser/window-controls.ts';
import { ZoomSign } from '../browser/zoom-sign.ts';
import { byId } from '../dom.ts';
import { connectHost } from '../host.ts';
import { applyLanguage } from '../language.ts';
import type { BrowserState, UiEvent } from '../protocol.ts';
import { AppSite } from './site.ts';

const bar = byId('bar', HTMLElement);
const openInTab = byId('open-in-tab', HTMLButtonElement);
let state: BrowserState | null = null;
let reported = 0;

const send = connectHost(receive);
const parts = [
  new Toolbar(send),
  new AppSite(send),
  new QuestionSign(send),
  new ZoomSign(send),
  new PopupSign(send),
  new HangNotice(send),
  new ExtensionBar(send),
  new DownloadButton(send, openInTab),
  new WindowControls(send),
];
openInTab.addEventListener('click', () => {
  send({ type: 'apps', command: { type: 'openPageInTab' } });
});
send({ type: 'ready' });

function receive(event: UiEvent): void {
  if (event.type === 'snapshot') state = event.state;
  if (!state) return;
  const previous = state.appearance;
  state = applyEvent(state, event);
  if (event.type === 'snapshot' || state.appearance !== previous) {
    applyAppearance(state.appearance);
    applyLanguage(state.appearance.language);
  }
  for (const part of parts) part.render(state, event);
  if (!bar.hidden) return;
  bar.hidden = false;
  watchSizes([bar], report);
}

function report(): void {
  const { height } = bar.getBoundingClientRect();
  if (height === reported) return;
  reported = height;
  send({ type: 'resized', height, left: 0, right: 0 });
}
