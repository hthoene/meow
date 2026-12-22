import type { ColorMode } from '../protocol.ts';

export interface Preset {
  label: string;
  color: string;
}

const ON_DARK: Preset[] = [
  { label: 'Bordeaux', color: '#f3a5b5' },
  { label: 'Copper', color: '#f0b184' },
  { label: 'Moss', color: '#a9cf97' },
  { label: 'Lagoon', color: '#86d3cb' },
  { label: 'Iris', color: '#b4b5f7' },
  { label: 'Orchid', color: '#dda9ea' },
];

const ON_LIGHT: Preset[] = [
  { label: 'Bordeaux', color: '#8e3044' },
  { label: 'Copper', color: '#8a4a1c' },
  { label: 'Moss', color: '#3d6330' },
  { label: 'Lagoon', color: '#12665f' },
  { label: 'Iris', color: '#4a4aa8' },
  { label: 'Orchid', color: '#7d3a8f' },
];

/** Accent colours that stay readable in the mode. */
export function accentPresets(mode: ColorMode): Preset[] {
  return mode === 'light' ? ON_LIGHT : ON_DARK;
}
