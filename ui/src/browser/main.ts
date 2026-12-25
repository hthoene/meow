import { applyAppearance } from '../appearance.ts';
import { byId } from '../dom.ts';
import { connectHost } from '../host.ts';
import { applyLanguage } from '../language.ts';
import type { BrowserState, UiEvent } from '../protocol.ts';
import { AccountNotice } from './account-notice.ts';
import { AccountSign } from './account-sign.ts';
import { AddressBar } from './address-bar.ts';
import { BookmarkBar } from './bookmark-bar.ts';
import { BookmarkButton } from './bookmark-button.ts';
import { DownloadButton } from './download-button.ts';
import { ExtensionBar } from './extension-bar.ts';
import { ExtensionQuestions } from './extension-questions.ts';
import { BarLayout } from './layout.ts';
import { InstallSign } from './install-sign.ts';
import { MainMenuButton } from './main-menu-button.ts';
import { ModuleButtons } from './module-buttons.ts';
import { PausedPage } from './paused-page.ts';
import { PopupSign } from './popup-sign.ts';
import { HangNotice } from './hang-notice.ts';
import { ProfileButton } from './profile-button.ts';
import { QuestionSign } from './question-sign.ts';
import { SideEdge } from './side-edge.ts';
import { applyEvent } from './state.ts';
import { TabBar } from './tab-bar.ts';
import { TidyNotice } from './tidy-notice.ts';
import { TitleBar } from './title-bar.ts';
import { Toolbar } from './toolbar.ts';
import { UpdateButton } from './update-button.ts';
import { WindowControls } from './window-controls.ts';
import { ZoomSign } from './zoom-sign.ts';

let state: BrowserState | null = null;

const send = connectHost(receive);
const addressBar = new AddressBar(send);
const layout = new BarLayout(send);
const parts = [
  layout,
  new SideEdge(send),
  new TabBar(send),
  new TitleBar(),
  new Toolbar(send),
  addressBar,
  new QuestionSign(send),
  new ZoomSign(send),
  new PopupSign(send),
  new InstallSign(send),
  new AccountSign(send),
  new HangNotice(send),
  new AccountNotice(send),
  new PausedPage(send),
  new TidyNotice(send),
  new ModuleButtons(send),
  new ExtensionBar(send),
  new BookmarkButton(send),
  new BookmarkBar(send),
  new DownloadButton(send, byId('main-menu', HTMLElement)),
  new UpdateButton(send),
  new ProfileButton(send),
  new MainMenuButton(send),
  new ExtensionQuestions(send),
  new WindowControls(send),
];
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
  if (event.type === 'snapshot') layout.show();
  for (const part of parts) part.render(state, event);
  if (event.type === 'focusAddressBar') addressBar.focus();
}
