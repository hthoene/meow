import type { Appearance, Colors } from './protocol.ts';

/** The theme token each configurable colour replaces. */
export const COLOR_TOKENS = {
  accent: '--s2g-accent',
  background: '--s2g-page',
  text: '--s2g-text',
} as const satisfies Record<keyof Colors, string>;

export type ColorName = keyof typeof COLOR_TOKENS;

export const COLOR_NAMES = Object.keys(COLOR_TOKENS) as ColorName[];

/** Pitch black is always real black, so its background cannot be changed. */
export function isConfigurable(appearance: Appearance, name: ColorName): boolean {
  return appearance.mode !== 'pitchBlack' || name !== 'background';
}

/** Applies mode and colours to the page. `styles/appearance.css` derives the rest from them. */
export function applyAppearance(appearance: Appearance): void {
  const root = document.documentElement;
  root.dataset['s2gTheme'] = appearance.mode === 'light' ? 'daylight' : 'keynote';
  root.dataset['mode'] = appearance.mode;
  const colors = appearance[appearance.mode];
  for (const name of COLOR_NAMES) {
    const color = isConfigurable(appearance, name) ? colors[name] : null;
    root.toggleAttribute(`data-custom-${name}`, color !== null);
    if (color === null) root.style.removeProperty(COLOR_TOKENS[name]);
    else root.style.setProperty(COLOR_TOKENS[name], color);
  }
}
