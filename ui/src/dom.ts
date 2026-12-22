import type { Rect } from './protocol.ts';

/** Returns an element of the page by its ID. A wrong ID or type is a programming error. */
export function byId<T extends Element>(id: string, type: new () => T): T {
  const element = document.getElementById(id);
  if (!(element instanceof type)) throw new Error(`#${id} is not a ${type.name}`);
  return element;
}

/** The place of a button, for what the browser opens below it. */
export function anchorOf(button: Element): Rect {
  const { x, y, width, height } = button.getBoundingClientRect();
  return { x, y, width, height };
}

/** Creates a decorative icon from the symbols at the top of the page. */
export function createIcon(name: string): SVGSVGElement {
  const namespace = 'http://www.w3.org/2000/svg';
  const icon = document.createElementNS(namespace, 'svg');
  icon.setAttribute('aria-hidden', 'true');
  icon.append(document.createElementNS(namespace, 'use'));
  setIcon(icon, name);
  return icon;
}

/** Changes the symbol an icon shows. */
export function setIcon(icon: Element, name: string): void {
  setAttribute(icon.querySelector('use'), 'href', `#icon-${name}`);
}

/** Names a button that only shows an icon, for assistive technology and as a tooltip. */
export function setLabel(button: Element, label: string): void {
  setAttribute(button, 'aria-label', label);
  setAttribute(button, 'title', label);
}

/** Writes an attribute only when it differs, so unchanged elements cost no style work. */
export function setAttribute(element: Element | null, name: string, value: string): void {
  if (element && element.getAttribute(name) !== value) element.setAttribute(name, value);
}

/** Writes text only when it differs. */
export function setText(element: Element, text: string): void {
  if (element.textContent !== text) element.textContent = text;
}
