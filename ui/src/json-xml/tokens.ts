/** What the text of a row consists of, for its colours and links. */

export type TokenKind =
  'attribute' | 'comment' | 'content' | 'name' | 'number' | 'punctuation' | 'string' | 'word';

export interface Token {
  from: number;
  to: number;
  kind: TokenKind;
  /** A space in front of it that the text may not have. */
  isApart?: boolean;
  /** Where it leads, only for addresses of websites. */
  link?: string;
}

export type Tokenizer = (text: string, from: number, to: number) => Token[];

const JSON_TOKEN = /"(?:[^"\\]|\\.)*"|[{}[\],:]|[^\s{}[\],:"]+/gy;
const JSON_SPACE = /\s+/y;
const XML_TAG = /<\/?[^\s/>]+/y;
const XML_ATTRIBUTE = /\s*([^\s=/>]+)\s*(=)\s*("[^"]*"|'[^']*')/y;
const XML_SPACE = /\s*/y;
const ENTITIES: Record<string, string> = {
  '&amp;': '&',
  '&lt;': '<',
  '&gt;': '>',
  '&quot;': '"',
  '&apos;': "'",
};

export const jsonTokens: Tokenizer = (text, from, to) => {
  const tokens: Token[] = [];
  let at = from;
  let isValue = false;
  while (at < to) {
    JSON_SPACE.lastIndex = at;
    if (JSON_SPACE.test(text)) at = JSON_SPACE.lastIndex;
    if (at >= to) break;
    const end = endOfJsonToken(text, at, to);
    const token: Token = { from: at, to: end, kind: jsonKind(text.charAt(at)) };
    if (isValue) token.isApart = true;
    isValue = text.charAt(at) === ':';
    const previous = tokens.at(-1);
    if (isValue && previous?.kind === 'string') {
      previous.kind = 'name';
      delete previous.link;
    } else if (token.kind === 'string') {
      addLink(token, jsonText(text.slice(at, end)));
    }
    tokens.push(token);
    at = end;
  }
  return tokens;
};

function endOfJsonToken(text: string, at: number, to: number): number {
  if (text.charAt(at) !== '"') {
    JSON_TOKEN.lastIndex = at;
    return JSON_TOKEN.test(text) ? Math.min(JSON_TOKEN.lastIndex, to) : at + 1;
  }
  // An expression would need too much memory for a text of several megabytes.
  for (
    let end = text.indexOf('"', at + 1);
    end >= 0 && end < to;
    end = text.indexOf('"', end + 1)
  ) {
    let backslashes = 0;
    while (text.charAt(end - 1 - backslashes) === '\\') backslashes += 1;
    if (backslashes % 2 === 0) return end + 1;
  }
  return to;
}

function jsonKind(first: string): TokenKind {
  if (first === '"') return 'string';
  if ('{}[],:'.includes(first)) return 'punctuation';
  return /[-\d]/.test(first) ? 'number' : 'word';
}

function jsonText(source: string): string {
  if (!source.startsWith('"http')) return '';
  try {
    return String(JSON.parse(source));
  } catch {
    return '';
  }
}

export const xmlTokens: Tokenizer = (text, from, to) => {
  if (text.charAt(from) !== '<') return [content(text, from, to)];
  if (/[!?]/.test(text.charAt(from + 1))) {
    const isRaw = text.startsWith('<![CDATA[', from);
    return [{ from, to, kind: isRaw ? 'content' : 'comment' }];
  }
  const tokens: Token[] = [];
  const at = addTag(tokens, text, from, to);
  const closing = text.lastIndexOf('</', to - 1);
  if (closing >= at) {
    if (closing > at) tokens.push(content(text, at, closing));
    addTag(tokens, text, closing, to);
  }
  return tokens;
};

/** Returns where the tag ends. */
function addTag(tokens: Token[], text: string, from: number, to: number): number {
  XML_TAG.lastIndex = from;
  XML_TAG.test(text);
  let at = Math.min(XML_TAG.lastIndex, to);
  const nameAt = from + (text.charAt(from + 1) === '/' ? 2 : 1);
  tokens.push({ from, to: nameAt, kind: 'punctuation' }, { from: nameAt, to: at, kind: 'name' });
  for (;;) {
    XML_ATTRIBUTE.lastIndex = at;
    const found = XML_ATTRIBUTE.exec(text);
    if (!found || XML_ATTRIBUTE.lastIndex > to) break;
    const [all, name = '', , value = ''] = found;
    const start = at + all.indexOf(name);
    const equals = text.indexOf('=', start + name.length);
    at = XML_ATTRIBUTE.lastIndex;
    const token: Token = { from: at - value.length, to: at, kind: 'string' };
    // The name of a kind of document only looks like an address.
    if (!name.startsWith('xmlns')) addLink(token, xmlText(value.slice(1, -1)));
    tokens.push(
      { from: start, to: start + name.length, kind: 'attribute', isApart: true },
      { from: equals, to: equals + 1, kind: 'punctuation' },
      token,
    );
  }
  XML_SPACE.lastIndex = at;
  XML_SPACE.test(text);
  const end = Math.min(text.indexOf('>', at) + 1 || to, to);
  tokens.push({ from: Math.min(XML_SPACE.lastIndex, end), to: end, kind: 'punctuation' });
  return end;
}

function content(text: string, from: number, to: number): Token {
  const token: Token = { from, to, kind: 'content' };
  addLink(token, xmlText(text.slice(from, Math.min(to, from + 4000))));
  return token;
}

function xmlText(source: string): string {
  return source.replace(/&(?:amp|lt|gt|quot|apos);/g, (entity) => ENTITIES[entity] ?? entity);
}

function addLink(token: Token, value: string): void {
  const address = value.trim();
  if (/^https?:\/\/[^\s"<>]+$/i.test(address) && URL.canParse(address)) token.link = address;
}

/** The original text has no colours. */
export const plainTokens: Tokenizer = (_, from, to) =>
  from < to ? [{ from, to, kind: 'content' }] : [];
