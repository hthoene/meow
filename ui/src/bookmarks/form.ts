import { connectSelect } from '@slop2gether/theme/components/select.mjs';
import { setText } from '../dom.ts';
import { texts } from '../language.ts';
import type { BookmarkId } from '../protocol.ts';
import { nameOf, type BookmarkTree } from './tree.ts';

/** How long the user has to pause before a new name is saved, in milliseconds. */
const PAUSE = 400;
const TOP_LEVEL = '';
const NEW_FOLDER = 'new';

export interface FormEvents {
  rename: (name: string) => void;
  move: (folder: BookmarkId | null) => void;
  moveToNewFolder: (name: string) => void;
  remove: () => void;
  done: () => void;
}

/** Changes the name and the folder of an entry. Every change is saved at once. */
export class BookmarkForm {
  readonly element = document.createElement('form');
  readonly #name = createField();
  readonly #folder = document.createElement('select');
  readonly #newFolder = createField();
  readonly #folderLine = createLine(texts().bookmarkFolder, this.#folder);
  readonly #newFolderLine = createLine(texts().bookmarkFolder, this.#newFolder);
  readonly #events: FormEvents;
  readonly #picker: ReturnType<typeof connectSelect>;
  /** The option for the folder the entry is in. */
  #current = TOP_LEVEL;
  #timer: ReturnType<typeof setTimeout> | undefined;

  constructor(events: FormEvents) {
    this.#events = events;
    this.element.className = 'meow-bookmark-form';
    this.#folder.className = 's2g-select';
    this.#newFolder.placeholder = texts().newFolderName;
    this.#newFolderLine.hidden = true;
    const remove = createButton(texts().remove, 'button');
    const done = createButton(texts().done, 'submit');
    done.dataset['variant'] = 'primary';
    const actions = document.createElement('div');
    actions.className = 'meow-bookmark-form-actions';
    actions.append(remove, done);
    const name = createLine(texts().bookmarkName, this.#name);
    this.element.append(name, this.#folderLine, this.#newFolderLine, actions);
    this.#picker = connectSelect(this.#folder);

    this.#name.addEventListener('input', () => {
      clearTimeout(this.#timer);
      this.#timer = setTimeout(() => {
        this.#saveName();
      }, PAUSE);
    });
    this.#name.addEventListener('blur', () => {
      this.#saveName();
    });
    this.#folder.addEventListener('change', () => {
      this.#chooseFolder();
    });
    this.#newFolder.addEventListener('blur', () => {
      this.#saveNewFolder();
    });
    remove.addEventListener('click', events.remove);
    this.element.addEventListener('submit', (event) => {
      event.preventDefault();
      this.#saveName();
      this.#saveNewFolder();
      events.done();
    });
  }

  /** Shows an entry as it is now, except for a name someone is typing. */
  show(id: BookmarkId, tree: BookmarkTree): void {
    const entry = tree.get(id);
    if (!entry) return;
    if (document.activeElement !== this.#name) this.#name.value = entry.name;
    const folders = tree.folders().filter((folder) => !tree.isWithin(folder.id, id));
    this.#folder.replaceChildren(
      new Option(texts().bookmarks, TOP_LEVEL),
      ...folders.map((folder) => {
        const path = [...tree.foldersOf(folder.id), folder].map(nameOf);
        return new Option(path.join(' › '), String(folder.id));
      }),
      new Option(texts().newFolder, NEW_FOLDER),
    );
    this.#current = entry.folder === null ? TOP_LEVEL : String(entry.folder);
    this.#folder.value = this.#current;
    this.#picker.update();
  }

  focus(): void {
    this.#name.focus();
    this.#name.select();
  }

  #saveName(): void {
    if (this.#timer === undefined) return;
    clearTimeout(this.#timer);
    this.#timer = undefined;
    this.#events.rename(this.#name.value);
  }

  #chooseFolder(): void {
    const { value } = this.#folder;
    if (value !== NEW_FOLDER) {
      this.#events.move(value === TOP_LEVEL ? null : Number(value));
      return;
    }
    this.#showNewFolder(true);
    this.#newFolder.focus();
  }

  /** Without a name, the entry stays in its folder. */
  #saveNewFolder(): void {
    if (this.#newFolderLine.hidden) return;
    const name = this.#newFolder.value.trim();
    this.#newFolder.value = '';
    this.#showNewFolder(false);
    this.#folder.value = this.#current;
    this.#picker.update();
    if (name) this.#events.moveToNewFolder(name);
  }

  #showNewFolder(isNew: boolean): void {
    this.#folderLine.hidden = isNew;
    this.#newFolderLine.hidden = !isNew;
  }
}

/** Asks before a folder is removed with everything in it. */
export function createRemovalQuestion(
  name: string,
  answers: { keep: () => void; remove: () => void },
): HTMLElement {
  const element = document.createElement('div');
  const question = document.createElement('p');
  const actions = document.createElement('div');
  const keep = createButton(texts().cancel, 'button');
  const remove = createButton(texts().remove, 'button');
  element.className = 'meow-bookmark-form';
  element.role = 'group';
  element.ariaLabel = texts().removeFolder(name);
  setText(question, texts().removeFolder(name));
  actions.className = 'meow-bookmark-form-actions';
  remove.dataset['variant'] = 'destructive';
  keep.addEventListener('click', answers.keep);
  remove.addEventListener('click', answers.remove);
  actions.append(keep, remove);
  element.append(question, actions);
  return element;
}

function createField(): HTMLInputElement {
  const field = document.createElement('input');
  field.type = 'text';
  field.className = 's2g-text-field';
  field.autocomplete = 'off';
  field.spellcheck = false;
  return field;
}

function createLine(label: string, control: HTMLElement): HTMLElement {
  const line = document.createElement('label');
  const title = document.createElement('span');
  line.className = 'meow-bookmark-form-line';
  setText(title, label);
  line.append(title, control);
  return line;
}

function createButton(label: string, type: 'button' | 'submit'): HTMLButtonElement {
  const button = document.createElement('button');
  button.type = type;
  button.className = 's2g-button';
  setText(button, label);
  return button;
}
