// A lost sound packet asked for again: the answer's `nack` line (src/audioNack.ts).
// Run: node --test tests/audioNack.test.ts
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { answerWithAudioNack } from '../src/audioNack.ts';

const sdp = (...lines: string[]) => [...lines, ''].join('\r\n');

const OFFER = sdp(
  'v=0',
  'm=video 9 UDP/TLS/RTP/SAVPF 96',
  'a=rtpmap:96 H264/90000',
  'a=rtcp-fb:96 nack',
  'a=rtcp-fb:96 nack pli',
  'm=audio 9 UDP/TLS/RTP/SAVPF 111',
  'a=rtpmap:111 opus/48000/2',
  'a=rtcp-fb:111 nack',
  'a=fmtp:111 minptime=10;useinbandfec=1',
);

// What Chrome answers: `nack` left out of the sound.
const ANSWER = sdp(
  'v=0',
  'm=video 9 UDP/TLS/RTP/SAVPF 96',
  'a=rtpmap:96 H264/90000',
  'a=rtcp-fb:96 nack',
  'a=rtcp-fb:96 nack pli',
  'm=audio 9 UDP/TLS/RTP/SAVPF 111',
  'a=rtpmap:111 opus/48000/2',
  'a=rtcp-fb:111 transport-cc',
  'a=fmtp:111 minptime=10;useinbandfec=1',
);

test('the answer takes nack for the sound the offer has it for', () => {
  const answer = answerWithAudioNack(OFFER, ANSWER);
  assert.equal(answer, ANSWER.replace('a=rtpmap:111 opus/48000/2\r\n', 'a=rtpmap:111 opus/48000/2\r\na=rtcp-fb:111 nack\r\n'));
  // Once only.
  assert.equal(answerWithAudioNack(OFFER, answer), answer);
});

test('an offer without it leaves the answer as the browser wrote it', () => {
  const old = OFFER.replace('a=rtcp-fb:111 nack\r\n', '');
  assert.equal(answerWithAudioNack(old, ANSWER), ANSWER);
  // `nack pli` on the picture is not `nack` on the sound.
  assert.equal(answerWithAudioNack(sdp('v=0', 'm=audio 9 UDP/TLS/RTP/SAVPF 111', 'a=rtpmap:111 opus/48000/2', 'a=rtcp-fb:111 nack pli'), ANSWER), ANSWER);
});

test('only the offered payload type, in a sound section that is taken', () => {
  const other = ANSWER.replaceAll('111', '109');
  assert.equal(answerWithAudioNack(OFFER, other), other);
  const refused = ANSWER.replace('m=audio 9 ', 'm=audio 0 ');
  assert.equal(answerWithAudioNack(OFFER, refused), refused);
  const videoOnly = sdp('v=0', 'm=video 9 UDP/TLS/RTP/SAVPF 96', 'a=rtpmap:96 H264/90000');
  assert.equal(answerWithAudioNack(OFFER, videoOnly), videoOnly);
});

test('line ends are kept', () => {
  const lf = ANSWER.replaceAll('\r\n', '\n');
  assert.equal(answerWithAudioNack(OFFER, lf), lf.replace('a=rtpmap:111 opus/48000/2\n', 'a=rtpmap:111 opus/48000/2\na=rtcp-fb:111 nack\n'));
});
