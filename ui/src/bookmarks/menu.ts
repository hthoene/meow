import { applyAppearance } from '../appearance.ts';
import { byId, setText } from '../dom.ts';
import { connectHost } from '../host.ts';
import { applyLanguage, setTextName } from '../language.ts';
import type { Bookmark, BookmarkCommand, BookmarkId, BookmarkMenu } from '../protocol.ts';
import { BookmarkForm, createRemovalQuestion } from './form.ts';
import { BookmarkListView } from './list.ts';
import type { RowAction } from './row.ts';
import { nameOf, type BookmarkTree } from './tree.ts';

/** A folder of the bookmarks bar opens the same list without the form, which only exists in the main menu. */
const isFolderMenu = location.hash === '#folder';

const page = byId('bookmarks', HTMLElement);
const title = byId('title', HTMLElement);
const empty = byId('empty', HTMLElement);
const add = byId('add', HTMLButtonElement);
let menu: BookmarkMenu | null = null;
/** What is shown in the place of an entry, and whether the menu only opened for it. */
let editing: { id: BookmarkId; form: BookmarkForm | null; isPurpose: boolean } | null = null;

document.documentElement.toggleAttribute('data-folder', isFolderMenu);
byId('head', HTMLElement).hidden = isFolderMenu;
const connection = connectHost((event) => {
  if (event.type === 'bookmarkMenu') show(event.menu);
});
const list = new BookmarkListView(byId('list', HTMLElement), page, {
  open: (id, newTab) => {
    send({ type: 'open', id, newTab });
  },
  act,
  move: (id, place) => {
    send({ type: 'move', id, ...place });
  },
});
add.addEventListener('click', () => {
  const saved = menu?.saved ?? null;
  if (saved !== null) edit(saved);
  else send({ type: 'saveVisiblePage' });
});
send({ type: 'describeMenu' });

function send(command: BookmarkCommand): void {
  connection({ type: 'bookmarks', command });
}

function show(next: BookmarkMenu): void {
  const previous = menu;
  menu = next;
  applyAppearance(next.appearance);
  applyLanguage(next.appearance.language);
  list.show(next.list, (tree) => entriesOf(next, tree));
  const { topic } = next;
  const folder = topic.type === 'folder' ? list.tree.get(topic.id) : undefined;
  if (folder) setText(title, nameOf(folder));
  empty.hidden = byId('list', HTMLElement).childElementCount > 0;
  setTextName(empty, isFolderMenu ? 'emptyFolder' : 'noBookmarks');
  page.hidden = false;
  if (!previous) page.focus();
  if (editing) followEntry(editing);
  // The topic stays the same until the menu is about another entry.
  if (JSON.stringify(topic) !== JSON.stringify(previous?.topic)) {
    if (topic.type === 'edit') edit(topic.id, !previous);
    if (topic.type === 'remove') askToRemove(topic.id, !previous);
  }
  showButton();
}

function entriesOf({ topic }: BookmarkMenu, tree: BookmarkTree): Bookmark[] {
  if (topic.type === 'folder') return tree.childrenOf(topic.id);
  const all = tree.childrenOf(null);
  if (topic.type !== 'rest') return all;
  return all.slice(
    Math.max(
      all.findIndex(({ id }) => id === topic.first),
      0,
    ),
  );
}

function showButton(): void {
  const saved = menu?.saved ?? null;
  add.hidden = !menu?.canSave || (saved !== null && saved === editing?.id);
  setTextName(add, saved === null ? 'addPage' : 'editPage');
}

function act(id: BookmarkId, action: RowAction): void {
  if (action === 'remove') remove(id);
  else if (isFolderMenu) send({ type: 'requestMenu', topic: { type: 'edit', id } });
  else edit(id);
}

function edit(id: BookmarkId, isPurpose = false): void {
  const form = new BookmarkForm({
    rename: (name) => {
      send({ type: 'rename', id, name });
    },
    move: (folder) => {
      send({ type: 'move', id, folder, before: null });
    },
    moveToNewFolder: (name) => {
      send({ type: 'moveToNewFolder', id, name });
    },
    remove: () => {
      remove(id);
    },
    done: leave,
  });
  editing = { id, form, isPurpose };
  form.show(id, list.tree);
  list.embed(id, form.element);
  form.focus();
  showButton();
}

function remove(id: BookmarkId): void {
  if (list.tree.childrenOf(id).length === 0) send({ type: 'remove', id });
  else if (isFolderMenu) send({ type: 'requestMenu', topic: { type: 'remove', id } });
  else askToRemove(id, editing?.id === id && editing.isPurpose);
}

function askToRemove(id: BookmarkId, isPurpose: boolean): void {
  const entry = list.tree.get(id);
  if (!entry) return;
  const question = createRemovalQuestion(nameOf(entry), {
    keep: leave,
    remove: () => {
      send({ type: 'remove', id });
    },
  });
  editing = { id, form: null, isPurpose };
  list.embed(id, question);
  question.querySelector('button')?.focus();
  showButton();
}

/** Follows a change of the entry, also one from another window. */
function followEntry({ id, form }: NonNullable<typeof editing>): void {
  if (!list.tree.get(id)) {
    leave();
    return;
  }
  form?.show(id, list.tree);
  list.reveal(id);
}

/** Returns to the list, or closes the menu if it was only opened for this entry. */
function leave(): void {
  const isPurpose = editing?.isPurpose;
  editing = null;
  if (isPurpose) send({ type: 'closeMenu' });
  list.release();
  showButton();
}
