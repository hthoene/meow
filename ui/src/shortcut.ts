import { texts } from './language.ts';
import type { BrowserAction, Platform, ShortcutGroup } from './protocol.ts';

/** Keys with the same sign on every keyboard. */
const SIGNS: Partial<Record<string, string>> = {
  Comma: ',',
  Down: '↓',
  Left: '←',
  Minus: '-',
  Period: '.',
  Plus: '+',
  Right: '→',
  Slash: '/',
  Up: '↑',
};
/** What macOS shows instead of names, with the modifiers in its order. */
const MAC_MODIFIERS: Record<string, string> = { Ctrl: '⌃', Alt: '⌥', Shift: '⇧', Mod: '⌘' };
const MAC_KEYS: Partial<Record<string, string>> = {
  Backspace: '⌫',
  Delete: '⌦',
  End: '↘',
  Enter: '↩',
  Escape: '⎋',
  Home: '↖',
  PageDown: '⇟',
  PageUp: '⇞',
  Tab: '⇥',
};

/** The names of the keys of a combination such as `Mod+Shift+T`, as they stand on the keyboard. */
export function keyNames(combination: string, platform: Platform): string[] {
  const keys = combination.split('+');
  const names: Partial<Record<string, string>> = texts().keys;
  if (platform !== 'macOs') return keys.map((key) => SIGNS[key] ?? names[key] ?? key);
  const key = keys.at(-1) ?? '';
  const modifiers = Object.entries(MAC_MODIFIERS).filter(([name]) => keys.includes(name));
  return [...modifiers.map(([, sign]) => sign), MAC_KEYS[key] ?? SIGNS[key] ?? names[key] ?? key];
}

/** Writes a combination as menus of the system do. */
export function describeKeys(combination: string, platform: Platform, plus = '+'): string {
  return keyNames(combination, platform).join(platform === 'macOs' ? '' : plus);
}

/** The combination that menus and hints show, or `null` if there is none. */
export function keysOf(groups: ShortcutGroup[], action: BrowserAction): string | null {
  const all = groups.flatMap(({ shortcuts }) => shortcuts);
  const shortcut = all.find(({ owner }) => owner.type === 'browser' && owner.action === action);
  return shortcut?.keys[0] ?? null;
}
