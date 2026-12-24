/** Finds the rows of an XML document in its text, which the browser itself does not keep. */

import { Problem } from './problem.ts';
import { Rows } from './rows.ts';

const NAME = /[:\p{L}_][-:\p{L}\p{N}\p{M}._·]*/uy;
const ATTRIBUTE = /\s+([:\p{L}_][-:\p{L}\p{N}\p{M}._·]*)(\s*=\s*(?:"([^"<]*)"|'([^'<]*)'))?/uy;
const TAG_END = /\s*(\/?)>/y;
const CLOSING_TAG = /<\/([^\s<>]*)\s*>/y;
const ENTITY = /&(?:#\d+|#x[\da-fA-F]+|([^\s;&<]+));/y;
const KNOWN_ENTITIES = new Set(['amp', 'lt', 'gt', 'quot', 'apos']);
const SPACE = /\s/;

/** Parts with an end of their own, by how they begin. */
const PARTS: [string, string][] = [
  ['<!--', '-->'],
  ['<![CDATA[', ']]>'],
  ['<?', '?>'],
];

interface Element {
  row: number;
  name: string;
  /** Elements in it. */
  entries: number;
}

export function readXml(text: string): Rows {
  return new Reader(text).read();
}

class Reader {
  private readonly text: string;
  private readonly rows = new Rows();
  private readonly elements: Element[] = [];
  private at = 0;
  private hasElement = false;
  /** The next place with an ampersand, so that not every text searches all of the document for it. */
  private ampersand = -1;
  /** A document type can define more entities. */
  private hasType = false;

  constructor(text: string) {
    this.text = text;
  }

  read(): Rows {
    const { text } = this;
    if (text.trim() === '') throw new Problem(0, { is: 'empty' });
    while (this.at < text.length) {
      if (text.charAt(this.at) !== '<') this.readText();
      else if (text.startsWith('</', this.at)) this.closeElement();
      else if (!this.readPart()) this.readElement();
    }
    const open = this.elements.at(-1);
    if (open) {
      throw new Problem(this.rows.start(open.row), { is: 'openElement', name: open.name });
    }
    if (!this.hasElement) throw new Problem(0, { is: 'noElement' });
    return this.rows;
  }

  private readText(): void {
    const next = this.text.indexOf('<', this.at);
    const end = next < 0 ? this.text.length : next;
    const [from, to] = this.trimmed(this.at, end);
    if (from < to) {
      if (this.elements.length === 0) throw new Problem(from, { is: 'textOutside' });
      this.checkEntities(from, to);
      this.rows.add(from, to, this.elements.length);
    }
    this.at = end;
  }

  /** Comments, instructions, raw text and the type of the document. */
  private readPart(): boolean {
    const { text } = this;
    const start = this.at;
    const part = PARTS.find(([opening]) => text.startsWith(opening, start));
    if (part) {
      const [opening, closing] = part;
      if (opening === '<?' && start > 0 && /^<\?xml\s/.test(text.slice(start, start + 6))) {
        throw new Problem(start, { is: 'lateStart' });
      }
      const end = text.indexOf(closing, start + opening.length);
      if (end < 0) throw new Problem(start, { is: 'openPart', name: opening });
      if (opening === '<![CDATA[' && this.elements.length === 0) {
        throw new Problem(start, { is: 'textOutside' });
      }
      this.at = end + closing.length;
    } else if (text.startsWith('<!DOCTYPE', start)) {
      this.hasType = true;
      this.at = this.endOfType();
    } else {
      return false;
    }
    this.rows.add(start, this.at, this.elements.length);
    return true;
  }

  /** The type can contain definitions in brackets, and those again texts with any character. */
  private endOfType(): number {
    const { text } = this;
    let isInside = false;
    for (let at = this.at; at < text.length; at += 1) {
      const character = text.charAt(at);
      if (character === '"' || character === "'") at = this.find(character, at + 1);
      else if (text.startsWith('<!--', at)) at = this.find('-->', at);
      else if (character === '[') isInside = true;
      else if (character === ']') isInside = false;
      else if (character === '>' && !isInside) return at + 1;
    }
    throw new Problem(this.at, { is: 'openPart', name: '<!DOCTYPE' });
  }

  private find(what: string, from: number): number {
    const at = this.text.indexOf(what, from);
    if (at < 0) throw new Problem(this.at, { is: 'openPart', name: '<!DOCTYPE' });
    return at;
  }

  private readElement(): void {
    const start = this.at;
    const depth = this.elements.length;
    const parent = this.elements.at(-1);
    NAME.lastIndex = start + 1;
    const name = NAME.exec(this.text)?.[0];
    if (name === undefined) throw new Problem(start, { is: 'noName' });
    if (!parent && this.hasElement) throw new Problem(start, { is: 'secondElement' });
    if (parent) parent.entries += 1;
    this.hasElement = true;
    this.at = NAME.lastIndex;
    this.readAttributes();
    TAG_END.lastIndex = this.at;
    const end = TAG_END.exec(this.text);
    if (!end) this.failInTag(start, name);
    this.at = TAG_END.lastIndex;
    if (end[1] === '') {
      const closing = this.endOfPlainContent();
      if (closing < 0) {
        const row = this.rows.add(start, this.at, depth);
        this.elements.push({ row, name, entries: 0 });
        return;
      }
      this.at = this.readClosingTag(closing, name);
    }
    this.rows.add(start, this.at, depth);
  }

  private readAttributes(): void {
    const names = new Set<string>();
    for (;;) {
      ATTRIBUTE.lastIndex = this.at;
      const found = ATTRIBUTE.exec(this.text);
      if (!found) return;
      const [all, name = '', assignment, value = found[4] ?? ''] = found;
      const start = this.at + all.indexOf(name);
      if (assignment === undefined) throw new Problem(start, { is: 'attribute', name });
      if (names.has(name)) throw new Problem(start, { is: 'twice', name });
      names.add(name);
      this.at = ATTRIBUTE.lastIndex;
      if (value.includes('&')) this.checkEntities(this.at - value.length - 1, this.at - 1);
    }
  }

  private failInTag(start: number, name: string): never {
    const rest = this.text.slice(this.at, this.at + 40).trim();
    if (rest === '' || rest.startsWith('<')) {
      throw new Problem(start, { is: 'openPart', name: `<${name}` });
    }
    throw new Problem(this.at, { is: 'attribute', name: rest.split(/[\s=>]/, 1)[0] ?? '' });
  }

  /** Where the content of an element ends if there is nothing but text in it, or else -1. */
  private endOfPlainContent(): number {
    const { text } = this;
    let at = this.at;
    for (;;) {
      const next = text.indexOf('<', at);
      if (next < 0) return -1;
      this.checkEntities(at, next);
      if (text.startsWith('</', next)) return next;
      const end = text.startsWith('<![CDATA[', next) ? text.indexOf(']]>', next) : -1;
      if (end < 0) return -1;
      at = end + 3;
    }
  }

  private closeElement(): void {
    const start = this.at;
    const element = this.elements.pop();
    if (!element) {
      CLOSING_TAG.lastIndex = start;
      const name = CLOSING_TAG.exec(this.text)?.[1] ?? '';
      throw new Problem(start, { is: 'wrongEnd', name });
    }
    this.at = this.readClosingTag(start, element.name);
    const row = this.rows.add(start, this.at, this.elements.length);
    this.rows.close(element.row, row, element.entries);
  }

  private readClosingTag(start: number, name: string): number {
    CLOSING_TAG.lastIndex = start;
    if (CLOSING_TAG.exec(this.text)?.[1] !== name) {
      throw new Problem(start, { is: 'openElement', name });
    }
    return CLOSING_TAG.lastIndex;
  }

  private checkEntities(from: number, to: number): void {
    for (let at = this.nextAmpersand(from); at < to; at = this.nextAmpersand(at + 1)) {
      ENTITY.lastIndex = at;
      const found = ENTITY.exec(this.text);
      if (!found) throw new Problem(at, { is: 'ampersand' });
      const [entity, name] = found;
      if (name !== undefined && !this.hasType && !KNOWN_ENTITIES.has(name)) {
        throw new Problem(at, { is: 'entity', name: entity });
      }
    }
  }

  private nextAmpersand(from: number): number {
    if (this.ampersand < from) {
      const next = this.text.indexOf('&', from);
      this.ampersand = next < 0 ? Infinity : next;
    }
    return this.ampersand;
  }

  private trimmed(from: number, to: number): [number, number] {
    while (from < to && SPACE.test(this.text.charAt(from))) from += 1;
    while (to > from && SPACE.test(this.text.charAt(to - 1))) to -= 1;
    return [from, to];
  }
}
