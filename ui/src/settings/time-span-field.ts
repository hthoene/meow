import { connectSelect } from '@slop2gether/theme/components/select.mjs';

import { texts } from '../language.ts';
import type { TimeUnit, TimeUnitLimits } from '../protocol.ts';
import { NumberField } from './number-field.ts';

interface TimeSpanFieldOptions {
  /** The ID of the input. */
  id: string;
  title: string;
  units: TimeUnitLimits[];
  onChange: (value: string) => void;
}

/** A number with a choice of its unit. The value is a text such as `30m`. */
export class TimeSpanField {
  readonly input: HTMLInputElement;
  readonly element: HTMLElement;
  readonly #number: NumberField;
  readonly #unit = document.createElement('select');
  readonly #picker: ReturnType<typeof connectSelect>;
  readonly #units: TimeUnitLimits[];

  constructor({ id, title, units, onChange }: TimeSpanFieldOptions) {
    this.#units = units;
    const report = (): void => {
      this.#nameUnits();
      onChange(`${String(this.#number.value)}${this.#unit.value}`);
    };
    this.#number = new NumberField({ id, min: 0, max: 0, onChange: report });
    this.#number.describe(title);
    this.input = this.#number.input;
    this.element = this.#number.element;
    this.#unit.className = 's2g-select';
    this.#unit.id = `${id}-unit`;
    this.#unit.setAttribute('aria-label', texts().unitOf(title));
    this.#unit.append(...units.map(({ unit }) => new Option('', unit)));
    this.#unit.addEventListener('change', () => {
      this.#limit();
      report();
    });
    this.input.after(this.#unit);
    this.#picker = connectSelect(this.#unit);
  }

  show(value: string): void {
    this.#unit.value = value.slice(-1);
    this.#limit();
    this.#number.show(Number.parseInt(value, 10));
    this.#nameUnits();
  }

  #limit(): void {
    const limits = this.#units.find(({ unit }) => unit === this.#unit.value);
    if (limits) this.#number.limit(limits.min, limits.max);
  }

  #nameUnits(): void {
    for (const option of this.#unit.options) {
      option.textContent = texts().timeUnits[option.value as TimeUnit](this.#number.value);
    }
    this.#picker.update();
  }
}
