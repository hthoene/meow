/** The entry of a menu that a key moves to, or `null` if the key does something else. */
export function entryAfter(key: string, current: number, names: string[]): number | null {
  const last = names.length - 1;
  switch (key) {
    case 'ArrowDown':
      return current >= last ? 0 : current + 1;
    case 'ArrowUp':
      return current <= 0 ? last : current - 1;
    case 'Home':
      return 0;
    case 'End':
      return last;
    default:
      return key.length === 1 && key !== ' ' ? entryStartingWith(key, current, names) : null;
  }
}

/** The next entry whose name starts with the letter. Pressing it again goes on to another one. */
function entryStartingWith(letter: string, current: number, names: string[]): number | null {
  const start = letter.toLocaleLowerCase();
  const order = names.map((_, offset) => (current + 1 + offset) % names.length);
  return order.find((index) => names[index]?.toLocaleLowerCase().startsWith(start)) ?? null;
}
