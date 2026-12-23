import { applyAppearance } from '../appearance.ts';
import { byId, setText } from '../dom.ts';
import { connectHost } from '../host.ts';
import { applyLanguage, texts } from '../language.ts';
import type { AppCommand, AppOffer } from '../protocol.ts';
import { createName } from '../question.ts';
import { SiteIcon } from '../site-icon.ts';

const card = byId('card', HTMLElement);
const icon = new SiteIcon();
byId('icon', HTMLElement).replaceWith(icon.element);

const send = connectHost((event) => {
  if (event.type === 'snapshot') {
    const { appearance } = event.state;
    applyAppearance(appearance);
    applyLanguage(appearance.language);
    command({ type: 'describeOffer' });
  }
  if (event.type === 'appOffered') show(event.offer);
});
byId('cancel', HTMLButtonElement).addEventListener('click', () => {
  command({ type: 'leaveOffer' });
});
byId('install', HTMLButtonElement).addEventListener('click', () => {
  command({ type: 'install' });
});
send({ type: 'ready' });

function command(command: AppCommand): void {
  send({ type: 'apps', command });
}

/** Comes a second time with the icon. */
function show(offer: AppOffer): void {
  icon.render(offer.icon, 'globe');
  setText(byId('question', HTMLElement), texts().installQuestion(offer.name));
  byId('website', HTMLElement).replaceChildren(...createName(offer.website));
  if (!card.hidden) return;
  card.hidden = false;
  card.focus();
}
