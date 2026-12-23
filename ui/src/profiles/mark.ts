import { setLabel } from '../dom.ts';
import { texts } from '../language.ts';
import type { ProfileEntry, ProfileLook } from '../protocol.ts';
import { EYE_CROSSED, LOCK, SYMBOLS } from './symbols.ts';

const SVG = 'http://www.w3.org/2000/svg';

/** What a profile is called. Without a name of its own, its number tells it apart. */
export function profileName({ id, look }: ProfileEntry): string {
  return look.name === '' ? texts().profileNumber(id) : look.name;
}

/** The first letter of a name, or the number of a profile without one. */
export function profileLetter({ id, look }: ProfileEntry): string {
  const [first] = new Intl.Segmenter().segment(look.name);
  return first ? first.segment.toLocaleUpperCase() : String(id);
}

/** The Avatar of the theme with the symbol or letter of a profile, or a crossed eye for private windows. */
export function createMark(profile: ProfileEntry | null): HTMLElement {
  const mark = document.createElement('span');
  mark.className = 's2g-avatar meow-mark';
  mark.setAttribute('aria-hidden', 'true');
  if (profile === null) {
    mark.append(createDrawing(EYE_CROSSED));
    return mark;
  }
  const { symbol, color } = profile.look;
  mark.append(symbol === null ? profileLetter(profile) : createDrawing(SYMBOLS[symbol]));
  setMarkColor(mark, color);
  return mark;
}

/** Tells that a profile has a password. */
export function createLock(): HTMLElement {
  const lock = document.createElement('span');
  lock.className = 'meow-lock';
  lock.role = 'img';
  setLabel(lock, texts().protectedProfile);
  lock.append(createDrawing(LOCK));
  return lock;
}

export function setMarkColor(mark: HTMLElement, color: ProfileLook['color']): void {
  mark.toggleAttribute('data-colored', color !== null);
  if (color === null) mark.style.removeProperty('--mark-color');
  else mark.style.setProperty('--mark-color', color);
}

export function createDrawing(lines: string): SVGSVGElement {
  const drawing = document.createElementNS(SVG, 'svg');
  const path = document.createElementNS(SVG, 'path');
  drawing.setAttribute('viewBox', '0 0 24 24');
  drawing.setAttribute('aria-hidden', 'true');
  drawing.classList.add('meow-drawing');
  path.setAttribute('d', lines);
  drawing.append(path);
  return drawing;
}
