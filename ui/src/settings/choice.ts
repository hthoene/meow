/** The SegmentedControl of the theme, whose radio buttons in the page share a name. */
export class Choice<T extends string> {
  readonly #inputs: NodeListOf<HTMLInputElement>;

  constructor(name: string, onChange: (value: T) => void) {
    this.#inputs = document.querySelectorAll(`input[name="${name}"]`);
    for (const input of this.#inputs) {
      input.addEventListener('change', () => {
        onChange(input.value as T);
      });
    }
  }

  /** Shows a value without reporting it. */
  show(value: T): void {
    for (const input of this.#inputs) input.checked = input.value === value;
  }
}
