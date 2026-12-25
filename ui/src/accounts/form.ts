import { createIcon, setText } from '../dom.ts';
import { texts } from '../language.ts';
import type { Account, AccountCommand, AccountMenu } from '../protocol.ts';
import { suggestName } from './notes.ts';

/** `AccountName` in the protocol cuts off longer ones. */
const MAX_LENGTH = 40;

export interface FormEvents {
  send: (command: AccountCommand) => void;
  /** Returns to what was there before the form. */
  leave: () => void;
}

/** Asks for the name of a new account, and for one of the account that the website has already. */
export function createAddForm(menu: AccountMenu, { send, leave }: FormEvents): HTMLElement {
  const all = texts();
  const isSecond = menu.accounts.length === 0;
  const first = createField(all.firstAccountName, all.accountNumber(1));
  const name = createField(
    isSecond ? all.newAccountName : all.accountName,
    isSecond ? all.accountNumber(2) : suggestName(menu.accounts),
  );
  const hint = document.createElement('p');
  hint.className = 'meow-account-hint';
  setText(hint, all.addAccountHint(menu.site));
  const form = document.createElement('form');
  if (isSecond) form.append(first.line);
  form.append(name.line, hint, createActions(createButton(all.add, 'primary', 'submit')));
  form.addEventListener('submit', (event) => {
    event.preventDefault();
    send({
      type: 'add',
      tab: menu.tab,
      name: name.read(),
      first: isSecond ? first.read() : null,
    });
  });
  return createLevel(all.addAccount, form, leave);
}

/** Changes the name of an account, and leads to its removal. The first one always stays. */
export function createEditForm(
  { id, name }: Account,
  { send, leave }: FormEvents,
  remove: (() => void) | null,
): HTMLElement {
  const all = texts();
  const field = createField(all.accountName, name);
  field.input.value = name;
  const actions = createActions(createButton(all.done, 'primary', 'submit'));
  if (remove) actions.prepend(createButton(all.remove, 'secondary', 'button', remove));
  const form = document.createElement('form');
  form.append(field.line, actions);
  form.addEventListener('submit', (event) => {
    event.preventDefault();
    if (field.read() !== name) send({ type: 'rename', account: id, name: field.read() });
    leave();
  });
  return createLevel(all.editAccount, form, leave);
}

/** Asks before an account loses its sign-in. */
export function createRemoval(
  { id, name }: Account,
  { site, accounts }: AccountMenu,
  { send, leave }: FormEvents,
): HTMLElement {
  const all = texts();
  const hint = document.createElement('p');
  setText(hint, all.removeAccountHint(name, site, accounts[0]?.name ?? ''));
  const question = document.createElement('div');
  question.append(
    hint,
    createActions(
      createButton(all.cancel, 'secondary', 'button', leave),
      createButton(all.remove, 'destructive', 'button', () => {
        send({ type: 'remove', account: id });
      }),
    ),
  );
  return createLevel(all.removeAccount, question, leave);
}

/** Something behind the first level of a card, with a way back. */
function createLevel(title: string, content: HTMLElement, leave: () => void): HTMLElement {
  const name = document.createElement('span');
  setText(name, title);
  const back = document.createElement('button');
  back.type = 'button';
  back.className = 'meow-card-button meow-card-back';
  back.append(createIcon('back'), name);
  back.addEventListener('click', leave);
  content.className = 'meow-account-form';
  const level = document.createElement('div');
  level.role = 'group';
  level.ariaLabel = title;
  level.append(back, content);
  return level;
}

/** An empty field stands for the name that it suggests. */
function createField(
  label: string,
  suggestion: string,
): { line: HTMLElement; input: HTMLInputElement; read: () => string } {
  const title = document.createElement('span');
  setText(title, label);
  const input = document.createElement('input');
  input.type = 'text';
  input.className = 's2g-text-field';
  input.maxLength = MAX_LENGTH;
  input.placeholder = suggestion;
  input.autocomplete = 'off';
  input.spellcheck = false;
  const line = document.createElement('label');
  line.className = 'meow-account-line';
  line.append(title, input);
  return { line, input, read: () => input.value.trim() || suggestion };
}

function createActions(...buttons: HTMLButtonElement[]): HTMLElement {
  const actions = document.createElement('div');
  actions.className = 'meow-account-actions';
  actions.append(...buttons);
  return actions;
}

function createButton(
  label: string,
  variant: 'primary' | 'secondary' | 'destructive',
  type: 'button' | 'submit',
  onClick?: () => void,
): HTMLButtonElement {
  const button = document.createElement('button');
  button.type = type;
  button.className = 's2g-button';
  button.dataset['variant'] = variant;
  setText(button, label);
  if (onClick) button.addEventListener('click', onClick);
  return button;
}
