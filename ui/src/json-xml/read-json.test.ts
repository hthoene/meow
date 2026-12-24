import assert from 'node:assert/strict';
import { test } from 'node:test';
import { attempt, Problem } from './problem.ts';
import { readJson } from './read-json.ts';

function outline(text: string): string[] {
  const rows = readJson(text);
  return Array.from({ length: rows.length }, (_, row) => {
    const part = text.slice(rows.start(row), rows.end(row));
    const closing = rows.closing(row);
    const group = closing > 0 ? ` -> ${String(closing)} (${String(rows.entries(row))})` : '';
    return '  '.repeat(rows.depth(row)) + part + group;
  });
}

function problem(text: string): string {
  const result = attempt(() => readJson(text));
  assert.ok(result instanceof Problem, text);
  const { at, reason } = result;
  return `${String(at)} ${reason.is}${'name' in reason ? ` ${reason.name}` : ''}`;
}

test('every value gets a row and keeps its text', () => {
  const text = '{"id":12345678901234567890,"b": 1.50 ,"b":[ ],"list":[1e400,{"x":null}]}';
  assert.deepEqual(outline(text), [
    '{ -> 10 (4)',
    '  "id":12345678901234567890,',
    '  "b": 1.50 ,',
    '  "b":[ ],',
    '  "list":[ -> 9 (2)',
    '    1e400,',
    '    { -> 8 (1)',
    '      "x":null',
    '    }',
    '  ]',
    '}',
  ]);
});

test('a single value is a document', () => {
  assert.deepEqual(outline(' "a \\"b\\" \\u00fc" '), ['"a \\"b\\" \\u00fc"']);
  assert.deepEqual(outline('-0.5e+3'), ['-0.5e+3']);
  assert.deepEqual(outline('{}'), ['{}']);
});

test('deep groups do not overflow', () => {
  const depth = 200_000;
  assert.equal(readJson('['.repeat(depth) + '1' + ']'.repeat(depth)).length, 2 * depth + 1);
});

test('errors are found where they are', () => {
  assert.equal(problem(''), '0 empty');
  assert.equal(problem(' \n'), '0 empty');
  assert.equal(problem('{"price": ,"b":1}'), '10 noValue price');
  assert.equal(problem('{"price"}'), '8 noColon price');
  assert.equal(problem('[1 2]'), '3 noComma 2');
  assert.equal(problem('[1,]'), '2 extraComma');
  assert.equal(problem('{"a":1,}'), '6 extraComma');
  assert.equal(problem('{a:1}'), '1 quotes');
  assert.equal(problem('[undefined]'), '1 badValue undefined');
  assert.equal(problem('[01]'), '1 badValue 01');
  assert.equal(problem('["a\n"]'), '1 openText');
  assert.equal(problem('["a\tb"]'), '3 control');
  assert.equal(problem('["\\x"]'), '2 badEscape \\x');
  assert.equal(problem('{"a":[1'), '5 openGroup [');
  assert.equal(problem('{} {}'), '3 moreText');
  assert.equal(problem('<html>'), '0 badValue <html>');
});
