import { describeAddOnAccess } from '../add-on-access.ts';
import { byId, setText } from '../dom.ts';
import type { SendCommand } from '../host.ts';
import { texts } from '../language.ts';
import type { AddOn, ModuleSettings } from '../protocol.ts';
import { ModuleSection } from './module-section.ts';
import { createDescription, Question } from './question.ts';
import { createBox, createSwitch } from './row.ts';

interface Row {
  element: HTMLElement;
  show: (addOn: AddOn) => void;
  /** Opens and closes the settings. Hidden while the add-on has none. */
  disclosure: HTMLButtonElement;
  settings: ModuleSection | null;
}

/** The add-ons for Meow itself, each with its settings. */
export class AddOnSection {
  readonly #send: SendCommand;
  readonly #list = byId('add-ons', HTMLElement);
  readonly #empty = byId('no-add-ons', HTMLElement);
  readonly #question = new Question({ name: 'remove-add-on', accept: 'destructive' });
  readonly #rows = new Map<string, Row>();
  #addOns: AddOn[] = [];
  #settings: ModuleSettings[] = [];

  constructor(send: SendCommand) {
    this.#send = send;
  }

  show(addOns: AddOn[]): void {
    this.#addOns = addOns;
    this.#empty.hidden = addOns.length > 0;
    for (const [id, row] of this.#rows) {
      if (addOns.some((addOn) => addOn.id === id)) continue;
      row.element.remove();
      this.#rows.delete(id);
    }
    addOns.forEach((addOn, index) => {
      const row = this.#rows.get(addOn.id) ?? this.#createRow(addOn);
      this.#rows.set(addOn.id, row);
      row.show(addOn);
      const place = this.#list.children[index];
      if (place !== row.element) this.#list.insertBefore(row.element, place ?? null);
    });
    this.#showSettings();
  }

  /** Shows the settings of all add-ons that run and have some. */
  showSettings(settings: ModuleSettings[]): void {
    this.#settings = settings;
    this.#showSettings();
  }

  /** Writes the texts again after the language changed. */
  translate(): void {
    this.#list.replaceChildren();
    this.#rows.clear();
    this.show(this.#addOns);
  }

  #showSettings(): void {
    for (const [id, row] of this.#rows) {
      const settings = this.#settings.find((module) => module.id === id);
      row.disclosure.hidden = !settings;
      if (!settings) {
        row.settings?.element.remove();
        row.settings = null;
        row.disclosure.ariaExpanded = 'false';
      } else if (row.settings) {
        row.settings.show(settings);
      } else {
        row.settings = new ModuleSection(settings, this.#send);
        row.settings.element.hidden = true;
        row.element.append(row.settings.element);
      }
    }
  }

  #createRow({ id, name }: AddOn): Row {
    const { settings, addOnSettings, startAgain, startAddOnAgain, remove, removeExtension } =
      texts();
    const title = document.createElement('label');
    title.className = 'meow-row-label';
    title.htmlFor = `add-on-${id}`;
    const version = document.createElement('span');
    version.className = 'meow-add-on-version';
    const description = createBox('s2g-form-field-hint');
    const access = createBox('s2g-form-field-hint');
    access.id = `${title.htmlFor}-access`;
    const error = createBox('s2g-form-field-error');
    error.dataset['part'] = 'error';
    error.setAttribute('aria-live', 'polite');

    const input = createSwitch();
    input.id = title.htmlFor;
    input.setAttribute('aria-describedby', access.id);
    input.addEventListener('change', () => {
      this.#send({ type: 'setAddOnEnabled', id, enabled: input.checked });
    });
    const disclosure = createButton(settings, addOnSettings(name), () => {
      const section = this.#rows.get(id)?.settings?.element;
      if (!section) return;
      section.hidden = !section.hidden;
      disclosure.ariaExpanded = String(!section.hidden);
    });
    disclosure.ariaExpanded = 'false';
    const restart = createButton(startAgain, startAddOnAgain(name), () => {
      this.#send({ type: 'restartAddOn', id });
    });
    const removal = createButton(remove, removeExtension(name), () => {
      this.#askToRemove(id, name);
    });
    const row = createBox(
      's2g-setting-row',
      createBox('s2g-setting-row-text', title, description, access, error),
      createBox(
        's2g-setting-row-control meow-row-actions meow-add-on-actions',
        restart,
        disclosure,
        removal,
        input,
      ),
    );
    const show = (addOn: AddOn): void => {
      title.replaceChildren(addOn.name, ' ', version);
      setText(version, addOn.version);
      setText(description, addOn.description);
      setText(access, addOn.state === 'unusable' ? '' : describeAddOnAccess(addOn.access));
      setText(error, describeState(addOn));
      input.checked = addOn.state !== 'off';
      input.disabled = addOn.state === 'unusable';
      restart.hidden = addOn.state !== 'failed';
    };
    const element = createBox('meow-add-on', createBox('meow-rows', row));
    return { element, show, disclosure, settings: null };
  }

  #askToRemove(id: string, name: string): void {
    const { removeAddOnQuestion, removeAddOnLoss, remove } = texts();
    this.#question.ask({
      title: removeAddOnQuestion(name),
      content: [createDescription(removeAddOnLoss)],
      accept: remove,
      onAccept: () => {
        this.#send({ type: 'removeAddOn', id });
      },
    });
  }
}

function describeState({ state }: AddOn): string {
  if (state === 'failed') return texts().addOnFailed;
  return state === 'unusable' ? texts().addOnUnusable : '';
}

function createButton(text: string, label: string, press: () => void): HTMLButtonElement {
  const button = document.createElement('button');
  button.type = 'button';
  button.className = 's2g-button';
  button.textContent = text;
  button.setAttribute('aria-label', label);
  button.addEventListener('click', press);
  return button;
}
