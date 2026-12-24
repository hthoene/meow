/**
 * Finds the rows of a JSON document. `JSON.parse` would round long numbers, sort some names, lose
 * those that appear twice and not tell where an error is.
 */

import { Problem } from './problem.ts';
import { Rows } from './rows.ts';

const QUOTE = 0x22;
const COMMA = 0x2c;
const COLON = 0x3a;
const BACKSLASH = 0x5c;
const OPENING_LIST = 0x5b;
const CLOSING_LIST = 0x5d;
const OPENING_OBJECT = 0x7b;
const CLOSING_OBJECT = 0x7d;

const VALUE = /(?:-?(?:0|[1-9]\d*)(?:\.\d+)?(?:[eE][+-]?\d+)?|true|false|null)(?![\w$.+-])/y;
const ESCAPE = /\\(?:["\\/bfnrt]|u[\da-fA-F]{4})/y;
/** What is meant to be one value, for the description of an error. */
const WORD = /[^\s,:[\]{}"]{1,30}|[^]/y;

interface Group {
  row: number;
  closing: number;
  entries: number;
  /** The place of a comma after the last entry, or -1. */
  comma: number;
}

export function readJson(text: string): Rows {
  return new Reader(text).read();
}

class Reader {
  private readonly text: string;
  private readonly rows = new Rows();
  private readonly groups: Group[] = [];
  private at = 0;

  constructor(text: string) {
    this.text = text;
  }

  read(): Rows {
    this.skipSpace();
    if (this.at === this.text.length) throw new Problem(0, { is: 'empty' });
    this.readValue(this.at);
    for (let group = this.groups.at(-1); group; group = this.groups.at(-1)) this.readEntry(group);
    this.skipSpace();
    if (this.at < this.text.length) throw new Problem(this.at, { is: 'moreText' });
    return this.rows;
  }

  private readEntry(group: Group): void {
    this.skipSpace();
    const start = this.at;
    const next = this.text.charCodeAt(start);
    if (next === group.closing) {
      if (group.comma >= 0) throw new Problem(group.comma, { is: 'extraComma' });
      this.groups.pop();
      const row = this.rows.add(start, start + 1, this.groups.length);
      this.rows.close(group.row, row, group.entries);
      this.at += 1;
      this.finish(row);
      return;
    }
    if (start === this.text.length) {
      const opening = this.rows.end(group.row) - 1;
      throw new Problem(opening, { is: 'openGroup', name: this.text.charAt(opening) });
    }
    if (group.entries > 0 && group.comma < 0) {
      throw new Problem(start, { is: 'noComma', name: this.word() });
    }
    group.entries += 1;
    group.comma = -1;
    if (group.closing === CLOSING_OBJECT) this.readName();
    this.readValue(start);
  }

  private readName(): void {
    const start = this.at;
    if (this.text.charCodeAt(start) !== QUOTE) throw new Problem(start, { is: 'quotes' });
    this.skipText();
    const name = this.text.slice(start + 1, Math.min(this.at - 1, start + 41));
    this.skipSpace();
    if (this.text.charCodeAt(this.at) !== COLON)
      throw new Problem(this.at, { is: 'noColon', name });
    this.at += 1;
    this.skipSpace();
    const next = this.text.charCodeAt(this.at);
    if (this.at === this.text.length || next === COMMA || next === CLOSING_OBJECT) {
      throw new Problem(this.at, { is: 'noValue', name });
    }
  }

  /** The row begins at the name of the value if it has one. */
  private readValue(start: number): void {
    const next = this.text.charCodeAt(this.at);
    const depth = this.groups.length;
    if (next === OPENING_OBJECT || next === OPENING_LIST) {
      const closing = next === OPENING_OBJECT ? CLOSING_OBJECT : CLOSING_LIST;
      this.at += 1;
      const inside = this.at;
      this.skipSpace();
      if (this.text.charCodeAt(this.at) !== closing) {
        const row = this.rows.add(start, inside, depth);
        this.groups.push({ row, closing, entries: 0, comma: -1 });
        return;
      }
      this.at += 1;
    } else if (next === QUOTE) {
      this.skipText();
    } else {
      VALUE.lastIndex = this.at;
      if (!VALUE.test(this.text)) {
        throw new Problem(this.at, { is: 'badValue', name: this.word() });
      }
      this.at = VALUE.lastIndex;
    }
    this.finish(this.rows.add(start, this.at, depth));
  }

  /** The comma behind a value belongs to its row, wherever it is. */
  private finish(row: number): void {
    const group = this.groups.at(-1);
    if (!group) return;
    this.skipSpace();
    if (this.text.charCodeAt(this.at) !== COMMA) return;
    group.comma = this.at;
    this.at += 1;
    this.rows.ends[row] = this.at;
  }

  private skipSpace(): void {
    for (;;) {
      const code = this.text.charCodeAt(this.at);
      if (code !== 0x20 && code !== 0x0a && code !== 0x0d && code !== 0x09) return;
      this.at += 1;
    }
  }

  private skipText(): void {
    const { text } = this;
    const start = this.at;
    let at = start + 1;
    for (;;) {
      const code = text.charCodeAt(at);
      if (code === QUOTE) break;
      if (code === BACKSLASH) {
        ESCAPE.lastIndex = at;
        if (!ESCAPE.test(text)) {
          throw new Problem(at, { is: 'badEscape', name: text.slice(at, at + 2) });
        }
        at = ESCAPE.lastIndex;
      } else if (code >= 0x20) {
        at += 1;
      } else {
        const isOpen = at === text.length || code === 0x0a || code === 0x0d;
        throw new Problem(isOpen ? start : at, { is: isOpen ? 'openText' : 'control' });
      }
    }
    this.at = at + 1;
  }

  private word(): string {
    WORD.lastIndex = this.at;
    return WORD.exec(this.text)?.[0] ?? '';
  }
}
