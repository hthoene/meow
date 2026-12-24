import { byId } from '../dom.ts';
import type { SendCommand } from '../host.ts';
import { applyShortcuts, setTextName, texts } from '../language.ts';
import type {
  Platform,
  Shortcut,
  ShortcutGroup,
  ShortcutOwner,
  ShortcutProblem,
  ShortcutTopic,
  UiEvent,
} from '../protocol.ts';
import { describeKeys, keysOf } from '../shortcut.ts';
import { createBox, createText, createTitle } from './row.ts';
import { ShortcutRecorder } from './shortcut-recorder.ts';
import { createButton, createKeys, createShortcutRow } from './shortcut-row.ts';

/** All shortcuts of the browser and its modules, which the user can change. */
export class ShortcutSection {
  readonly #send: SendCommand;
  readonly #list = createBox('meow-group');
  readonly #resetAll = createButton();
  #platform: Platform = 'windows';
  #groups: ShortcutGroup[] = [];
  /** The row that is changed at the moment. */
  #edited: { id: string; recorder: ShortcutRecorder } | null = null;

  constructor(send: SendCommand) {
    this.#send = send;
    setTextName(this.#resetAll, 'resetShortcuts');
    byId('shortcuts', HTMLElement).append(
      createBox('meow-group-head', createTitle('shortcuts'), this.#resetAll),
      this.#list,
    );
    this.#resetAll.addEventListener('click', () => {
      this.#edited = null;
      send({ type: 'shortcuts', command: { type: 'resetAll' } });
    });
  }

  start(platform: Platform, groups: ShortcutGroup[]): void {
    this.#platform = platform;
    this.#show(groups);
  }

  receive(event: UiEvent): void {
    if (event.type === 'shortcutsChanged') this.#show(event.groups);
    if (event.type === 'shortcutPressed') this.#press(event.keys, event.problem);
  }

  #show(groups: ShortcutGroup[]): void {
    this.#groups = groups;
    applyShortcuts((action) => {
      const keys = keysOf(this.#groups, action);
      return keys && describeKeys(keys, this.#platform, ' + ');
    });
    this.#render();
  }

  /** Writes the texts again after the language changed. */
  translate(): void {
    this.#edited = null;
    this.#render();
  }

  /** Shows the combination that was pressed for the row that is changed. */
  #press(keys: string, problem: ShortcutProblem | null): void {
    const description = describeKeys(keys, this.#platform, ' + ');
    this.#edited?.recorder.show(keys, description, problem && this.#explain(problem));
  }

  #render(): void {
    const focused = document.activeElement?.id;
    this.#list.replaceChildren(...this.#groups.flatMap((group) => this.#createGroup(group)));
    const shortcuts = this.#groups.flatMap((group) => group.shortcuts);
    this.#resetAll.disabled = !shortcuts.some(({ changed }) => changed);
    if (this.#edited) this.#edited.recorder.focus();
    else if (focused) this.#focus(focused);
  }

  /** A row loses the button that resets it, but not the focus. */
  #focus(id: string): void {
    const change = id.replace(/-reset$/, '-change');
    (document.getElementById(id) ?? document.getElementById(change))?.focus();
  }

  #createGroup({ topic, shortcuts }: ShortcutGroup): HTMLElement[] {
    const rows = shortcuts.map((shortcut) => this.#createRow(shortcut));
    return [createText('h3', 'body', topicName(topic)), createBox('meow-rows', ...rows)];
  }

  #createRow(shortcut: Shortcut): HTMLElement {
    const { owner, problem } = shortcut;
    const id = idOf(owner);
    const name = nameOf(shortcut);
    if (this.#edited?.id === id) return this.#createEditor(shortcut, this.#edited.recorder);
    return createShortcutRow(shortcut, {
      id,
      name,
      platform: this.#platform,
      problem: problem && this.#explain(problem),
      change: () => {
        const close = () => {
          this.#edited = null;
          this.#render();
          this.#focus(`${id}-change`);
        };
        const recorder = new ShortcutRecorder(shortcut, name, { send: this.#send, close });
        this.#edited = { id, recorder };
        this.#render();
      },
      reset: () => {
        this.#send({ type: 'shortcuts', command: { type: 'reset', owner } });
      },
    });
  }

  /** The ShortcutEditor of the theme with one command. */
  #createEditor(shortcut: Shortcut, recorder: ShortcutRecorder): HTMLElement {
    const title = document.createElement('strong');
    title.textContent = nameOf(shortcut);
    const keys = createKeys(shortcut.keys[0], this.#platform);
    const group = createBox('', createBox('s2g-shortcut-command', title, keys), recorder.element);
    group.role = 'group';
    group.ariaLabel = nameOf(shortcut);
    return createBox('meow-shortcut-editor s2g-shortcut-editor', group);
  }

  #explain(problem: ShortcutProblem): string {
    const { needsModifier, needsMacModifier, reserved, taken } = texts().shortcutProblems;
    switch (problem.type) {
      case 'needsModifier':
        return this.#platform === 'macOs' ? needsMacModifier : needsModifier;
      case 'reserved':
        return reserved;
      case 'taken': {
        const shortcuts = this.#groups.flatMap((group) => group.shortcuts);
        const other = shortcuts.find(({ owner }) => idOf(owner) === idOf(problem.by));
        return taken(other ? nameOf(other) : '');
      }
    }
  }
}

function topicName(topic: ShortcutTopic): string {
  return topic.type === 'module' ? topic.name : texts().shortcutTopics[topic.type];
}

function nameOf({ owner, title }: Shortcut): string {
  return owner.type === 'browser' ? texts().browserActions[owner.action] : (title ?? '');
}

function idOf(owner: ShortcutOwner): string {
  const parts = owner.type === 'browser' ? [owner.action] : [owner.module, owner.command];
  return ['shortcut', ...parts].join('-');
}
