import { createIcon } from '../dom.ts';
import { texts } from '../language.ts';
import type { Suggestion, SuggestionList } from '../protocol.ts';
import { SiteIcon } from '../site-icon.ts';
import { shortAddress, splitWords } from './words.ts';

/** The first row, which does the same as the Enter key without a selection. */
export function createTypedRow({ text, searchEngine }: SuggestionList): HTMLElement {
  const isAddress = searchEngine === null;
  return createRow(
    createSiteIcon(null, isAddress ? 'globe' : 'search'),
    createText('meow-suggestion-title', text.trim()),
    createText(
      'meow-suggestion-address',
      isAddress ? texts().openAddress : texts().searchWith(searchEngine),
    ),
  );
}

export function createSuggestionRow(
  entry: Suggestion,
  { text, icons }: SuggestionList,
): HTMLElement {
  const { kind, title, url } = entry;
  const address = shortAddress(url);
  const image = entry.icon === null ? null : (icons[entry.icon] ?? null);
  const row = createRow(
    createSiteIcon(image, kind === 'search' ? 'search' : 'globe'),
    createTitle(title || address, text),
    createText('meow-suggestion-address', title ? address : ''),
  );
  if (kind === 'tab') row.append(createText('meow-suggestion-switch', texts().switchToTab));
  if (kind === 'bookmark') row.append(createStar());
  return row;
}

function createRow(icon: HTMLElement, title: HTMLElement, address: HTMLElement): HTMLElement {
  const row = document.createElement('li');
  const text = document.createElement('span');
  row.className = 'meow-suggestion';
  row.role = 'option';
  text.className = 'meow-suggestion-text';
  text.append(title, address);
  row.append(icon, text);
  return row;
}

function createSiteIcon(image: string | null, symbol: string): HTMLElement {
  const icon = new SiteIcon();
  icon.render(image, symbol);
  return icon.element;
}

function createTitle(title: string, typed: string): HTMLElement {
  const element = createText('meow-suggestion-title', '');
  for (const { text, match } of splitWords(title, typed)) {
    const part = match ? document.createElement('mark') : document.createElement('span');
    part.textContent = text;
    element.append(part);
  }
  return element;
}

function createStar(): SVGSVGElement {
  const star = createIcon('star');
  star.classList.add('meow-suggestion-star');
  return star;
}

function createText(className: string, text: string): HTMLElement {
  const element = document.createElement('span');
  element.className = className;
  element.textContent = text;
  return element;
}
