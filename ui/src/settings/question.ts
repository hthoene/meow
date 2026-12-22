import { connectDialog } from '@slop2gether/theme/components/dialog.mjs';

import { texts } from '../language.ts';
import { createBox } from './row.ts';

export interface QuestionOptions {
  /** Unique in the page. */
  name: string;
  accept: 'primary' | 'destructive';
  /** Needs a decision about a longer text. Otherwise a click beside the dialog cancels as well. */
  isLong?: boolean;
  onCancel?: () => void;
}

export interface QuestionContent {
  title: string;
  content: HTMLElement[];
  accept: string;
  onAccept: () => void;
}

/** A dialog in which the user agrees to something or cancels. */
export class Question {
  readonly #dialog = document.createElement('dialog');
  readonly #title = document.createElement('h2');
  readonly #content = createBox('s2g-dialog-body');
  readonly #cancel = createButton();
  readonly #accept = createButton();
  #answer: (() => void) | null = null;

  constructor({ name, accept, isLong = false, onCancel }: QuestionOptions) {
    this.#dialog.className = 's2g-dialog';
    this.#dialog.role = 'alertdialog';
    this.#dialog.setAttribute('closedby', isLong ? 'closerequest' : 'any');
    this.#dialog.dataset['stickyActions'] = String(isLong);
    this.#title.className = 's2g-dialog-title';
    this.#title.id = `${name}-title`;
    this.#content.id = `${name}-content`;
    this.#dialog.setAttribute('aria-labelledby', this.#title.id);
    this.#dialog.setAttribute('aria-describedby', this.#content.id);
    this.#cancel.autofocus = true;
    this.#accept.dataset['variant'] = accept;
    this.#dialog.append(
      this.#title,
      this.#content,
      createBox('s2g-dialog-actions', this.#cancel, this.#accept),
    );
    document.body.append(this.#dialog);
    connectDialog(this.#dialog);
    this.#cancel.addEventListener('click', () => {
      this.#dialog.requestClose();
    });
    this.#accept.addEventListener('click', () => {
      const answer = this.#answer;
      this.close();
      answer?.();
    });
    this.#dialog.addEventListener('close', () => {
      if (this.#answer) onCancel?.();
      this.#answer = null;
    });
  }

  /** Asks, or changes what an open dialog asks. */
  ask({ title, content, accept, onAccept }: QuestionContent): void {
    this.#title.textContent = title;
    this.#content.replaceChildren(...content);
    this.#cancel.textContent = texts().cancel;
    this.#accept.textContent = accept;
    this.#answer = onAccept;
    if (!this.#dialog.open) this.#dialog.showModal();
  }

  /** Closes the dialog without an answer. */
  close(): void {
    this.#answer = null;
    this.#dialog.close();
  }
}

export function createDescription(text: string): HTMLElement {
  const description = document.createElement('p');
  description.className = 's2g-dialog-description';
  description.textContent = text;
  return description;
}

function createButton(): HTMLButtonElement {
  const button = document.createElement('button');
  button.type = 'button';
  button.className = 's2g-button';
  return button;
}
