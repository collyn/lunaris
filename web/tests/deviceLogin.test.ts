import { test } from 'node:test';
import assert from 'node:assert/strict';
import { countdown, formatTypedCode, loginCodeFromUrl, normalizeLoginCode, parsePollAnswer, withoutLoginCode } from '../src/deviceLogin.ts';

test('codes are read as the server makes them', () => {
  assert.equal(normalizeLoginCode('bcdf ghjk'), 'BCDF-GHJK');
  assert.equal(normalizeLoginCode('BCDF-GHJK'), 'BCDF-GHJK');
  assert.equal(normalizeLoginCode('BCDF-GHJ'), null);
  assert.equal(normalizeLoginCode('ABCD-EFGH'), null);
  assert.equal(normalizeLoginCode(''), null);
});

test('a code is formatted while typed', () => {
  assert.equal(formatTypedCode('bc'), 'BC');
  assert.equal(formatTypedCode('bcdfg'), 'BCDF-G');
  assert.equal(formatTypedCode('bcdf-ghjkxx'), 'BCDF-GHJK');
});

test('the code of a link, and the link without it', () => {
  assert.equal(loginCodeFromUrl('?login_code=BCDF-GHJK'), 'BCDF-GHJK');
  assert.equal(loginCodeFromUrl('?x=1&login_code=bcdfghjk'), 'BCDF-GHJK');
  assert.equal(loginCodeFromUrl('?login_code=nope'), null);
  assert.equal(loginCodeFromUrl(''), null);
  assert.equal(withoutLoginCode('/', '?login_code=BCDF-GHJK', ''), '/');
  assert.equal(withoutLoginCode('/', '?a=1&login_code=X', '#h'), '/?a=1#h');
});

test('poll answers', () => {
  assert.deepEqual(parsePollAnswer({ status: 'waiting' }), { status: 'waiting' });
  assert.deepEqual(parsePollAnswer({ status: 'denied' }), { status: 'denied' });
  assert.deepEqual(parsePollAnswer({ status: 'denied', error: 'Needs two-step', code: 'two_factor_required' }), { status: 'denied', error: 'Needs two-step' });
  assert.deepEqual(parsePollAnswer({ status: 'denied', error: '' }), { status: 'denied' });
  assert.deepEqual(parsePollAnswer({ status: 'approved', token: 't', username: 'u', role: 'admin' }), { status: 'approved', token: 't', username: 'u', role: 'admin' });
  assert.deepEqual(parsePollAnswer({ status: 'approved' }), { status: 'expired' });
  assert.deepEqual(parsePollAnswer(null), { status: 'expired' });
  assert.equal(countdown(299), '4:59');
  assert.equal(countdown(-3), '0:00');
});
