import type { Colors, Tab } from './protocol.ts';

export const RELOAD_LABEL = 'Reload';
export const STOP_LABEL = 'Stop loading';
export const MAXIMIZE_LABEL = 'Maximize';
export const RESTORE_LABEL = 'Restore';
export const COLOR_ERROR = 'Use # followed by three or six digits (0–9, A–F).';
export const CONTRAST_WARNING =
  'Text and background are close to each other. Choose colours further apart to keep it readable.';

export const COLOR_TEXTS: Record<keyof Colors, { label: string; description: string }> = {
  accent: { label: 'Accent', description: 'Selected items, focus and loading' },
  background: { label: 'Background', description: 'Bars and pages of Meow' },
  text: { label: 'Text', description: 'Titles, addresses and icons' },
};

/** The name shown for a tab. */
export function tabTitle(tab: Tab): string {
  return tab.title || tab.url || 'New tab';
}

export function closeTabLabel(title: string): string {
  return `Close ${title}`;
}
