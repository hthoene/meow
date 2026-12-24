import { setText } from '../dom.ts';
import type { SendCommand } from '../host.ts';
import { texts } from '../language.ts';
import type { Shortcut } from '../protocol.ts';
import { createButton } from './shortcut-row.ts';
import { createBox } from './row.ts';

interface Actions {
  send: SendCommand;
  close: () => void;
}

/** Takes the new combination of a shortcut. The browser tells which one is pressed. */
export class ShortcutRecorder {
  readonly element: HTMLElement;
  readonly #shortcut: Shortcut;
  readonly #actions: Actions;
  readonly #field = document.createElement('input');
  readonly #assign = createButton(texts().assign);
  readonly #status = createBox('');
  /** Only one that can be assigned. */
  #keys: string | null = null;

  constructor(shortcut: Shortcut, name: string, actions: Actions) {
    this.#shortcut = shortcut;
    this.#actions = actions;
    const cancel = createButton(texts().cancel);
    this.#field.className = 's2g-text-field';
    this.#field.readOnly = true;
    this.#field.placeholder = texts().pressShortcut;
    this.#field.ariaLabel = name;
    this.#field.setAttribute('aria-describedby', 'shortcut-status');
    this.#assign.dataset['variant'] = 'primary';
    this.#assign.disabled = true;
    this.#status.id = 'shortcut-status';
    this.#status.role = 'status';
    this.#status.textContent = texts().shortcutHelp;
    this.element = createBox(
      's2g-shortcut-record',
      this.#field,
      createBox('s2g-shortcut-actions', this.#assign, cancel),
      this.#status,
    );
    this.#assign.addEventListener('click', () => {
      this.#accept();
    });
    cancel.addEventListener('click', actions.close);
    this.#listen();
  }

  /** Keys only belong to the field while it has the focus. Everywhere else they work as usual. */
  #listen(): void {
    this.#field.addEventListener('focus', () => {
      this.#record(true);
    });
    this.#field.addEventListener('blur', () => {
      this.#record(false);
    });
    this.#field.addEventListener('keydown', (event) => {
      if (event.key !== 'Enter') return;
      // It would also press the button that gets the focus now.
      event.preventDefault();
      this.#accept();
    });
    this.element.addEventListener('keydown', (event) => {
      if (event.key === 'Escape') this.#actions.close();
    });
  }

  focus(): void {
    this.#field.focus();
  }

  /** Shows a pressed combination and why it cannot be used, if so. */
  show(keys: string, description: string, problem: string | null): void {
    this.#keys = problem === null ? keys : null;
    this.#field.value = description;
    this.#field.ariaInvalid = String(problem !== null);
    this.#assign.disabled = problem !== null;
    setText(this.#status, problem ?? texts().shortcutHelp);
  }

  #record(isRecording: boolean): void {
    const owner = isRecording ? this.#shortcut.owner : null;
    this.#actions.send({ type: 'shortcuts', command: { type: 'record', owner } });
  }

  #accept(): void {
    if (this.#keys === null) return;
    const { owner } = this.#shortcut;
    this.#actions.send({
      type: 'shortcuts',
      command: { type: 'assign', owner, keys: this.#keys },
    });
    this.#actions.close();
  }
}
