/** Fills a document with an error, which belongs to Chromium. It has no other connection to Meow. */

import { applyAppearance } from '../appearance.ts';
import { onDeliberateClick } from '../deliberate-click.ts';
import { applyLanguage, texts } from '../language.ts';
import type { ErrorPage } from '../protocol.ts';
import { describe, type Look } from './look.ts';

declare global {
  /** From Chromium, for its own buttons. */
  var errorPageController: { reloadButtonClick: () => void } | undefined;
  var certificateErrorPageController: { proceed: () => void } | undefined;
  /** From the browser. */
  var leaveErrorPage: (() => void) | undefined;
}

/** Each drawing starts at the same distance from the edge, where the text below begins. */
const ICONS: Record<Look['icon'], string> = {
  warning: 'M12 4.5 3.5 19h17zM12 10v4m0 2.4v.1',
  offline:
    'M3.5 9.5a13 13 0 0 1 4-2.6M11.5 6a13 13 0 0 1 9 3.5M6.5 13a8.5 8.5 0 0 1 4-2.2M15 11.3a8.5 8.5 0 0 1 2.5 1.7M9.5 16.2a4 4 0 0 1 5 0M12 19.2v.1M4.5 4.5l15 15',
  page: 'M3.5 3.5h8l4 4v13h-12zM11.5 3.5v4h4M7 12v.5M12 12v.5M7 17c1.5-1.7 3.5-1.7 5 0',
};

/** Can be called again if something about the page changes. */
export function show(page: ErrorPage, style: string): void {
  const sheet = new CSSStyleSheet();
  sheet.replaceSync(style);
  applyAppearance(page.appearance);
  applyLanguage(page.appearance.language);
  const look = describe(page.problem, texts());
  const body = document.createElement('body');
  body.append(createMain(page, look));
  document.head.replaceChildren();
  document.body.replaceWith(body);
  document.adoptedStyleSheets = [sheet];
  document.title = page.title || page.website;
}

function createMain({ website, code }: ErrorPage, look: Look): HTMLElement {
  const main = document.createElement('main');
  main.className = 'meow-message';
  main.toggleAttribute('data-warns', look.icon === 'warning');
  const text = document.createElement('div');
  text.className = 'meow-message-text';
  const title = createText('h1', look.title, 'title');
  title.id = 'title';
  main.setAttribute('aria-labelledby', title.id);
  const site = createText('p', website);
  site.classList.add('meow-message-site');
  site.dir = 'ltr';
  text.append(title, site, createText('p', look.reason));
  if (code) text.append(createText('p', code, 'caption'));
  main.append(createIcon(look.icon), text, createActions(look));
  if (look.note) main.append(createText('p', look.note, 'caption'));
  return main;
}

function createActions({ action, canContinue }: Look): HTMLElement {
  const actions = document.createElement('div');
  actions.className = 'meow-message-actions';
  const first = createButton(action === 'leave' ? texts().leaveWarning : texts()[action]);
  first.dataset['variant'] = 'primary';
  first.addEventListener('click', action === 'leave' ? leave : reload);
  actions.append(first);
  if (canContinue) {
    const next = createButton(texts().continueAnyway);
    onDeliberateClick(next, () => certificateErrorPageController?.proceed());
    actions.append(next);
  }
  return actions;
}

function leave(): void {
  globalThis.leaveErrorPage?.();
}

function reload(): void {
  if (globalThis.errorPageController) globalThis.errorPageController.reloadButtonClick();
  else location.reload();
}

function createButton(name: string): HTMLButtonElement {
  const button = document.createElement('button');
  button.className = 's2g-button';
  button.type = 'button';
  button.textContent = name;
  return button;
}

function createText(tag: 'h1' | 'p', content: string, variant?: string): HTMLElement {
  const element = document.createElement(tag);
  element.className = 's2g-typography';
  if (variant) element.dataset['variant'] = variant;
  element.textContent = content;
  return element;
}

function createIcon(name: Look['icon']): SVGSVGElement {
  const namespace = 'http://www.w3.org/2000/svg';
  const icon = document.createElementNS(namespace, 'svg');
  icon.classList.add('meow-message-icon');
  icon.setAttribute('viewBox', '0 0 24 24');
  icon.setAttribute('aria-hidden', 'true');
  const path = document.createElementNS(namespace, 'path');
  path.setAttribute('d', ICONS[name]);
  icon.append(path);
  return icon;
}
