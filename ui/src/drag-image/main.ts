import { applyAppearance } from '../appearance.ts';
import { symbolOf, tabTitle } from '../browser/tab-view.ts';
import { byId } from '../dom.ts';
import { connectHost } from '../host.ts';
import { applyLanguage } from '../language.ts';
import { SiteIcon } from '../site-icon.ts';

const image = byId('tab', HTMLElement);
const send = connectHost((event) => {
  if (event.type !== 'dragImage') return;
  const { appearance, tab } = event.image;
  applyAppearance(appearance);
  applyLanguage(appearance.language);
  const icon = new SiteIcon();
  icon.render(tab.icon, symbolOf(tab.url));
  const title = document.createElement('span');
  title.className = 'meow-label';
  title.textContent = tabTitle(tab);
  image.replaceChildren(icon.element, title);
});
send({ type: 'transfer', command: { type: 'describeImage' } });
