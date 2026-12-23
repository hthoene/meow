import { texts } from '../language.ts';
import type { Platform } from '../protocol.ts';

/** A combination with Ctrl, or Command on macOS. */
export interface Shortcut {
  key: string;
  shift?: boolean;
  /** The key on macOS, if Chromium uses another one there. */
  macKey?: string;
}

/** Writes a combination as menus of the system do. */
export function describeShortcut({ key, shift, macKey }: Shortcut, platform: Platform): string {
  if (platform === 'macOs') return `${shift ? '⇧' : ''}⌘${macKey ?? key}`;
  const { control, shift: shiftKey, delete: deleteKey } = texts().keys;
  const name = key === 'Delete' ? deleteKey : key;
  return [control, ...(shift ? [shiftKey] : []), name].join('+');
}
