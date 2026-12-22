import { texts } from '../language.ts';
import type { SendCommand } from '../host.ts';
import type { ModuleButtonChoice, ModuleSetting, ModuleSettings, UiCommand } from '../protocol.ts';
import { createBox, createText } from './row.ts';
import { createSettingRow, type SettingRow } from './setting-control.ts';

/** The settings that a module declares, with a button that returns all of them to the defaults. */
export class ModuleSection {
  readonly element = document.createElement('section');
  readonly #send: SendCommand;
  readonly #reset = document.createElement('button');
  #rows = new Map<string, SettingRow>();
  #buttonRows = new Map<string, SettingRow>();
  #module: ModuleSettings;
  /** The module without its values. Only when this changes, the rows are built again. */
  #structure = '';
  /** The values before a reset, as long as it can be taken back. */
  #before: UiCommand[] | null = null;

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
    const on = new Set(module.settings.filter(({ value }) => value === true).map(({ key }) => key));
    for (const { key, value, needs } of module.settings) {
      const row = this.#rows.get(key);
      row?.show(value);
      if (row) row.element.hidden = needs !== null && !on.has(needs);
    }
    for (const { command, shown } of module.buttons) this.#buttonRows.get(command)?.show(shown);
    this.#showReset();
  }

  #build(module: ModuleSettings): void {
    const heading = createHeading(module);
    heading.id = `${module.id}-title`;
    this.element.setAttribute('aria-labelledby', heading.id);
    const text = createBox('', heading);
    // The row of an add-on, right above, describes it already.
    if (module.area !== 'addOn') text.append(createText('p', 'caption', module.description));
    const head = createBox('meow-group-head', text, this.#reset);

    this.#rows = new Map();
    const sections = new Map<string, HTMLElement[]>();
    for (const setting of module.settings) {
      const row = createSettingRow(setting, `${module.id}-${setting.key}`, (value) => {
        this.#change({ type: 'setModuleSetting', module: module.id, key: setting.key, value });
      });
      this.#rows.set(setting.key, row);
      sections.set(setting.section, [...(sections.get(setting.section) ?? []), row.element]);
    }
    this.#buttonRows = new Map(
      module.buttons.map((button) => [button.command, this.#createButtonRow(button)]),
    );
    const buttons = [...this.#buttonRows.values()].map(({ element }) => element);
    if (buttons.length > 0) sections.set('', [...(sections.get('') ?? []), ...buttons]);
    this.element.replaceChildren(head);
    for (const [title, rows] of sections) {
      if (title) this.element.append(createText('h3', 'body', title));
      this.element.append(createBox('meow-rows', ...rows));
    }
  }

  #createButtonRow({ command, title, shown, default: isShown }: ModuleButtonChoice): SettingRow {
    const setting: ModuleSetting = {
      key: command,
      title: texts().buttonInToolbar,
      description: title,
      section: '',
      needs: null,
      control: { type: 'toggle' },
      value: shown,
      default: isShown,
    };
    return createSettingRow(setting, `${this.#module.id}-button-${command}`, (value) => {
      this.#change({
        type: 'showModuleButton',
        module: this.#module.id,
        command,
        shown: value === true,
      });
    });
  }

  #change(command: UiCommand): void {
    this.#before = null;
    this.#send(command);
    this.#showReset();
  }

  /** Own lists can be long, so a reset can be taken back until the next change. */
  #resetOrUndo(): void {
    const module = this.#module.id;
    if (this.#before) {
      for (const command of this.#before) this.#send(command);
      this.#before = null;
    } else {
      const { settings, buttons } = this.#module;
      this.#before = [
        ...settings
          .filter((setting) => !isDefault(setting))
          .map(({ key, value }): UiCommand => ({ type: 'setModuleSetting', module, key, value })),
        ...buttons
          .filter((button) => button.shown !== button.default)
          .map(({ command, shown }): UiCommand => {
            return { type: 'showModuleButton', module, command, shown };
          }),
      ];
      this.#send({ type: 'resetModuleSettings', module });
    }
    this.#showReset();
  }

  #showReset(): void {
    this.#reset.textContent = this.#before ? texts().undoReset : texts().resetSettings;
    const { settings, buttons } = this.#module;
    const isUnchanged =
      settings.every(isDefault) && buttons.every((button) => button.shown === button.default);
    this.#reset.disabled = !this.#before && isUnchanged;
  }
}

function createHeading({ area, name }: ModuleSettings): HTMLElement {
  if (area === 'own') return createText('h2', 'heading', name);
  return createText('h3', 'body', area === 'addOn' ? texts().addOnSettings(name) : name);
}

function describe(module: ModuleSettings): unknown {
  return {
    ...module,
    settings: module.settings.map((setting) => ({ ...setting, value: null })),
    buttons: module.buttons.map((button) => ({ ...button, shown: null })),
  };
}

function isDefault(setting: ModuleSettings['settings'][number]): boolean {
  return JSON.stringify(setting.value) === JSON.stringify(setting.default);
}
