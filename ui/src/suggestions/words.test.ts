import assert from 'node:assert/strict';
import { test } from 'node:test';
import { shortAddress, splitWords } from './words.ts';

function matches(title: string, typed: string): string {
  const parts = splitWords(title, typed);
  return parts.map(({ text, match }) => (match ? `[${text}]` : text)).join('');
}

void test('only the beginnings of words are emphasised', () => {
  assert.equal(matches('Night train times', 'ti'), 'Night train [ti]mes');
  assert.equal(matches('Station Tickets', 'tick st'), '[St]ation [Tick]ets');
  assert.equal(matches('Über uns', 'üb'), '[Üb]er uns');
  assert.equal(matches('C++ (basics)', 'c++ (ba'), '[C++] ([ba]sics)');
  assert.equal(matches('Lamps', '  '), 'Lamps');
});

void test('addresses lose what they nearly all have in common', () => {
  assert.equal(shortAddress('https://www.lamps.example/'), 'lamps.example');
  assert.equal(shortAddress('https://lamps.example/a/'), 'lamps.example/a/');
  assert.equal(shortAddress('http://lamps.example/'), 'http://lamps.example/');
});
