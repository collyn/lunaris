// The H.264 profile of an offer fitted to the browser (src/h264Offer.ts).
// Run: node --test tests/h264Offer.test.ts
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { answerForAgent, fitH264Offer, h264Profiles, refusesVideo } from '../src/h264Offer.ts';

const OFFER = [
  'v=0',
  'm=video 9 UDP/TLS/RTP/SAVPF 96',
  'a=rtpmap:96 H264/90000',
  'a=fmtp:96 level-asymmetry-allowed=1;packetization-mode=1;profile-level-id=42002a',
  'm=audio 9 UDP/TLS/RTP/SAVPF 111',
  '',
].join('\r\n');

const h264 = (id: string) => ({ mimeType: 'video/H264', sdpFmtpLine: `level-asymmetry-allowed=1;packetization-mode=1;profile-level-id=${id}` });

test('the profiles a browser decodes are read from its capabilities', () => {
  const caps = [h264('42E01F'), h264('640c1f'), h264('42e01f'), { mimeType: 'video/VP8' }, { mimeType: 'video/AV1', sdpFmtpLine: 'profile=0' }];
  assert.deepEqual(h264Profiles(caps), ['42e0', '640c']);
  assert.deepEqual(h264Profiles([]), []);
});

test('a browser with Constrained Baseline only gets the offer as that, and the agent its own profile back', () => {
  const fitted = fitH264Offer(OFFER, ['42e0', '640c']);
  assert.match(fitted.sdp, /profile-level-id=42e02a/);
  assert.doesNotMatch(fitted.sdp, /42002a/);
  assert.deepEqual(fitted.swapped, [{ from: '4200', to: '42e0' }]);
  // The browser answers with its own level; the agent gets Baseline again.
  const answer = OFFER.replace('42002a', '42e01f');
  assert.match(answerForAgent(answer, fitted.swapped), /profile-level-id=42001f/);
});

test('an offer is left alone when the browser decodes Baseline, or nothing is known of it', () => {
  for (const decodes of [['4200', '42e0', '6400'], [], ['640c']]) {
    const fitted = fitH264Offer(OFFER, decodes);
    assert.equal(fitted.sdp, OFFER);
    assert.deepEqual(fitted.swapped, []);
    assert.equal(answerForAgent(OFFER, fitted.swapped), OFFER);
  }
});

test('other profiles and codecs are not touched', () => {
  const offer = OFFER.replace('42002a', 'f4002a');
  assert.equal(fitH264Offer(offer, ['42e0']).sdp, offer);
  // An answer naming High is not turned into Baseline.
  const answer = OFFER.replace('42002a', '640c1f');
  assert.equal(answerForAgent(answer, [{ from: '4200', to: '42e0' }]), answer);
});

test('an answer that refuses the video is told from one that takes it', () => {
  assert.equal(refusesVideo(OFFER), false);
  assert.equal(refusesVideo(OFFER.replace('m=video 9 UDP/TLS/RTP/SAVPF 96', 'm=video 0 UDP/TLS/RTP/SAVPF 0')), true);
  assert.equal(refusesVideo('m=audio 0 UDP/TLS/RTP/SAVPF 0\r\n'), false);
});
