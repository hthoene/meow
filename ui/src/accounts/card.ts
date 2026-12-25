import { byId, createIcon, setLabel, setText } from '../dom.ts';
import { texts } from '../language.ts';
import { Menu } from '../menus/menu.ts';
import type { Account, AccountCommand, AccountMenu } from '../protocol.ts';
import { createAddForm, createEditForm, createRemoval, type FormEvents } from './form.ts';
import { notesOf } from './notes.ts';

const form = byId('form', HTMLElement);
let shown: AccountMenu | null = null;

/** The accounts of the visible website. The browser closes the menu once the user chose one. */
const menu = new Menu((event) => {
  if (event.type === 'snapshot') send({ type: 'describe' });
  if (event.type !== 'accounts' || !event.menu) return;
  shown = event.menu;
  // Nobody loses what they are typing.
  if (form.hidden) showList();
});
const events: FormEvents = { send, leave: showList };

function send(command: AccountCommand): void {
  menu.send({ type: 'accounts', command });
}

function showList(): void {
  if (!shown) return;
  form.hidden = true;
  form.replaceChildren();
  const all = shown;
  const { accounts, site } = all;
  const group = document.createElement('div');
  const title = document.createElement('div');
  group.role = 'group';
  group.ariaLabel = texts().accountsOn(site);
  title.ariaHidden = 'true';
  setText(title, group.ariaLabel);
  group.append(title, ...accounts.map((account) => createRow(account, all)));
  const divider = document.createElement('hr');
  divider.className = 's2g-divider';
  const add = menu.createEntry(all.switching === null && openAddForm, texts().addAccount);
  menu.show(group, divider, add);
}

function createRow(account: Account, all: AccountMenu): HTMLElement {
  const { id, name } = account;
  const isFree = all.switching === null;
  const title = document.createElement('span');
  setText(title, name);
  const notes = notesOf(all, account).map((text) => {
    const note = document.createElement('small');
    setText(note, text);
    return note;
  });
  const command: AccountCommand = { type: 'use', tab: all.tab, account: id };
  const entry = menu.createEntry(isFree && { type: 'accounts', command }, title, ...notes);
  entry.role = 'menuitemradio';
  entry.ariaChecked = String(id === all.current);
  const row = document.createElement('div');
  row.className = 'meow-account-row';
  row.append(entry);
  if (isFree) row.append(createEditButton(account, entry));
  return row;
}

/** Stands beside the entry, where the right arrow key leads. */
function createEditButton(account: Account, entry: HTMLElement): HTMLElement {
  const edit = document.createElement('button');
  edit.type = 'button';
  edit.className = 'meow-account-edit';
  edit.dataset['beside'] = '';
  edit.append(createIcon('edit'));
  setLabel(edit, texts().editAccountNamed(account.name));
  edit.addEventListener('click', () => {
    openEditForm(account);
  });
  entry.addEventListener('keydown', ({ key }) => {
    if (key === 'ArrowRight') edit.focus();
  });
  edit.addEventListener('keydown', ({ key }) => {
    if (key.startsWith('Arrow')) entry.focus();
  });
  return edit;
}

function openAddForm(): void {
  if (shown) showForm(createAddForm(shown, events));
}

function openEditForm(account: Account): void {
  const isFirst = account.id === shown?.accounts[0]?.id;
  const ask = (): void => {
    if (!shown) return;
    const removal: FormEvents = {
      send: (command) => {
        showList();
        send(command);
      },
      leave: () => {
        openEditForm(account);
      },
    };
    showForm(createRemoval(account, shown, removal));
  };
  showForm(createEditForm(account, events, isFirst ? null : ask));
}

function showForm(content: HTMLElement): void {
  menu.hide();
  form.replaceChildren(content);
  form.hidden = false;
  const field = content.querySelector('input');
  field?.select();
  (field ?? content.querySelector<HTMLElement>('.meow-account-actions > button'))?.focus();
}
