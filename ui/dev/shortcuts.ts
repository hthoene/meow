/** Plays the shortcuts. The page gets its own keys here, because no browser stands in front of it. */
import type {
  BrowserAction,
  Shortcut,
  ShortcutGroup,
  ShortcutOwner,
  ShortcutProblem,
  UiCommand,
  UiEvent,
} from '../src/protocol.ts';

const TABS: Partial<Record<BrowserAction, string>> = {
  newTab: 'Mod+T',
  closeTab: 'Mod+W Mod+F4',
  reopenTab: 'Mod+Shift+T',
  nextTab: 'Mod+Tab Mod+PageDown',
  newWindow: 'Mod+N',
  privateWindow: 'Mod+Shift+N',
};
const PAGE: Partial<Record<BrowserAction, string>> = {
  addressBar: 'Mod+L Alt+D F6',
  back: 'Alt+Left',
  reload: 'Mod+R F5',
  reloadCompletely: 'Mod+Shift+R Mod+F5 Shift+F5',
  findOnPage: 'Mod+F',
  zoomIn: 'Mod+Plus',
  print: 'Mod+P',
  fullScreen: 'F11',
};
const MEOW: Partial<Record<BrowserAction, string>> = {
  history: 'Mod+H',
  downloads: 'Mod+J',
  bookmarkBar: 'Mod+Shift+B',
  profileMenu: 'Mod+Shift+M',
  clearBrowsingData: 'Mod+Shift+Delete',
};
const RESERVED = ['Mod+C', 'Mod+V', 'Mod+X', 'Mod+A', 'Mod+Z'];
const MODIFIER_KEYS = ['Control', 'Shift', 'Alt', 'Meta', 'AltGraph'];

export class Shortcuts {
  groups: ShortcutGroup[] = createGroups();
  readonly #broadcast: (event: UiEvent) => void;
  #recorded: ShortcutOwner | null = null;

  constructor(broadcast: (event: UiEvent) => void) {
    this.#broadcast = broadcast;
  }

  listen(page: Window): void {
    page.addEventListener('keydown', (event) => {
      const owner = this.#recorded;
      const isFree = ['Tab', 'Enter', 'Escape'].includes(event.key) && !event.ctrlKey;
      if (!owner || isFree || MODIFIER_KEYS.includes(event.key)) return;
      event.preventDefault();
      const keys = describe(event);
      this.#broadcast({ type: 'shortcutPressed', keys, problem: this.#problem(keys, owner) });
    });
  }

  run(command: UiCommand): void {
    if (command.type !== 'shortcuts') return;
    const { command: order } = command;
    if (order.type === 'record') {
      this.#recorded = order.owner;
      return;
    }
    const usual = createGroups().flatMap(({ shortcuts }) => shortcuts);
    const change = (shortcut: Shortcut): Shortcut => {
      if (order.type === 'resetAll') return find(usual, shortcut.owner) ?? shortcut;
      if (!isSame(shortcut.owner, order.owner)) return shortcut;
      if (order.type === 'assign') return { ...shortcut, keys: [order.keys], changed: true };
      return find(usual, shortcut.owner) ?? shortcut;
    };
    this.groups = this.groups.map(({ topic, shortcuts }) => {
      return { topic, shortcuts: shortcuts.map(change) };
    });
    this.#broadcast({ type: 'shortcutsChanged', groups: this.groups });
  }

  #problem(keys: string, owner: ShortcutOwner): ShortcutProblem | null {
    if (RESERVED.includes(keys)) return { type: 'reserved' };
    if (!/Mod|Alt|F\d/.test(keys)) return { type: 'needsModifier' };
    const all = this.groups.flatMap(({ shortcuts }) => shortcuts);
    const other = all.find((shortcut) => shortcut.keys.includes(keys));
    return other && !isSame(other.owner, owner) ? { type: 'taken', by: other.owner } : null;
  }
}

function createGroups(): ShortcutGroup[] {
  return [
    { topic: { type: 'tabs' }, shortcuts: createList(TABS) },
    { topic: { type: 'page' }, shortcuts: createList(PAGE) },
    { topic: { type: 'meow' }, shortcuts: createList(MEOW) },
    {
      topic: { type: 'module', name: 'Sample module' },
      shortcuts: [
        {
          owner: { type: 'module', module: 'sample', command: 'press' },
          title: 'Press the sample button',
          keys: [],
          changed: false,
          problem: { type: 'taken', by: { type: 'browser', action: 'print' } },
        },
      ],
    },
  ];
}

function createList(all: Partial<Record<BrowserAction, string>>): Shortcut[] {
  return Object.entries(all).map(([action, keys]) => {
    const owner: ShortcutOwner = { type: 'browser', action: action as BrowserAction };
    return { owner, title: null, keys: keys.split(' '), changed: false, problem: null };
  });
}

function find(shortcuts: Shortcut[], owner: ShortcutOwner): Shortcut | undefined {
  return shortcuts.find((shortcut) => isSame(shortcut.owner, owner));
}

function isSame(one: ShortcutOwner, other: ShortcutOwner): boolean {
  return JSON.stringify(one) === JSON.stringify(other);
}

function describe({ key, ctrlKey, altKey, shiftKey }: KeyboardEvent): string {
  const modifiers = [ctrlKey ? 'Mod' : '', altKey ? 'Alt' : '', shiftKey ? 'Shift' : ''];
  const name = key.length === 1 ? key.toUpperCase() : key.replace('Arrow', '');
  return [...modifiers.filter(Boolean), name].join('+');
}
