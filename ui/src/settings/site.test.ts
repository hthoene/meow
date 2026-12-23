import assert from 'node:assert/strict';
import { test } from 'node:test';
import { isDnsServer, isSearchAddress, parseSite } from './site.ts';

test('a pasted address becomes an exception for its site', () => {
  assert.equal(parseSite('https://www.Example.org/a?b#c'), 'example.org');
  assert.equal(parseSite(' shop.example.org:8443 '), 'shop.example.org');
  assert.equal(parseSite('*.example.org'), 'example.org');
  assert.equal(parseSite('münchen.example'), 'xn--mnchen-3ya.example');
  assert.equal(parseSite('192.168.0.1'), '192.168.0.1');
});

test('text without a site is rejected', () => {
  for (const input of ['', 'two words', 'file:///tmp', '*', '[::1]']) {
    assert.equal(parseSite(input), null, input);
  }
});

test('a DNS server needs a secure address', () => {
  assert.ok(isDnsServer('https://dns.example/dns-query{?dns}'));
  for (const input of ['', 'dns.example', 'http://dns.example', 'https://', 'https://a b']) {
    assert.ok(!isDnsServer(input), input);
  }
});

void test('a search address has a place for the terms behind the website', () => {
  for (const input of ['https://www.search.example/find?q=%s&x', 'http://nas:8080/%s']) {
    assert.ok(isSearchAddress(input), input);
  }
  for (const input of [
    '',
    'search.example/?q=%s',
    'https://search.example/?q=',
    'https://%s.example/',
    'https:///?q=%s',
    'https://search.example/?q=%s a',
  ]) {
    assert.ok(!isSearchAddress(input), input);
  }
});
