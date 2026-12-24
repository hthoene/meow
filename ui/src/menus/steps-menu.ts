import { byId } from '../dom.ts';
import { texts } from '../language.ts';
import type { PageStep, PageSteps } from '../protocol.ts';
import { SiteIcon } from '../site-icon.ts';
import { Menu } from './menu.ts';

if (location.hash === '#forward') byId('menu', HTMLElement).dataset['label'] = 'forward';
const menu = new Menu(
  (event) => {
    if (event.type === 'pageSteps') show(event.steps);
  },
  { type: 'describeSteps' },
);

/** Icons may follow after the first answer, while the user already moves through the pages. */
function show({ tab, pages }: PageSteps): void {
  const focused = [...document.querySelectorAll('button')].findIndex(
    (entry) => entry === document.activeElement,
  );
  menu.showContext(...pages.map((page) => createEntry(tab, page)));
  if (focused >= 0) document.querySelectorAll('button')[focused]?.focus();
}

function createEntry(id: number, { position, url, title, icon }: PageStep): HTMLElement {
  const site = new SiteIcon();
  const name = document.createElement('span');
  site.render(icon, 'globe');
  name.textContent = title || url || texts().newTab;
  const entry = menu.createEntry({ type: 'goToStep', id, position }, site.element, name);
  entry.className = 'meow-step';
  entry.title = url;
  return entry;
}
