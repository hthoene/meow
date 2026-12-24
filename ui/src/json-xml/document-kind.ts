/** Which of the two formats a document has. The browser decided already that it is one of them. */

export type Format = 'JSON' | 'XML';

export function formatOf(kind: string, address: string): Format {
  if (kind !== 'text/plain') return /[/+]xml$/.test(kind) ? 'XML' : 'JSON';
  return new URL(address).pathname.toLowerCase().endsWith('.xml') ? 'XML' : 'JSON';
}
