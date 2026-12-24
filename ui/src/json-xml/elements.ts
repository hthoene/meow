/** Creates elements. In an XML document, `document.createElement` would not create any of HTML. */

const HTML = 'http://www.w3.org/1999/xhtml';
const SVG = 'http://www.w3.org/2000/svg';

export function create<Name extends keyof HTMLElementTagNameMap>(
  name: Name,
  className: string,
  ...content: (Node | string)[]
): HTMLElementTagNameMap[Name] {
  const element = document.createElementNS(HTML, name) as HTMLElementTagNameMap[Name];
  if (className) element.className = className;
  element.append(...content);
  return element;
}

const ICONS = {
  check: 'm5.5 12.5 4 4 9-9',
  copy: 'M10.5 8.5h7a2 2 0 0 1 2 2v7a2 2 0 0 1-2 2h-7a2 2 0 0 1-2-2v-7a2 2 0 0 1 2-2zM15.5 8.5v-2a2 2 0 0 0-2-2h-7a2 2 0 0 0-2 2v7a2 2 0 0 0 2 2h2',
  down: 'm7 9.5 5 5 5-5',
  original: 'M5 7h14M5 12h14M5 17h9',
  right: 'm9.5 7 5 5-5 5',
  search: 'M16.5 10.5a6 6 0 1 1-12 0a6 6 0 1 1 12 0M15 15l5 5',
};

export type Icon = keyof typeof ICONS;

export function createIcon(name: Icon): SVGSVGElement {
  const icon = document.createElementNS(SVG, 'svg');
  icon.setAttribute('viewBox', '0 0 24 24');
  icon.setAttribute('aria-hidden', 'true');
  const path = document.createElementNS(SVG, 'path');
  path.setAttribute('d', ICONS[name]);
  icon.append(path);
  return icon;
}

export function createButton(className: string, label: string, icon: Icon): HTMLButtonElement {
  const button = create('button', className, createIcon(icon));
  button.type = 'button';
  nameButton(button, label);
  return button;
}

export function nameButton(button: HTMLButtonElement, label: string): void {
  button.setAttribute('aria-label', label);
  button.title = label;
}
