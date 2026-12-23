import { splitHighlights } from '@slop2gether/theme/components/highlight.mjs';

import { createIcon, setLabel } from '../dom.ts';
import { texts } from '../language.ts';
import type { PageVisit } from '../protocol.ts';
import { SiteIcon } from '../site-icon.ts';

export interface RowOptions {
  /** Finds the row again after the list was built anew. */
  key: string;
  page: PageVisit;
  icon: string | null;
  time: string;
  /** What the user looks for. */
  words: string[];
  open: (inNewTab: boolean) => void;
  remove: () => void;
}

/** A visited page or a closed tab. */
export function createVisit({ key, page, icon, time, words, open, remove }: RowOptions) {
  const row = document.createElement('li');
  const button = document.createElement('button');
  const close = document.createElement('button');
  const image = new SiteIcon();
  const site = siteOf(page.url);
  const title = page.title || site;
  row.className = 'meow-visit';
  row.dataset['key'] = key;
  button.type = 'button';
  button.className = 'meow-visit-page';
  button.title = `${title}\n${page.url}`;
  image.render(icon, 'globe');
  button.append(
    createText('meow-visit-time', time, []),
    image.element,
    createText('meow-visit-title', title, words),
    ...(page.title ? [createText('meow-visit-site', site, words)] : []),
  );
  button.addEventListener('click', (event) => {
    open(event.ctrlKey || event.metaKey);
  });
  button.addEventListener('auxclick', (event) => {
    if (event.button === 1) open(true);
  });
  // Otherwise the middle button would begin to scroll.
  button.addEventListener('mousedown', (event) => {
    if (event.button === 1) event.preventDefault();
  });
  button.addEventListener('keydown', (event) => {
    if (event.key === 'Delete') remove();
  });
  close.type = 'button';
  close.className = 'meow-visit-remove';
  close.append(createIcon('close'));
  setLabel(close, texts().remove);
  close.ariaLabel = texts().removePage(title);
  close.addEventListener('click', remove);
  row.append(button, close);
  return row;
}

/** What a website is called, or where a file is. */
function siteOf(address: string): string {
  const { host, pathname } = new URL(address);
  return host.replace(/^www\./, '') || decodeURI(pathname);
}

function createText(className: string, text: string, words: string[]): HTMLElement {
  const element = document.createElement('span');
  element.className = className;
  const parts = words.length > 0 ? splitHighlights(text, words) : [{ text, match: false }];
  element.append(...parts.map((part) => (part.match ? createMark(part.text) : part.text)));
  return element;
}

function createMark(text: string): HTMLElement {
  const mark = document.createElement('mark');
  mark.textContent = text;
  return mark;
}
