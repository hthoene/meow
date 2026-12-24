/** Creates what a row looks like. */

import { create, createButton } from './elements.ts';
import type { Rows } from './rows.ts';
import type { Texts } from './texts.ts';
import type { Token, Tokenizer } from './tokens.ts';

/** The rest of a longer row only appears on request, because its layout would take long. */
export const LONGEST_ROW = 10_000;

/** A piece of the text on the page. */
export interface Piece {
  node: Text;
  from: number;
}

export interface Content {
  text: string;
  rows: Rows;
  tokens: Tokenizer;
  /** What the group is called that a row opens. */
  describeGroup: (row: number, texts: Texts) => string;
  /** The place of an error. */
  problemAt: number | null;
}

export interface RowState {
  isFolded: boolean;
  isWhole: boolean;
}

export interface RowActions {
  toggle: (row: number) => void;
  showWhole: (row: number) => void;
}

export class RowPainter {
  readonly content: Content;
  texts: Texts;
  private readonly actions: RowActions;
  private readonly wrongRow: number;

  constructor(content: Content, texts: Texts, actions: RowActions) {
    this.content = content;
    this.texts = texts;
    this.actions = actions;
    this.wrongRow = content.problemAt === null ? -1 : content.rows.at(content.problemAt);
  }

  /** Adds the pieces of the text in the order of the text. */
  paint(row: number, state: RowState, pieces: Piece[]): HTMLElement {
    const { rows } = this.content;
    const number = rows.number(row);
    const code = create('span', 'meow-json-xml-code');
    const line = create(
      'div',
      'meow-json-xml-row',
      create('span', 'meow-json-xml-row-number', number > 0 ? String(number) : ''),
      this.createFold(row, state.isFolded),
      code,
    );
    line.dataset['row'] = String(row);
    line.style.setProperty('--meow-depth', String(rows.depth(row)));
    if (number === 0) line.dataset['continues'] = '';
    if (row === this.wrongRow) line.dataset['wrong'] = '';
    this.paintText(code, row, state.isWhole, pieces);
    if (state.isFolded) {
      const group = this.content.describeGroup(row, this.texts);
      code.append(
        this.createChip(group, this.texts.unfold, () => {
          this.actions.toggle(row);
        }),
      );
      this.paintText(code, rows.closing(row), true, pieces);
    }
    return line;
  }

  private paintText(code: HTMLElement, row: number, isWhole: boolean, pieces: Piece[]): void {
    const { rows, text, tokens } = this.content;
    const [from, to] = [rows.start(row), rows.end(row)];
    const end = isWhole ? to : Math.min(to, from + LONGEST_ROW);
    for (const token of tokens(text, from, to)) {
      if (token.from >= end) break;
      if (token.isApart) code.append(' ');
      code.append(this.paintToken(token, Math.min(token.to, end), row, pieces));
    }
    if (end < to) {
      const label = this.texts.more((to - end).toLocaleString(this.texts.language));
      code.append(
        this.createChip(label, label, () => {
          this.actions.showWhole(row);
        }),
      );
    }
  }

  private paintToken(token: Token, to: number, row: number, pieces: Piece[]): HTMLElement {
    const element = create('span', `meow-json-xml-${token.kind}`);
    const { from, link } = token;
    if (link !== undefined && to === token.to) {
      // The quotation marks are not part of the link.
      const quotes = token.kind === 'string' ? 1 : 0;
      const before = this.piece(from, from + quotes, pieces);
      const anchor = create('a', '', this.piece(from + quotes, to - quotes, pieces));
      anchor.href = link;
      anchor.rel = 'noreferrer';
      element.append(before, anchor, this.piece(to - quotes, to, pieces));
    } else if (row === this.wrongRow && this.content.problemAt !== null && from < to) {
      const at = Math.min(Math.max(this.content.problemAt, from), to - 1);
      element.append(this.piece(from, at, pieces));
      element.append(create('span', 'meow-json-xml-wrong', this.piece(at, at + 1, pieces)));
      element.append(this.piece(at + 1, to, pieces));
    } else {
      element.append(this.piece(from, to, pieces));
    }
    return element;
  }

  private piece(from: number, to: number, pieces: Piece[]): Text {
    const node = document.createTextNode(this.content.text.slice(from, to));
    pieces.push({ node, from });
    return node;
  }

  private createFold(row: number, isFolded: boolean): HTMLElement {
    if (this.content.rows.closing(row) === 0) return create('span', '');
    const { fold, unfold } = this.texts;
    const label = isFolded ? unfold : fold;
    const button = createButton('meow-json-xml-fold', label, isFolded ? 'right' : 'down');
    button.setAttribute('aria-expanded', String(!isFolded));
    button.addEventListener('click', () => {
      this.actions.toggle(row);
    });
    return button;
  }

  private createChip(content: string, title: string, act: () => void): HTMLElement {
    const chip = create('button', 'meow-json-xml-chip', content);
    chip.type = 'button';
    chip.title = title;
    chip.addEventListener('click', act);
    return chip;
  }
}
