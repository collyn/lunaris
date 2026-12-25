// A lost sound packet asked for again.
//
// The agent offers its Opus sound with `a=rtcp-fb:<pt> nack`: it keeps what
// it sent and sends a packet again when asked. Chrome receives sound that way
// (its jitter buffer asks for what is missing, and counts it as `nackCount`)
// but leaves the line out of the answers it writes, which turns it off on both
// sides. So the line is put back in the answer before it is applied here and
// sent to the agent: only for a payload type the offer has it for, so an
// agent that does not send sound again gets the answer as the browser wrote it.

/** The sections of a session description: the session part, then one per `m=` line. */
function sections(sdp: string): string[] {
  return sdp.split(/(?=^m=)/m);
}

/** The Opus payload types of a sound section that take `nack`. */
function opusWithNack(section: string): string[] {
  const opus = [...section.matchAll(/^a=rtpmap:(\d+) opus\//gim)].map(m => m[1]);
  return opus.filter(pt => new RegExp(`^a=rtcp-fb:${pt} nack\\s*$`, 'm').test(section));
}

/**
 * The browser's answer, with `nack` for the sound the offer has it for.
 * Unchanged when the offer does not offer it, or the answer already has it.
 */
export function answerWithAudioNack(offerSdp: string, answerSdp: string): string {
  const offered = new Set(sections(offerSdp).filter(s => /^m=audio /.test(s)).flatMap(opusWithNack));
  if (offered.size === 0) return answerSdp;
  return sections(answerSdp).map(section => {
    if (!/^m=audio /.test(section) || /^m=audio 0 /.test(section)) return section;
    const has = new Set(opusWithNack(section));
    return section.replace(/^(a=rtpmap:(\d+) opus\/[^\r\n]*)(\r?\n)/gim, (line, rtpmap: string, pt: string, end: string) =>
      offered.has(pt) && !has.has(pt) ? `${rtpmap}${end}a=rtcp-fb:${pt} nack${end}` : line);
  }).join('');
}
