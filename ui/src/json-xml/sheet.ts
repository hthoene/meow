/**
 * All rows of a document, of which only those near the visible part are drawn.
 *
 * The rows are divided into blocks of the same number. A block that is not drawn has the height that its
 * rows will probably need. Where that was wrong, the browser keeps the visible part in place by itself.
 */

import { create } from './elements.ts';
import { LONGEST_ROW, type Piece, type RowPainter } from './paint-row.ts';

const ROWS_PER_BLOCK = 64;
/** Blocks are drawn this many screens before they are visible, and removed again further away. */
const DRAWN_SCREENS = 1;
const KEPT_SCREENS = 3;
/** The columns that the numbers and the marks for folding take, and that a continued line is moved in. */
const HANGING_COLUMNS = 2;
/** Printing needs all rows at once. More would take minutes. */
const PRINTED_ROWS = 50_000;

interface Block {
  element: HTMLElement;
  /** None as long as it is not drawn. */
  pieces: Piece[] | null;
  /** The first row that is not hidden, or the end of the block. */
  first: number;
  height: number;
}

export class Sheet {
  readonly element = create('div', 'meow-json-xml-sheet');
  /** Is told about blocks that appear and disappear. */
  onChange: (() => void) | null = null;
  private readonly painter: RowPainter;
  private readonly blocks: Block[] = [];
  private readonly drawn = new Set<number>();
  private readonly folded: Uint8Array;
  private readonly whole = new Set<number>();
  private rowHeight = 0;
  private columns = 1;
  private width = 0;

  constructor(painter: RowPainter) {
    this.painter = painter;
    const { length } = painter.content.rows;
    this.folded = new Uint8Array(length);
    for (let row = 0; row < length; row += ROWS_PER_BLOCK) {
      const element = create('div', 'meow-json-xml-block');
      this.blocks.push({ element, pieces: null, first: row, height: 0 });
    }
    this.element.append(...this.blocks.map((block) => block.element));
  }

  /** Has to be called when the sheet is on the page and whenever its width may be another one. */
  resize(): void {
    const { width } = this.element.getBoundingClientRect();
    if (width === this.width) return;
    this.width = width;
    const probe = create('span', 'meow-json-xml-code', '0'.repeat(100));
    probe.style.position = 'absolute';
    const row = create('div', 'meow-json-xml-row', create('span', ''), create('span', ''), probe);
    this.element.append(row);
    const code = getComputedStyle(row).gridTemplateColumns.split(' ').at(-1) ?? '';
    // The line around the probe has no height of its own, because its content is out of the way.
    this.rowHeight = parseFloat(getComputedStyle(probe).lineHeight);
    const indent = parseFloat(getComputedStyle(probe).paddingInlineStart);
    const column = (probe.getBoundingClientRect().width - indent) / 100;
    this.columns = Math.max(20, Math.floor(parseFloat(code) / (column || 1)));
    row.remove();
    this.estimate();
    this.draw();
  }

  /** How high everything is about to be, in pixels. */
  get height(): number {
    return this.rowHeight * this.painter.content.rows.length;
  }

  isFolded(row: number): boolean {
    return this.folded[row] === 1;
  }

  toggle(row: number): void {
    this.folded[row] = this.isFolded(row) ? 0 : 1;
    this.renew();
    this.element
      .querySelector<HTMLElement>(`[data-row="${String(row)}"] button`)
      ?.focus({ preventScroll: true });
  }

  showWhole(row: number): void {
    this.whole.add(row);
    this.renew();
  }

  /** Draws everything again, for example in another language. */
  renew(): void {
    const top = this.firstVisible();
    const position = this.topOf(top);
    for (const index of this.drawn) this.clear(index);
    this.drawn.clear();
    this.estimate();
    this.draw();
    const moved = this.topOf(top) - position;
    if (!Number.isNaN(moved) && moved !== 0) {
      scrollBy({ top: moved, behavior: 'instant' });
      this.draw();
    }
  }

  /** Draws what is near the visible part. */
  draw(): void {
    let hasNew = false;
    // A block can be lower than expected, so that another one gets into view.
    for (let round = 0; round < 8; round += 1) {
      const [first, last] = this.near(DRAWN_SCREENS);
      const missing: number[] = [];
      for (let index = first; index <= last; index += 1) {
        if (!this.drawn.has(index) && !this.isEmpty(index)) missing.push(index);
      }
      if (missing.length === 0) break;
      hasNew = true;
      for (const index of missing) this.paint(index);
    }
    if (this.release() || hasNew) this.onChange?.();
  }

  drawForPrint(): void {
    if (this.painter.content.rows.length > PRINTED_ROWS) return;
    this.blocks.forEach((_, index) => {
      if (!this.drawn.has(index) && !this.isEmpty(index)) this.paint(index);
    });
  }

  /** What is drawn, in the order of the text. */
  pieces(): Piece[] {
    const indices = [...this.drawn].sort((one, other) => one - other);
    return indices.flatMap((index) => this.blocks[index]?.pieces ?? []);
  }

  /** Unfolds and draws the row at this place of the text. */
  reveal(place: number): void {
    const { rows } = this.painter.content;
    const target = rows.at(place);
    let isChanged = false;
    for (let row = this.folded.indexOf(1); row >= 0 && row < target; row = this.nextFolded(row)) {
      if (rows.closing(row) < target) continue;
      this.folded[row] = 0;
      isChanged = true;
    }
    if (place > rows.start(target) + LONGEST_ROW && !this.whole.has(target)) {
      this.whole.add(target);
      isChanged = true;
    }
    if (isChanged) this.renew();
    const index = Math.floor(target / ROWS_PER_BLOCK);
    if (!this.drawn.has(index)) this.paint(index);
  }

  row(row: number): HTMLElement | null {
    return this.element.querySelector(`[data-row="${String(row)}"]`);
  }

  /** Where the visible part begins in the text. */
  firstVisiblePlace(): number {
    return this.painter.content.rows.start(this.firstVisible());
  }

  /** The first row that is visible at least in part. */
  private firstVisible(): number {
    const [first, last] = this.near(0);
    for (let index = first; index <= last; index += 1) {
      const lines = this.blocks[index]?.element.children ?? [];
      const line = [...lines].find((line) => line.getBoundingClientRect().bottom > 0);
      if (line instanceof HTMLElement) return Number(line.dataset['row']);
    }
    return 0;
  }

  private topOf(row: number): number {
    return this.row(row)?.getBoundingClientRect().top ?? NaN;
  }

  private nextFolded(row: number): number {
    return this.folded.indexOf(1, row + 1);
  }

  private isEmpty(index: number): boolean {
    return (this.blocks[index]?.first ?? 0) >= this.endOf(index);
  }

  private endOf(index: number): number {
    return Math.min((index + 1) * ROWS_PER_BLOCK, this.painter.content.rows.length);
  }

  /** Gives every block that is not drawn the height that it will probably have. */
  private estimate(): void {
    const { rows } = this.painter.content;
    let row = 0;
    this.blocks.forEach((block, index) => {
      const end = this.endOf(index);
      block.first = Math.max(row, index * ROWS_PER_BLOCK);
      let lines = 0;
      while (row < end) {
        lines += this.linesOf(row);
        row = this.isFolded(row) ? rows.closing(row) + 1 : row + 1;
      }
      if (!this.drawn.has(index)) this.setHeight(block, lines * this.rowHeight);
    });
  }

  private linesOf(row: number): number {
    if (this.isFolded(row)) return 1;
    const { rows } = this.painter.content;
    const length = rows.end(row) - rows.start(row);
    const shown = this.whole.has(row) ? length : Math.min(length, LONGEST_ROW);
    const columns = this.columns - rows.depth(row) * 2 - HANGING_COLUMNS;
    return shown <= columns ? 1 : Math.ceil(shown / Math.max(columns, 1));
  }

  private setHeight(block: Block, height: number): void {
    if (block.height === height) return;
    block.height = height;
    block.element.style.blockSize = `${String(height)}px`;
  }

  /** The first and last block within this many screens of the visible part. */
  private near(screens: number): [number, number] {
    const margin = innerHeight * screens;
    const first = this.blockAt(-margin);
    return [first, Math.max(first, this.blockAt(innerHeight + margin))];
  }

  private blockAt(position: number): number {
    let low = 0;
    let high = this.blocks.length;
    while (high - low > 1) {
      const middle = (low + high) >>> 1;
      const top = this.blocks[middle]?.element.getBoundingClientRect().top ?? 0;
      if (top <= position) low = middle;
      else high = middle;
    }
    return low;
  }

  private paint(index: number): void {
    const block = this.blocks[index];
    if (!block) return;
    const { rows } = this.painter.content;
    const pieces: Piece[] = [];
    const lines: HTMLElement[] = [];
    for (let row = block.first; row < this.endOf(index);) {
      const isFolded = this.isFolded(row);
      lines.push(this.painter.paint(row, { isFolded, isWhole: this.whole.has(row) }, pieces));
      row = isFolded ? rows.closing(row) + 1 : row + 1;
    }
    block.pieces = pieces;
    block.height = -1;
    block.element.style.blockSize = '';
    block.element.replaceChildren(...lines);
    this.drawn.add(index);
  }

  private clear(index: number): void {
    const block = this.blocks[index];
    if (!block) return;
    this.setHeight(block, block.element.getBoundingClientRect().height);
    block.pieces = null;
    block.element.replaceChildren();
  }

  /** Removes the blocks that are far away, unless a selection begins or ends there. */
  private release(): boolean {
    const [first, last] = this.near(KEPT_SCREENS);
    const selection = getSelection();
    const used = [selection?.anchorNode, selection?.focusNode, document.activeElement];
    const far = [...this.drawn].filter((index) => {
      const element = this.blocks[index]?.element;
      const isUsed = used.some((node) => node && element?.contains(node));
      return (index < first || index > last) && !isUsed;
    });
    for (const index of far) {
      this.clear(index);
      this.drawn.delete(index);
    }
    return far.length > 0;
  }
}
