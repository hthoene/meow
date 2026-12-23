import assert from 'node:assert/strict';
import { test } from 'node:test';

import { LANGUAGES } from '../language.ts';
import type { PageProblem } from '../protocol.ts';
import { describe } from './look.ts';

const look = (problem: PageProblem) => describe(problem, LANGUAGES.en);

test('only unsafe websites that Chromium lets through offer to continue', () => {
  const flaw = { type: 'unknownIssuer' } as const;
  assert.equal(look({ type: 'certificate', flaw, canContinue: true }).canContinue, true);
  const strict = look({ type: 'certificate', flaw, canContinue: false });
  assert.equal(strict.canContinue, false);
  assert.equal(strict.note, LANGUAGES.en.noException);
  assert.equal(look({ type: 'offline' }).canContinue, undefined);
});
