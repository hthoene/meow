import { connectDialog } from '@slop2gether/theme/components/dialog.mjs';

import type { SendCommand } from '../host.ts';
import { texts } from '../language.ts';
import { PasswordField } from '../profiles/password-field.ts';
import type { PasswordAction, PasswordProblem, ProfileId } from '../protocol.ts';
import { Choice } from './choice.ts';
import { NewPassword } from './new-password.ts';
import { PendingAnswer } from './pending-answer.ts';
import { createDescription } from './question.ts';
import { createBox, createSegments } from './row.ts';

type Action = Exclude<PasswordAction, 'create'>;

/** Gives a profile a password, or changes or removes the one it has. */
export class PasswordDialog {
  readonly #send: SendCommand;
  readonly #dialog = document.createElement('dialog');
  readonly #title = document.createElement('h2');
  readonly #actions = createSegments('password-action', {
    change: 'changePassword',
    unprotect: 'removePassword',
  });
  readonly #description = createBox('s2g-dialog-body meow-optional');
  readonly #cancel = createButton('button');
  readonly #accept = createButton('submit');
  readonly #problem = createBox('meow-optional');
  readonly #answer = new PendingAnswer(this.#accept, this.#problem);
  readonly #choice: Choice<Action>;
  readonly #current = new PasswordField({
    id: 'current-password',
    label: 'currentPassword',
    autocomplete: 'current-password',
  });
  readonly #new = new NewPassword('new-password');
  #profile: ProfileId = 0;
  #action: Action = 'protect';
  #restarts = false;

  constructor(send: SendCommand) {
    this.#send = send;
    document.body.append(this.#dialog);
    this.#dialog.append(this.#createForm());
    connectDialog(this.#dialog);
    this.#choice = new Choice<Action>('password-action', (action) => {
      if (this.#answer.isPending) this.#choice.show(this.#action);
      else this.#show(action);
    });
    this.#cancel.addEventListener('click', () => {
      this.#dialog.requestClose();
    });
    this.#dialog.addEventListener('close', () => {
      this.#clear();
    });
  }

  get isOpen(): boolean {
    return this.#dialog.open;
  }

  protect(profile: ProfileId, name: string, restarts: boolean): void {
    this.#restarts = restarts;
    this.#title.textContent = texts().protectTitle(name);
    this.#open(profile, 'protect');
  }

  /** For a profile that has a password. */
  change(profile: ProfileId, name: string): void {
    this.#title.textContent = texts().passwordTitle(name);
    this.#choice.show('change');
    this.#open(profile, 'change');
  }

  /** The browser has done it or is about to, or says why not. */
  receiveAnswer(problem: PasswordProblem | null): void {
    this.#answer.end(problem);
    if (problem === null) this.#dialog.close();
    else if (problem === 'wrong') this.#current.reject(texts().wrongPassword);
    else this.#focus();
  }

  #createForm(): HTMLFormElement {
    const form = document.createElement('form');
    this.#dialog.className = 's2g-dialog meow-slim-scrollbar';
    this.#dialog.setAttribute('closedby', 'any');
    this.#dialog.setAttribute('aria-labelledby', 'password-title');
    this.#dialog.setAttribute('aria-describedby', 'password-description');
    this.#title.id = 'password-title';
    this.#title.className = 's2g-dialog-title';
    this.#description.id = 'password-description';
    this.#actions.dataset['label'] = 'passwordAction';
    this.#accept.dataset['variant'] = 'primary';
    form.className = 's2g-dialog-form';
    form.noValidate = true;
    form.append(
      this.#title,
      this.#actions,
      this.#description,
      this.#current.element,
      this.#new.element,
      this.#problem,
      createBox('s2g-dialog-actions', this.#cancel, this.#accept),
    );
    form.addEventListener('submit', (event) => {
      event.preventDefault();
      this.#submit();
    });
    return form;
  }

  #open(profile: ProfileId, action: Action): void {
    this.#profile = profile;
    this.#show(action);
    this.#dialog.showModal();
    this.#focus();
  }

  #focus(): void {
    if (this.#action === 'protect') this.#new.focus();
    else this.#current.focus();
  }

  #show(action: Action): void {
    this.#action = action;
    this.#answer.reset();
    this.#clear();
    this.#new.reset();
    this.#actions.hidden = action === 'protect';
    this.#current.element.hidden = action === 'protect';
    this.#new.element.hidden = action === 'unprotect';
    this.#description.replaceChildren(...this.#describe(action).map(createDescription));
    this.#cancel.textContent = texts().cancel;
    this.#accept.textContent = this.#nameOf(action);
  }

  #describe(action: Action): string[] {
    const text = texts();
    switch (action) {
      case 'protect':
        return [
          text.protectDescription,
          text.protectRemnants,
          this.#restarts ? text.protectRestarts : text.protectCloses,
        ];
      case 'change':
        return [];
      case 'unprotect':
        return [text.unprotectDescription, text.protectCloses];
    }
  }

  #nameOf(action: Action): string {
    const { protect, protectAndRestart, changePassword, removePassword } = texts();
    if (action === 'change') return changePassword;
    if (action === 'unprotect') return removePassword;
    return this.#restarts ? protectAndRestart : protect;
  }

  #submit(): void {
    if (this.#answer.isPending) return;
    if (this.#action !== 'protect' && !this.#current.check()) return;
    if (this.#action !== 'unprotect' && !this.#new.check()) return;
    const id = this.#profile;
    const current = this.#current.value;
    this.#answer.begin();
    if (this.#action === 'unprotect') this.#send({ type: 'unprotectProfile', id, current });
    else if (this.#action === 'protect') {
      this.#send({ type: 'protectProfile', id, password: this.#new.take() });
    } else this.#send({ type: 'changePassword', id, current, new: this.#new.take() });
    this.#clear();
  }

  #clear(): void {
    this.#current.clear();
    this.#new.clear();
  }
}

function createButton(type: 'button' | 'submit'): HTMLButtonElement {
  const button = document.createElement('button');
  button.type = type;
  button.className = 's2g-button';
  return button;
}
