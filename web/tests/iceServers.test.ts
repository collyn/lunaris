import { test } from 'node:test';
import { selectedCandidatePair } from '../src/streamStats.ts';
import assert from 'node:assert/strict';
import { acceptRemoteCandidate, addressNetwork, candidateFacts, connectionPath, parseConnectionPath, pathRtcConfig, hasAddressDiscovery, iceKind, iceUrls, iceUrlsProblem, sortEntries, withExtraServers, type IceServerEntry } from '../src/iceServers.ts';

test('an entry is TURN when any address relays', () => {
  assert.equal(iceKind('stun:a.example:3478'), 'stun');
  assert.equal(iceKind('stun:a, turn:b'), 'turn');
  assert.equal(iceKind('TURNS:b:5349'), 'turn');
});

test('addresses are split and checked', () => {
  assert.deepEqual(iceUrls(' stun:a ,, turn:b '), ['stun:a', 'turn:b']);
  assert.equal(iceUrlsProblem('turn:t.example:3478, stuns:s.example'), null);
  assert.equal(iceUrlsProblem(''), 'Server URL is required');
  assert.match(iceUrlsProblem('http://x')!, /must start with/);
  assert.match(iceUrlsProblem('turn:')!, /must start with/);
  assert.equal(iceUrlsProblem('turn:a b'), 'An address cannot contain spaces');
});

const entry = (id: string, enabled: boolean, preset: string | null = null, created_at = '2026-01-01'): IceServerEntry =>
  ({ id, urls: 'stun:x', enabled, preset, created_at });

test('peers need at least one entry on, or the built-in relay', () => {
  assert.equal(hasAddressDiscovery([entry('a', false), entry('b', false)], false), false);
  assert.equal(hasAddressDiscovery([entry('a', false), entry('b', true)], false), true);
  assert.equal(hasAddressDiscovery([], true), true);
});

test('presets come first, then the newest of the rest', () => {
  const sorted = sortEntries([
    entry('old', true, null, '2026-01-01'),
    entry('cf', true, 'cloudflare'),
    entry('new', true, null, '2026-03-01'),
    entry('g', false, 'google'),
  ]);
  assert.deepEqual(sorted.map((e) => e.id), ['cf', 'g', 'new', 'old']);
});


test('addresses are told LAN, Tailscale or internet', () => {
  assert.equal(addressNetwork('192.168.10.69'), 'lan');
  assert.equal(addressNetwork('10.0.0.5'), 'lan');
  assert.equal(addressNetwork('172.22.0.4'), 'lan');
  assert.equal(addressNetwork('172.32.0.4'), 'internet');
  assert.equal(addressNetwork('100.101.102.103'), 'tailscale');
  assert.equal(addressNetwork('100.128.0.1'), 'internet');
  assert.equal(addressNetwork('fd7a:115c:a1e0::1'), 'tailscale');
  assert.equal(addressNetwork('[fe80::1]'), 'lan');
  assert.equal(addressNetwork('fd12:3456::1'), 'lan');
  assert.equal(addressNetwork('2001:db8::1'), 'internet');
  assert.equal(addressNetwork('8.8.8.8'), 'internet');
  assert.equal(addressNetwork('127.0.0.1'), 'local');
  assert.equal(addressNetwork('3f2a1b-uuid.local'), 'lan');
  assert.equal(addressNetwork('300.1.1.1'), 'internet');
});

test('the path is the relay, or the network of the other end', () => {
  assert.deepEqual(connectionPath({ candidateType: 'host' }, { candidateType: 'host', address: '192.168.1.5' }), { kind: 'lan' });
  assert.deepEqual(connectionPath({ candidateType: 'host' }, { candidateType: 'prflx', address: '100.90.1.2' }), { kind: 'tailscale' });
  assert.deepEqual(connectionPath({ candidateType: 'srflx' }, { candidateType: 'srflx', address: '203.0.113.9' }), { kind: 'internet', stun: true });
  assert.deepEqual(connectionPath({ candidateType: 'host' }, { candidateType: 'host', address: '203.0.113.9' }), { kind: 'internet' });
  assert.deepEqual(
    connectionPath({ candidateType: 'relay', url: 'turn:relay.example.com:3478?transport=udp' }, { candidateType: 'host', address: '10.0.0.2' }),
    { kind: 'relay', via: 'relay.example.com' },
  );
  assert.deepEqual(connectionPath({ candidateType: 'host' }, { candidateType: 'relay', address: '198.51.100.1' }), { kind: 'relay' });
});


test('the pair in use is found as Chrome and Firefox name it', () => {
  const pairs = [
    { type: 'candidate-pair', id: 'p1', nominated: true, state: 'succeeded' },
    { type: 'candidate-pair', id: 'p2' },
  ];
  // Chrome: on the transport; `selected` is not set.
  assert.equal(selectedCandidatePair([...pairs, { type: 'transport', selectedCandidatePairId: 'p2' }]).id, 'p2');
  // Firefox: marked.
  assert.equal(selectedCandidatePair([{ type: 'candidate-pair', id: 'p3', selected: true }, ...pairs]).id, 'p3');
  // Else the nominated one that succeeded.
  assert.equal(selectedCandidatePair(pairs).id, 'p1');
  assert.equal(selectedCandidatePair([]), undefined);
});

test('each path asks for the servers it may use', () => {
  const handed = [
    { urls: ['stun:stun.cloudflare.com:3478'] },
    { urls: ['turn:relay.example:3478', 'stun:relay.example:3478'], username: 'u', credential: 'p' },
  ];
  assert.deepEqual(pathRtcConfig('auto', handed).iceTransportPolicy, 'all');
  assert.equal(pathRtcConfig('auto', handed).iceServers!.length, 2);
  assert.deepEqual(pathRtcConfig('lan', handed), { iceServers: [], iceTransportPolicy: 'all' });
  assert.deepEqual(pathRtcConfig('direct', handed).iceServers, [
    { urls: ['stun:stun.cloudflare.com:3478'] },
    { urls: ['stun:relay.example:3478'] },
  ]);
  assert.equal(pathRtcConfig('relay', handed).iceTransportPolicy, 'relay');
  // An older server that sends no list: public STUN.
  assert.equal(pathRtcConfig('auto', undefined).iceServers!.length, 2);
  // The administrator's empty list stays empty.
  assert.equal(pathRtcConfig('auto', []).iceServers!.length, 0);
});

test('the other computer\'s candidates are kept to the path', () => {
  const host = 'candidate:1 1 udp 2130706431 192.168.10.69 50000 typ host';
  const ts = 'candidate:2 1 udp 2130706431 100.90.1.2 50001 typ host';
  const srflx = 'candidate:3 1 udp 1694498815 203.0.113.9 50002 typ srflx raddr 0.0.0.0 rport 0';
  const relay = 'a=candidate:4 1 udp 16777215 198.51.100.1 50003 typ relay raddr 203.0.113.9 rport 1';
  assert.deepEqual(candidateFacts(relay), { address: '198.51.100.1', type: 'relay' });
  for (const c of [host, ts, srflx, relay]) assert.equal(acceptRemoteCandidate('auto', c), true);
  assert.deepEqual([host, ts, srflx, relay].map((c) => acceptRemoteCandidate('lan', c)), [true, true, false, false]);
  assert.deepEqual([host, ts, srflx, relay].map((c) => acceptRemoteCandidate('direct', c)), [true, true, true, false]);
  assert.equal(acceptRemoteCandidate('relay', host), true);
});

test('stored paths are read back, anything else is not', () => {
  assert.equal(parseConnectionPath('lan'), 'lan');
  assert.equal(parseConnectionPath('relay'), 'relay');
  assert.equal(parseConnectionPath('vpn'), null);
  assert.equal(parseConnectionPath(null), null);
});

test('withExtraServers leaves the list alone without extra servers', () => {
  assert.equal(withExtraServers(null, []), null);
  const handed = [{ urls: ['stun:a.example:3478'] }];
  assert.equal(withExtraServers(handed, undefined), handed);
});

test('withExtraServers adds a relay after the default STUN when nothing was handed over', () => {
  const relay = { urls: 'turn:relay.example:3478', username: 'u', credential: 'p' };
  const all = withExtraServers(undefined, [relay])!;
  assert.equal(all[all.length - 1], relay);
  assert.ok(all.some((s) => String(s.urls).startsWith('stun:stun.l.google.com')));
});

test('withExtraServers adds a relay after the servers handed over', () => {
  const handed = [{ urls: ['stun:a.example:3478'] }];
  const relay = { urls: 'turn:relay.example:3478' };
  assert.deepEqual(withExtraServers(handed, [relay]), [...handed, relay]);
});
