import { createIcon, setLabel } from '../dom.ts';
import { texts } from '../language.ts';
import type { Platform, Shortcut } from '../protocol.ts';
import { describeKeys, keyNames } from '../shortcut.ts';
import { createBox } from './row.ts';

interface RowOptions {
  /** Unique in the page, as the start of the IDs in the row. */
  id: string;
  name: string;
  platform: Platform;
  /** Why the shortcut has no keys, or cannot get back its usual ones. */
  problem: string | null;
  change: () => void;
  reset: () => void;
}

/** A shortcut with its keys and the buttons to change it. */
export function createShortcutRow(shortcut: Shortcut, options: RowOptions): HTMLElement {
  const { id, name, platform, problem } = options;
  const [keys, ...others] = shortcut.keys;
  const title = createBox('meow-shortcut-name', createSpan('', name));
  if (!keys && problem !== null) title.append(createSpan('meow-shortcut-problem', problem));
  const change = createButton();
  change.id = `${id}-change`;
  change.className = 'meow-shortcut-change';
  setLabel(change, texts().changeShortcut(name));
  change.append(createIcon('edit'));
  change.addEventListener('click', options.change);
  const place = createBox('meow-shortcut-keys', change);
  if (shortcut.changed) place.append(createReset(options, keys ? problem : null));
  if (others.length > 0) {
    const names = others.map((other) => describeKeys(other, platform)).join(', ');
    place.append(createSpan('meow-shortcut-others', texts().otherShortcuts(names)));
  }
  place.append(createKeys(keys, platform));
  return createBox('meow-shortcut', title, place);
}

function createReset({ id, name, reset }: RowOptions, obstacle: string | null): HTMLElement {
  const button = createButton(texts().resetShortcut);
  button.id = `${id}-reset`;
  button.className = 'meow-shortcut-reset';
  button.ariaLabel = texts().resetShortcutLabel(name);
  button.disabled = obstacle !== null;
  button.title = obstacle ?? '';
  button.addEventListener('click', reset);
  return button;
}

/** Creates a KeyboardShortcut of the theme, or a note that there are no keys. */
export function createKeys(keys: string | undefined, platform: Platform): HTMLElement {
  if (!keys) return createSpan('meow-shortcut-others', texts().noShortcut);
  const names = keyNames(keys, platform);
  const spoken = createSpan('s2g-keyboard-shortcut-spoken', names.join(' + '));
  const step = createSpan('s2g-keyboard-shortcut-step', '');
  step.ariaHidden = 'true';
  for (const name of names) {
    const key = document.createElement('kbd');
    const cap = createSpan('', '');
    key.textContent = name;
    cap.append(key);
    step.append(cap);
  }
  const element = document.createElement('kbd');
  element.className = 's2g-keyboard-shortcut';
  element.append(spoken, step);
  return element;
}

export function createButton(text = ''): HTMLButtonElement {
  const button = document.createElement('button');
  button.type = 'button';
  button.className = 's2g-button';
  button.textContent = text;
  return button;
}

function createSpan(className: string, text: string): HTMLElement {
  const span = document.createElement('span');
  span.className = className;
  span.textContent = text;
  return span;
}
