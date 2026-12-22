import { texts } from '../language.ts';
import type { ModuleSetting, SettingControl, SettingValue } from '../protocol.ts';
import { ColorField } from './color-field.ts';
import { createBox, createSwitch } from './row.ts';

/** The row of a setting that a module declares. */
export interface SettingRow {
  readonly element: HTMLElement;
  /** Shows a value without reporting it. */
  readonly show: (value: SettingValue) => void;
}

/** The control of a setting without the texts beside it. */
interface Control {
  /** What the title and the description of the setting belong to. */
  readonly target: HTMLElement;
  readonly element: HTMLElement;
  readonly show: (value: SettingValue) => void;
}

type Report = (value: SettingValue) => void;

/** Creates the row for a setting. The ID has to be unique in the page. */
export function createSettingRow(setting: ModuleSetting, id: string, report: Report): SettingRow {
  if (setting.control.type === 'color') return createColorRow(setting, id, report);
  const control = createControl(setting, setting.control, id, report);
  const isGroup = setting.control.type === 'choice';
  const title = document.createElement(isGroup ? 'div' : 'label');
  const hint = document.createElement('div');
  title.id = `${id}-title`;
  title.className = 'meow-row-label';
  title.textContent = setting.title;
  hint.id = `${id}-hint`;
  hint.className = 's2g-form-field-hint';
  hint.textContent = setting.description;
  if (title instanceof HTMLLabelElement) title.htmlFor = id;
  control.target.id = id;
  control.target.setAttribute('aria-labelledby', title.id);
  control.target.setAttribute('aria-describedby', hint.id);

  const element = createBox(
    's2g-setting-row',
    createBox('s2g-setting-row-text', title, hint),
    createBox('s2g-setting-row-control', control.element),
  );
  element.classList.toggle('meow-wide-row', setting.control.type === 'list');
  return { element, show: control.show };
}

function createControl(
  setting: ModuleSetting,
  control: Exclude<SettingControl, { type: 'color' }>,
  id: string,
  report: Report,
): Control {
  switch (control.type) {
    case 'toggle':
      return createToggle(report);
    case 'integer':
      return createNumberField(control, setting.title, id, report);
    case 'text':
      return createTextField(report);
    case 'choice':
      return createChoice(control, id, report);
    case 'list':
      return createList(report);
  }
}

function createColorRow(setting: ModuleSetting, id: string, report: Report): SettingRow {
  const field = new ColorField({ name: id, onChange: report });
  field.describe({
    label: setting.title,
    description: setting.description,
    choose: texts().chooseColor(setting.title),
    picker: setting.title,
  });
  return {
    element: field.element,
    show: (value) => {
      if (!field.element.contains(document.activeElement)) field.show(String(value), []);
    },
  };
}

function createToggle(report: Report): Control {
  const input = createSwitch();
  input.addEventListener('change', () => {
    report(input.checked);
  });
  return {
    target: input,
    element: input,
    show: (value) => {
      input.checked = value === true;
    },
  };
}

function createTextField(report: Report): Control {
  const input = createInput('text', 's2g-text-field');
  input.addEventListener('change', () => {
    report(input.value);
  });
  return { target: input, element: input, show: showUnlessEdited(input) };
}

/** Several texts, one in each line. */
function createList(report: Report): Control {
  const area = document.createElement('textarea');
  area.className = 's2g-textarea';
  area.dataset['autoGrow'] = 'true';
  area.rows = 1;
  area.spellcheck = false;
  area.placeholder = texts().oneEntryPerLine;
  area.addEventListener('change', () => {
    const lines = area.value.split('\n').map((line) => line.trim());
    report(lines.filter((line) => line !== ''));
  });
  return { target: area, element: area, show: showUnlessEdited(area) };
}

function createChoice(
  { options }: Extract<SettingControl, { type: 'choice' }>,
  id: string,
  report: Report,
): Control {
  const inputs = options.map(({ value }) => {
    const input = createInput('radio');
    input.name = id;
    input.value = value;
    input.addEventListener('change', () => {
      report(value);
    });
    return input;
  });
  const labels = inputs.map((input, index) => {
    const label = document.createElement('label');
    label.append(input, options[index]?.title ?? '');
    return label;
  });
  const element = createBox('s2g-segmented-control meow-fitted-segments', ...labels);
  element.role = 'radiogroup';
  return {
    target: element,
    element,
    show: (value) => {
      for (const input of inputs) input.checked = input.value === value;
    },
  };
}

function createNumberField(
  { min, max }: Extract<SettingControl, { type: 'integer' }>,
  title: string,
  id: string,
  report: Report,
): Control {
  const input = createInput('number', 's2g-text-field');
  input.min = String(min);
  input.max = String(max);
  input.required = true;
  let shown = min;
  const display = (value: number) => {
    shown = value;
    input.valueAsNumber = value;
    less.setAttribute('aria-disabled', String(value <= min));
    more.setAttribute('aria-disabled', String(value >= max));
  };
  const change = (value: number) => {
    const next = Number.isNaN(value) ? shown : Math.min(Math.max(Math.round(value), min), max);
    const isNew = next !== shown;
    display(next);
    if (isNew) report(next);
  };
  const createStep = (label: string, icon: string, step: number) => {
    const button = document.createElement('button');
    button.type = 'button';
    button.className = 's2g-button';
    button.textContent = icon;
    button.setAttribute('aria-label', label);
    button.setAttribute('aria-controls', id);
    button.addEventListener('click', () => {
      change(shown + step);
    });
    return button;
  };
  const less = createStep(texts().decrease(title), '−', -1);
  const more = createStep(texts().increase(title), '+', 1);
  input.addEventListener('change', () => {
    change(input.valueAsNumber);
  });
  return {
    target: input,
    element: createBox('s2g-number-field', input, createBox('', less, more)),
    show: (value) => {
      if (document.activeElement !== input) display(Number(value));
    },
  };
}

/** Keeps what someone is typing, which is reported once they are done. */
function showUnlessEdited(field: HTMLInputElement | HTMLTextAreaElement): Control['show'] {
  return (value) => {
    if (document.activeElement === field) return;
    field.value = Array.isArray(value) ? value.join('\n') : String(value);
  };
}

function createInput(type: string, className = ''): HTMLInputElement {
  const input = document.createElement('input');
  input.type = type;
  input.className = className;
  return input;
}
