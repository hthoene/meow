import assert from 'node:assert/strict';
import { test } from 'node:test';
import { formatOf } from './document-kind.ts';
import { readLines } from './read-lines.ts';
import { findAll, firstFrom } from './search.ts';
import { jsonTokens, xmlTokens, type Tokenizer } from './tokens.ts';

function tokens(tokenizer: Tokenizer, text: string): string[] {
  return tokenizer(text, 0, text.length).map(({ from, to, kind, isApart, link }) =>
    [isApart ? '_' : '', text.slice(from, to), ' ', kind, link ? ` ${link}` : ''].join(''),
  );
}

test('JSON has names and values', () => {
  assert.deepEqual(tokens(jsonTokens, '"a\\"b" :true,'), [
    '"a\\"b" name',
    ': punctuation',
    '_true word',
    ', punctuation',
  ]);
});

test('only addresses of websites become links', () => {
  const links = (tokenizer: Tokenizer, text: string) =>
    tokenizer(text, 0, text.length).flatMap(({ link }) => link ?? []);
  assert.deepEqual(links(jsonTokens, '"https:\\/\\/a.example\\/b"'), ['https://a.example/b']);
  assert.deepEqual(links(jsonTokens, '"javascript:alert(1)"'), []);
  assert.deepEqual(links(jsonTokens, '"see https://a.example"'), []);
  assert.deepEqual(
    links(xmlTokens, '<a xmlns="http://a.example/" b="http://b.example/?c&amp;d"/>'),
    ['http://b.example/?c&d'],
  );
  assert.deepEqual(links(xmlTokens, '<a> https://a.example </a>'), ['https://a.example']);
});

test('tags are divided into names and attributes', () => {
  assert.deepEqual(tokens(xmlTokens, `<a  b = "1">x</a>`), [
    '< punctuation',
    'a name',
    '_b attribute',
    '= punctuation',
    '"1" string',
    '> punctuation',
    'x content',
    '</ punctuation',
    'a name',
    '> punctuation',
  ]);
  assert.deepEqual(tokens(xmlTokens, '<a />'), ['< punctuation', 'a name', '/> punctuation']);
});

test('the original text keeps its lines', () => {
  const text = `{\r\n    "a": 1\n\n${'x'.repeat(9000)}`;
  const rows = readLines(text);
  const parts = Array.from({ length: rows.length }, (_, row) => [
    rows.number(row),
    rows.depth(row),
    rows.end(row) - rows.start(row),
  ]);
  assert.deepEqual(parts, [
    [1, 0, 1],
    [2, 2, 6],
    [3, 0, 0],
    [4, 0, 4000],
    [0, 0, 4000],
    [0, 0, 1000],
  ]);
});

test('the search ignores case and the kind of space', () => {
  const text = '{"City":"Vienna","n":\n1, "x":"VIENNA (a.b)"}';
  const found = (wanted: string) => {
    const { starts, ends } = findAll(text, wanted);
    return Array.from(starts, (start, hit) => text.slice(start, ends[hit]));
  };
  assert.deepEqual(found('vienna'), ['Vienna', 'VIENNA']);
  assert.deepEqual(found('"n": 1'), ['"n":\n1']);
  assert.deepEqual(found('"city": "vienna"'), ['"City":"Vienna"']);
  assert.deepEqual(found('a.b)'), ['a.b)']);
  assert.deepEqual(found(' '), []);
  assert.equal(firstFrom(Uint32Array.of(2, 5, 9), 5), 1);
  assert.equal(firstFrom(Uint32Array.of(2, 5, 9), 10), 3);
});

test('the format follows the type, or the address of plain text', () => {
  assert.equal(formatOf('application/geo+json', 'https://a.example/x.xml'), 'JSON');
  assert.equal(formatOf('application/xml', 'https://a.example/feed'), 'XML');
  assert.equal(formatOf('text/plain', 'https://a.example/B.XML?c=.json'), 'XML');
  assert.equal(formatOf('text/plain', 'file:///a/b.json'), 'JSON');
});
