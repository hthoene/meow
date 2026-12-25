import { texts } from '../language.ts';
import { createBox } from './row.ts';

interface NumberFieldOptions {
  /** The ID of the input. */
  id: string;
  min: number;
  max: number;
  /** How much the buttons change the number. */
  step?: number;
  unit?: string;
  onChange: (value: number) => void;
}

/** The NumberField of the theme. */
export class NumberField {
  readonly input = document.createElement('input');
  readonly element: HTMLElement;
  readonly #unit = document.createElement('span');
  readonly #less: HTMLButtonElement;
  readonly #more: HTMLButtonElement;
  readonly #options: NumberFieldOptions;
  #shown: number;

  constructor(options: NumberFieldOptions) {
    const { id, min, max, step = 1, unit } = options;
    this.#options = options;
    this.#shown = min;
    this.input.type = 'number';
    this.input.className = 's2g-text-field';
    this.input.id = id;
    this.input.min = String(min);
    this.input.max = String(max);
    this.input.required = true;
    this.input.addEventListener('change', () => {
      this.#change(this.input.valueAsNumber);
    });
    this.#less = this.#createStep('−', -step);
    this.#more = this.#createStep('+', step);
    let field: HTMLElement = this.input;
    if (unit !== undefined) {
      this.#unit.textContent = unit;
      field = createBox('s2g-affix-field', this.input, this.#unit);
    }
    this.element = createBox('s2g-number-field', field, createBox('', this.#less, this.#more));
  }

  /** Names the buttons, and the unit if it is a word. */
  describe(title: string, unit?: string): void {
    if (unit !== undefined) this.#unit.textContent = unit;
    this.#less.setAttribute('aria-label', texts().decrease(title));
    this.#more.setAttribute('aria-label', texts().increase(title));
  }

  /** Changes the limits. A number outside of them moves to the closest one, without a report. */
  limit(min: number, max: number): void {
    this.#options.min = min;
    this.#options.max = max;
    this.input.min = String(min);
    this.input.max = String(max);
    this.show(Math.min(Math.max(this.#shown, min), max));
  }

  get value(): number {
    return this.#shown;
  }

  /** Shows a value without reporting it, unless someone is typing one. */
  show(value: number): void {
    if (document.activeElement !== this.input) this.#display(value);
  }

  #display(value: number): void {
    this.#shown = value;
    this.input.valueAsNumber = value;
    this.#less.setAttribute('aria-disabled', String(value <= this.#options.min));
    this.#more.setAttribute('aria-disabled', String(value >= this.#options.max));
  }

  #change(value: number): void {
    const { min, max, onChange } = this.#options;
    const next = Number.isNaN(value)
      ? this.#shown
      : Math.min(Math.max(Math.round(value), min), max);
    const isNew = next !== this.#shown;
    this.#display(next);
    if (isNew) onChange(next);
  }

  #createStep(icon: string, step: number): HTMLButtonElement {
    const button = document.createElement('button');
    button.type = 'button';
    button.className = 's2g-button';
    button.textContent = icon;
    button.setAttribute('aria-controls', this.#options.id);
    button.addEventListener('click', () => {
      this.#change(this.#shown + step);
    });
    return button;
  }
}
