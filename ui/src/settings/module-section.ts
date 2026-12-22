import { texts } from '../language.ts';
import type { SendCommand } from '../host.ts';
import type { ModuleSettings, SettingValue } from '../protocol.ts';
import { createBox } from './row.ts';
import { createSettingRow, type SettingRow } from './setting-control.ts';

/** The settings that a module declares, with a button that returns all of them to the defaults. */
export class ModuleSection {
  readonly element = document.createElement('section');
  readonly #send: SendCommand;
  readonly #reset = document.createElement('button');
  #rows = new Map<string, SettingRow>();
  #module: ModuleSettings;
  /** The module without its values. Only when this changes, the rows are built again. */
  #structure = '';
  /** The values before a reset, as long as it can be taken back. */
  #before: Map<string, SettingValue> | null = null;

  constructor(module: ModuleSettings, send: SendCommand) {
    this.#module = module;
    this.#send = send;
    this.element.id = `module-${module.id}`;
    this.element.className = 'meow-group';
    this.#reset.type = 'button';
    this.#reset.className = 's2g-button';
    this.#reset.addEventListener('click', () => {
      this.#resetOrUndo();
    });
    this.show(module);
  }

  show(module: ModuleSettings): void {
    this.#module = module;
    const structure = JSON.stringify([texts().languageName, describe(module)]);
    if (structure !== this.#structure) {
      this.#structure = structure;
      this.#build(module);
    }
    for (const { key, value } of module.settings) this.#rows.get(key)?.show(value);
    this.#showReset();
  }

  #build(module: ModuleSettings): void {
    const heading = createText('h2', 'heading', module.name);
    heading.id = `${module.id}-title`;
    this.element.setAttribute('aria-labelledby', heading.id);
    const text = createBox('', heading, createText('p', 'caption', module.description));
    const head = createBox('meow-group-head', text, this.#reset);

    this.#rows = new Map();
    const sections = new Map<string, HTMLElement[]>();
    for (const setting of module.settings) {
      const row = createSettingRow(setting, `${module.id}-${setting.key}`, (value) => {
        this.#change(setting.key, value);
      });
      this.#rows.set(setting.key, row);
      sections.set(setting.section, [...(sections.get(setting.section) ?? []), row.element]);
    }
    this.element.replaceChildren(head);
    for (const [title, rows] of sections) {
      if (title) this.element.append(createText('h3', 'body', title));
      this.element.append(createBox('meow-rows', ...rows));
    }
  }

  #change(key: string, value: SettingValue): void {
    this.#before = null;
    this.#send({ type: 'setModuleSetting', module: this.#module.id, key, value });
    this.#showReset();
  }

  /** Own lists can be long, so a reset can be taken back until the next change. */
  #resetOrUndo(): void {
    const module = this.#module.id;
    if (this.#before) {
      for (const [key, value] of this.#before) {
        this.#send({ type: 'setModuleSetting', module, key, value });
      }
      this.#before = null;
    } else {
      const changed = this.#module.settings.filter((setting) => !isDefault(setting));
      this.#before = new Map(changed.map(({ key, value }) => [key, value]));
      this.#send({ type: 'resetModuleSettings', module });
    }
    this.#showReset();
  }

  #showReset(): void {
    this.#reset.textContent = this.#before ? texts().undoReset : texts().resetSettings;
    this.#reset.disabled = !this.#before && this.#module.settings.every(isDefault);
  }
}

function describe(module: ModuleSettings): unknown {
  return { ...module, settings: module.settings.map((setting) => ({ ...setting, value: null })) };
}

function isDefault(setting: ModuleSettings['settings'][number]): boolean {
  return JSON.stringify(setting.value) === JSON.stringify(setting.default);
}

function createText(tag: string, variant: string, text: string): HTMLElement {
  const element = document.createElement(tag);
  element.className = 's2g-typography';
  element.dataset['variant'] = variant;
  element.textContent = text;
  return element;
}
