/** Which part of the text is selected. Folded parts and rows that are not drawn belong to it as well. */

import type { Sheet } from './sheet.ts';

export function selectedText(sheet: Sheet, text: string): string | null {
  const selection = getSelection();
  if (!selection || selection.isCollapsed || selection.rangeCount === 0) return null;
  const range = selection.getRangeAt(0);
  if (!range.intersectsNode(sheet.element)) return null;
  const pieces = sheet.pieces();
  const contains = (offset: number) => range.comparePoint(sheet.element, offset) === 0;
  let from = 0;
  if (!contains(0)) {
    const first = pieces.find(({ node }) => range.comparePoint(node, node.length) >= 0);
    if (!first) return null;
    from = first.from + (first.node === range.startContainer ? range.startOffset : 0);
  }
  let to = text.length;
  if (!contains(sheet.element.childNodes.length)) {
    const last = pieces.findLast(({ node }) => range.comparePoint(node, 0) <= 0);
    if (!last) return null;
    const isEnd = last.node === range.endContainer;
    to = last.from + (isEnd ? range.endOffset : last.node.length);
  }
  return from < to ? text.slice(from, to) : null;
}
