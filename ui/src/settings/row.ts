import { setTextName } from '../language.ts';
import type { Texts } from '../languages/en.ts';

/** The names of settings, whose explanation is the text with `Hint` at the end. */
export type SettingName = {
  [Name in keyof Texts]: `${Name}Hint` extends keyof Texts ? Name : never;
}[keyof Texts];

type TextName = { [Name in keyof Texts]: Texts[Name] extends string ? Name : never }[keyof Texts];

/**
 * Creates a SettingRow of the theme. The control gets its name and explanation from the texts. It can be
 * part of a larger element.
 */
export function createRow(
  name: SettingName,
  control: HTMLElement,
  element: HTMLElement = control,
): HTMLElement {
  const title = document.createElement(control instanceof HTMLDivElement ? 'div' : 'label');
  const hint = createBox('s2g-form-field-hint');
  title.id = `${name}-title`;
  title.className = 'meow-row-label';
  title.dataset['text'] = name;
  hint.id = `${name}-hint`;
  hint.dataset['text'] = `${name}Hint`;
  control.id = name;
  control.setAttribute('aria-labelledby', title.id);
  control.setAttribute('aria-describedby', hint.id);
  if (title instanceof HTMLLabelElement) title.htmlFor = name;
  return createBox(
    's2g-setting-row',
    createBox('s2g-setting-row-text', title, hint),
    createBox('s2g-setting-row-control', element),
  );
}

export function createSwitch(): HTMLInputElement {
  const input = document.createElement('input');
  input.type = 'checkbox';
  input.role = 'switch';
  input.className = 's2g-switch';
  return input;
}

export function createButton(type: 'button' | 'submit'): HTMLButtonElement {
  const button = document.createElement('button');
  button.type = type;
  button.className = 's2g-button';
  return button;
}

/** A checkbox with its text and an explanation, whose IDs start with `id`. */
export function createCheckbox(id: string, text: TextName) {
  const input = document.createElement('input');
  const element = document.createElement('label');
  const title = document.createElement('div');
  const hint = createBox('s2g-form-field-hint');
  input.type = 'checkbox';
  input.className = 's2g-checkbox';
  hint.id = `${id}-hint`;
  title.id = `${id}-title`;
  title.dataset['text'] = text;
  input.setAttribute('aria-labelledby', title.id);
  input.setAttribute('aria-describedby', hint.id);
  element.className = 's2g-choice';
  element.append(input, createBox('meow-choice-text', title, hint));
  return { element, input, hint };
}

/** The radio buttons of a `Choice` with this name. */
export function createSegments(name: string, options: Record<string, TextName>): HTMLElement {
  const segments = Object.entries(options).map(([value, text]) => {
    const input = document.createElement('input');
    const label = document.createElement('label');
    const title = document.createElement('span');
    input.type = 'radio';
    input.name = name;
    input.value = value;
    title.dataset['text'] = text;
    label.append(input, title);
    return label;
  });
  const element = createBox('s2g-segmented-control meow-fitted-segments', ...segments);
  element.role = 'radiogroup';
  return element;
}

export function createBox(className: string, ...children: HTMLElement[]): HTMLElement {
  const box = document.createElement('div');
  box.className = className;
  box.append(...children);
  return box;
}

/** The title of a category, whose text has the name of its section. */
export function createTitle(name: 'shortcuts' | 'system' | 'websites'): HTMLElement {
  const title = createText('h2', 'heading', '');
  title.id = `${name}-title`;
  setTextName(title, name);
  return title;
}

/** Text in one of the styles of the theme's Typography. */
export function createText(tag: string, variant: string, text: string): HTMLElement {
  const element = document.createElement(tag);
  element.className = 's2g-typography';
  element.dataset['variant'] = variant;
  element.textContent = text;
  return element;
}
