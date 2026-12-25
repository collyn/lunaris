import test from 'node:test';
import assert from 'node:assert/strict';
import { offerWithoutAvSync } from '../src/avSync.ts';

const offer = [
  'v=0', 'o=- 1 1 IN IP4 0.0.0.0', 's=-', 't=0 0', 'a=msid-semantic:WMS *',
  'm=video 9 UDP/TLS/RTP/SAVPF 96', 'a=mid:0', 'a=msid:lunaris video', 'a=ssrc:111 msid:lunaris video',
  'm=audio 9 UDP/TLS/RTP/SAVPF 111', 'a=mid:1', 'a=msid:lunaris audio', 'a=ssrc:222 msid:lunaris audio',
  'm=application 9 UDP/DTLS/SCTP webrtc-datachannel', 'a=mid:2', '',
].join('\r\n');

test('the sound gets a stream of its own, the picture keeps its own', () => {
  const out = offerWithoutAvSync(offer);
  assert.match(out, /^a=msid:lunaris video\r$/m);
  assert.match(out, /^a=ssrc:111 msid:lunaris video\r$/m);
  assert.match(out, /^a=msid:lunaris-sound audio\r$/m);
  assert.match(out, /^a=ssrc:222 msid:lunaris-sound audio\r$/m);
  // Nothing else changes.
  assert.equal(out.replace(/lunaris-sound/g, 'lunaris'), offer);
});

test('an offer without msid, or a sound without a stream, is left as it is', () => {
  const bare = offer.replace(/^a=(ssrc:\d+ )?msid:.*\r\n/gm, '');
  assert.equal(offerWithoutAvSync(bare), bare);
  const noStream = offer.replace('a=msid:lunaris audio', 'a=msid:- audio');
  assert.match(offerWithoutAvSync(noStream), /^a=msid:- audio\r$/m);
});
