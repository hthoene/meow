import { texts } from '../language.ts';
import { createNotice } from '../profiles/notice.ts';
import type { ImportResult } from '../protocol.ts';
import { createBox, createButton } from './row.ts';

/** What became of an import, and what to do with the file that had passwords. */
export class ImportSummary {
  readonly #list = document.createElement('dl');
  readonly #advice = document.createElement('div');
  readonly #done = createButton('button');
  readonly element = createBox(
    's2g-dialog-form',
    createBox('s2g-dialog-body', this.#list, this.#advice),
    createBox('s2g-dialog-actions', this.#done),
  );
  #result: ImportResult | null = null;
  #file: string | null = null;
  #isUnread = false;

  constructor(finish: () => void) {
    this.#list.className = 's2g-description-list';
    this.#done.dataset['text'] = 'done';
    this.#done.dataset['variant'] = 'primary';
    this.#done.addEventListener('click', finish);
    this.hide();
  }

  /** Whether the dialog was closed when the result came. */
  get isUnread(): boolean {
    return this.#isUnread;
  }

  /** Shows the result, with the name of the file that had the passwords. */
  show(result: ImportResult, file: string | null): void {
    this.#result = result;
    this.#file = file;
    this.element.hidden = false;
    this.#isUnread = !this.element.closest('dialog')?.open;
    this.translate();
    this.#done.focus();
  }

  hide(): void {
    this.#result = null;
    this.element.hidden = true;
  }

  /** The user sees now what there is. */
  opened(): void {
    this.#isUnread = false;
  }

  /** Writes the texts again after the language changed. */
  translate(): void {
    if (this.#result === null) return;
    const { bookmarks, history, passwords, deleteFile, deleteFileHint } = texts();
    const names = { bookmarks, history, passwords };
    const rows = (['bookmarks', 'history', 'passwords'] as const).map((kind) =>
      this.#createRow(kind, names[kind]),
    );
    this.#list.replaceChildren(...rows.filter((row) => row !== null));
    // After a failure it may be another file, or the user still needs it.
    this.#advice.hidden = this.#result.passwords?.type !== 'done' || this.#file === null;
    this.#advice.replaceChildren(
      createNotice('warning', deleteFile, deleteFileHint(this.#file ?? '')),
    );
  }

  #createRow(kind: keyof ImportResult, name: string): HTMLElement | null {
    const imported = this.#result?.[kind] ?? null;
    if (imported === null) return null;
    const term = document.createElement('dt');
    const value = document.createElement('dd');
    const isPassword = kind === 'passwords';
    term.textContent = name;
    if (imported.type === 'failed') {
      const problems = isPassword ? texts().passwordFileProblems : texts().importProblems;
      value.className = 'meow-import-failure';
      value.textContent = problems[imported.problem];
    } else {
      const describe = isPassword ? texts().passwordsImported : texts().imported;
      value.textContent = describe(imported.added, imported.kept, imported.leftOut);
    }
    return createBox('', term, value);
  }
}
