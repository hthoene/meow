function escapeTerm(term) {
  return term.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
}

export function highlightPattern(query) {
  if (typeof query === 'string') return new RegExp(`(${escapeTerm(query)})`, 'iu');

  const terms = [...new Set(query)].filter(Boolean).sort((a, b) => b.length - a.length);
  if (!terms.length) return /(?!)/iu;
  return new RegExp(`(${terms.map(escapeTerm).join('|')})`, 'iu');
}

export function foldAccents(text) {
  return foldWithOffsets(text);
}

function foldWithOffsets(text, offsets) {
  let folded = '';
  let index = 0;
  for (const character of text) {
    const base = character.normalize('NFD').replace(/(?=\p{M})\p{Diacritic}/gu, '');
    // Keep multi-letter decompositions intact so matches never divide a source character.
    folded += [...base].length > 1 ? character : base;
    index += character.length;
    // A separate accent extends the preceding character's original UTF-16 range.
    if (offsets) offsets[folded.length] = index;
  }
  return folded;
}

export function createHighlightMatcher(query, { ignoreAccents = false } = {}) {
  const prepare = (text) => (ignoreAccents ? foldAccents(text) : text);
  const phrase = typeof query === 'string';
  const terms = phrase ? prepare(query) : query.map(prepare);
  const pattern = highlightPattern(terms || []);
  // Look ahead for arrays so a later term can extend the longest match at an earlier start.
  const matches = new RegExp(phrase ? pattern.source : `(?=${pattern.source})`, 'giu');

  return {
    test: (text) => pattern.test(prepare(text)),
    split: (text) => splitMatches(text, matches, ignoreAccents),
  };
}

export function splitHighlights(text, query, options) {
  return createHighlightMatcher(query, options).split(text);
}

function splitMatches(text, matches, ignoreAccents) {
  const offsets = ignoreAccents ? [0] : undefined;
  const source = ignoreAccents ? foldWithOffsets(text, offsets) : text;
  const parts = [];
  let start = 0;
  let end = 0;
  for (const match of source.matchAll(matches)) {
    const index = offsets ? offsets[match.index] : match.index;
    const limit = match.index + match[1].length;
    if (index >= end) {
      if (end > start) parts.push({ text: text.slice(start, end), match: true });
      parts.push({ text: text.slice(end, index), match: false });
      start = index;
    }
    end = Math.max(end, offsets ? offsets[limit] : limit);
  }
  if (end > start) parts.push({ text: text.slice(start, end), match: true });
  parts.push({ text: text.slice(end), match: false });
  return parts;
}
