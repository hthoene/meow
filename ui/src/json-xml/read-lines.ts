/** The rows of a document as its author wrote them: the lines of its text. */

import { Rows } from './rows.ts';

/** A longer line continues in further rows, because only whole rows are drawn. */
const LONGEST_ROW = 4000;
const INDENT = /[ \t]*/y;
/** How wide a tab is, in columns. */
const TAB = 4;

export function readLines(text: string): Rows {
  const rows = new Rows();
  const numbers: number[] = [];
  let number = 0;
  for (let start = 0; start <= text.length;) {
    let end = text.indexOf('\n', start);
    if (end < 0) end = text.length;
    number += 1;
    INDENT.lastIndex = start;
    INDENT.test(text);
    const content = Math.min(INDENT.lastIndex, end);
    // Two columns are one step, like in the coloured view.
    const depth = columns(text, start, content) / 2;
    const last = text.charAt(end - 1) === '\r' && end > content ? end - 1 : end;
    let from = content;
    do {
      const to = Math.min(from + LONGEST_ROW, last);
      rows.add(from, to, depth);
      numbers.push(from === content ? number : 0);
      from = to;
    } while (from < last);
    start = end + 1;
  }
  rows.numbers = Uint32Array.from(numbers);
  return rows;
}

function columns(text: string, from: number, to: number): number {
  let count = 0;
  for (let at = from; at < to; at += 1) count += text.charAt(at) === '\t' ? TAB : 1;
  return count;
}
