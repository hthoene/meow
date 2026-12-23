import { applyAppearance } from '../appearance.ts';
import { byId } from '../dom.ts';
import { connectHost } from '../host.ts';
import { applyLanguage } from '../language.ts';
import { createDrawing } from '../profiles/mark.ts';
import { EYE_CROSSED } from '../profiles/symbols.ts';
import type { Appearance } from '../protocol.ts';

/** Tells what a private window is, as long as a tab in it is empty. */
const page = byId('private', HTMLElement);
page.prepend(createDrawing(EYE_CROSSED));

const send = connectHost((event) => {
  if (event.type === 'appearanceChanged') showAppearance(event.appearance);
  if (event.type !== 'snapshot') return;
  showAppearance(event.state.appearance);
  // Anyone can enter the address in another window, about which this would be wrong.
  page.hidden = event.state.profiles.current !== null;
});
send({ type: 'ready' });

function showAppearance(appearance: Appearance): void {
  applyAppearance(appearance);
  applyLanguage(appearance.language);
}
