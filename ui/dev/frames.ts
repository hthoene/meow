import type { UiCommand } from '../src/protocol.ts';

/** The interface gets the whole window only while the tabs are at the side. */
export function resize(
  bar: HTMLElement | null,
  page: HTMLElement | null,
  { height, left, right }: Extract<UiCommand, { type: 'resized' }>,
): void {
  const px = (value: number) => `${String(value)}px`;
  if (bar) bar.style.blockSize = left + right > 0 ? '100%' : px(height);
  if (!page) return;
  page.style.inset = `${px(height)} ${px(right)} 0 ${px(left)}`;
  page.style.inlineSize = `calc(100% - ${px(left + right)})`;
  page.style.blockSize = `calc(100% - ${px(height)})`;
}
