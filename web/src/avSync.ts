// The picture never waits for the sound.
//
// The agent puts its video and sound tracks in one stream (`a=msid:lunaris
// video` and `a=msid:lunaris audio`), and a browser plays the tracks of one
// stream in sync: when the sound's jitter buffer holds more (a lost packet
// asked for again, a burst of jitter), the picture is held back to match it.
// For remote control the picture comes first, so the sound is given a stream
// of its own before the offer is applied: then nothing ties the two.

/** The stream id the sound is moved to. */
const SOUND_STREAM_SUFFIX = '-sound';

/**
 * The offer with every sound section's msid in a stream of its own (the msid
 * attribute and the old `a=ssrc:<n> msid:` form). Video sections, and an offer
 * without msid, are left as they are.
 */
export function offerWithoutAvSync(offerSdp: string): string {
  return offerSdp
    .split(/(?=^m=)/m)
    .map(section => {
      if (!/^m=audio /.test(section)) return section;
      return section
        .replace(/^(a=msid:)(\S+)( \S+)?$/gm, (_l, head: string, stream: string, track = '') =>
          stream === '-' ? `${head}${stream}${track}` : `${head}${stream}${SOUND_STREAM_SUFFIX}${track}`)
        .replace(/^(a=ssrc:\d+ msid:)(\S+)( \S+)?$/gm, (_l, head: string, stream: string, track = '') =>
          `${head}${stream}${SOUND_STREAM_SUFFIX}${track}`);
    })
    .join('');
}
