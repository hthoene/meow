import type { Texts } from '../languages/en.ts';
import type { ColorMode } from '../protocol.ts';

export interface Preset {
  name: keyof Texts['presets'];
  color: string;
}

const ON_DARK: Preset[] = [
  { name: 'bordeaux', color: '#f3a5b5' },
  { name: 'copper', color: '#f0b184' },
  { name: 'moss', color: '#a9cf97' },
  { name: 'lagoon', color: '#86d3cb' },
  { name: 'iris', color: '#b4b5f7' },
  { name: 'orchid', color: '#dda9ea' },
];

const ON_LIGHT: Preset[] = [
  { name: 'bordeaux', color: '#8e3044' },
  { name: 'copper', color: '#8a4a1c' },
  { name: 'moss', color: '#3d6330' },
  { name: 'lagoon', color: '#12665f' },
  { name: 'iris', color: '#4a4aa8' },
  { name: 'orchid', color: '#7d3a8f' },
];

/** Accent colours that stay readable in the mode. */
export function accentPresets(mode: ColorMode): Preset[] {
  return mode === 'light' ? ON_LIGHT : ON_DARK;
}
