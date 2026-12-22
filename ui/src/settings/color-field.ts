import { connectPopover } from '@slop2gether/theme/components/popover.mjs';

import { byId } from '../dom.ts';
import { COLOR_ERROR } from '../strings.ts';
import { fromChannels, parseColor, toChannels } from './color.ts';
import type { Preset } from './palette.ts';

export interface ColorFieldOptions {
  name: string;
  label: string;
  description: string;
  onChange: (color: string) => void;
}

/** The ColorField of the theme inside a SettingRow. Its markup is a template in the page. */
export class ColorField {
  readonly element: HTMLElement;
  readonly #panel: HTMLElement;
  readonly #palette: HTMLElement;
  readonly #input: HTMLInputElement;
  readonly #error: HTMLElement;
  readonly #swatch: HTMLElement;
  readonly #sliders: HTMLInputElement[];
  readonly #onChange: (color: string) => void;
  #color = '';

  constructor({ name, label, description, onChange }: ColorFieldOptions) {
    const { content: template } = byId('color-field', HTMLTemplateElement);
    const content = document.importNode(template, true);
    const find = <T extends Element>(selector: string, type: new () => T): T => {
      const element = content.querySelector(selector);
      if (!(element instanceof type)) throw new Error(`The template lacks ${selector}`);
      return element;
    };
    this.element = find('.s2g-setting-row', HTMLElement);
    this.#panel = find('.s2g-popover', HTMLElement);
    this.#palette = find('.s2g-color-palette', HTMLElement);
    this.#input = find('.s2g-text-field', HTMLInputElement);
    this.#error = find('[data-part="error"]', HTMLElement);
    this.#swatch = find('.s2g-color-trigger .s2g-color-swatch', HTMLElement);
    this.#sliders = [...this.#panel.querySelectorAll('input')];
    this.#onChange = onChange;

    const title = find('label', HTMLLabelElement);
    const hint = find('[data-part="description"]', HTMLElement);
    const trigger = find('.s2g-color-trigger', HTMLButtonElement);
    title.textContent = label;
    hint.textContent = description;
    this.#input.id = `${name}-value`;
    title.htmlFor = this.#input.id;
    hint.id = `${name}-hint`;
    this.#error.id = `${name}-error`;
    this.#input.setAttribute('aria-describedby', `${hint.id} ${this.#error.id}`);
    trigger.setAttribute('aria-label', `Choose ${label.toLowerCase()} colour`);
    this.#panel.setAttribute('aria-label', `${label} colour`);
    trigger.popoverTargetElement = this.#panel;
    connectPopover(trigger, this.#panel);
    this.#listen();
  }

  /** Shows a colour without reporting it. */
  show(color: string, presets: Preset[]): void {
    this.#showPresets(presets);
    this.#display(color);
    this.#input.value = color;
    this.#showError(false);
  }

  #listen(): void {
    this.#panel.addEventListener('input', () => {
      this.#choose(fromChannels(this.#sliders.map((slider) => slider.valueAsNumber)));
    });
    this.#input.addEventListener('input', () => {
      const color = /^#.{6}$/.test(this.#input.value) ? parseColor(this.#input.value) : null;
      this.#showError(!/^(#[0-9a-f]{0,6})?$/i.test(this.#input.value));
      if (color) this.#report(color);
    });
    const finish = () => {
      const color = parseColor(this.#input.value);
      this.#showError(!color);
      if (color && color !== this.#color) this.#choose(color);
    };
    this.#input.addEventListener('blur', finish);
    this.#input.addEventListener('keydown', (event) => {
      if (event.key === 'Enter' && !event.isComposing) finish();
    });
  }

  #choose(color: string): void {
    this.#input.value = color;
    this.#showError(false);
    this.#report(color);
  }

  #report(color: string): void {
    this.#display(color);
    this.#onChange(color);
  }

  #display(color: string): void {
    this.#color = color;
    this.#swatch.style.backgroundColor = color;
    for (const button of this.#palette.querySelectorAll('button')) {
      button.setAttribute('aria-pressed', String(button.value === color));
    }
    const channels = toChannels(color);
    this.#sliders.forEach((slider, index) => {
      const withChannel = (value: number) => fromChannels(channels.with(index, value));
      slider.valueAsNumber = channels[index] ?? 0;
      if (slider.previousElementSibling) slider.previousElementSibling.textContent = slider.value;
      slider.style.setProperty('--s2g-color-start', withChannel(0));
      slider.style.setProperty('--s2g-color-end', withChannel(255));
    });
  }

  #showPresets(presets: Preset[]): void {
    this.#palette.hidden = presets.length === 0;
    this.#palette.replaceChildren(...presets.map((preset) => this.#createPreset(preset)));
  }

  #createPreset({ label, color }: Preset): HTMLButtonElement {
    const button = document.createElement('button');
    const swatch = document.createElement('span');
    const check = document.createElement('span');
    button.type = 'button';
    button.className = 's2g-button';
    button.value = color;
    swatch.className = 's2g-color-swatch';
    swatch.style.backgroundColor = color;
    check.setAttribute('aria-hidden', 'true');
    check.textContent = '✓';
    button.append(swatch, label, check);
    button.addEventListener('click', () => {
      this.#choose(color);
    });
    return button;
  }

  #showError(invalid: boolean): void {
    this.#input.setAttribute('aria-invalid', String(invalid));
    this.#error.textContent = invalid ? COLOR_ERROR : '';
  }
}
