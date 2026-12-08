// The H.264 profile of an offer, fitted to what this browser decodes.
//
// The agent offers H.264 as Baseline (profile-level-id 4200xx). A desktop
// Chrome decodes Baseline; many phones (Safari on iOS, some Android
// browsers) list only Constrained Baseline (42e0xx), a subset of it, and a
// browser compares the profile exactly: it then refuses the whole video
// section (`m=video 0`). Such an answer also carries a second set of ICE
// credentials, which the agent's WebRTC library rejects
// (ErrSessionDescriptionConflictingIceUfrag): no connection at all.
//
// So the offer is rewritten to the Constrained Baseline this browser names,
// and the answer the agent gets says Baseline again, as it offered. The
// stream itself is not changed: the decoder reads the profile from the
// stream.

/** One profile swapped in the offer: the first four hex digits, both ways. */
export interface ProfileSwap { from: string; to: string }

const PROFILE = /profile-level-id=([0-9a-f]{4})([0-9a-f]{2})/gi;

/** The H.264 profiles (first four hex digits of profile-level-id, lower
 *  case) among a browser's receive capabilities. */
export function h264Profiles(codecs: { mimeType: string; sdpFmtpLine?: string }[]): string[] {
  const found = new Set<string>();
  for (const codec of codecs) {
    if (codec.mimeType.toLowerCase() !== 'video/h264') continue;
    const id = /profile-level-id=([0-9a-f]{4})[0-9a-f]{2}/i.exec(codec.sdpFmtpLine ?? '');
    if (id) found.add(id[1].toLowerCase());
  }
  return [...found];
}

// Constrained Baseline: profile_idc 0x42 with constraint_set1 (0x40).
const constrainedBaseline = (profile: string) =>
  profile.startsWith('42') && (parseInt(profile.slice(2), 16) & 0x40) !== 0;

/** The offer with Baseline turned into the Constrained Baseline this
 *  browser decodes, when it decodes that and not Baseline. Unchanged when
 *  nothing is known of the browser (`decodes` empty). */
export function fitH264Offer(offerSdp: string, decodes: string[]): { sdp: string; swapped: ProfileSwap[] } {
  const known = decodes.map(p => p.toLowerCase());
  const constrained = known.find(constrainedBaseline);
  const swapped: ProfileSwap[] = [];
  if (!constrained) return { sdp: offerSdp, swapped };
  const sdp = offerSdp.replace(PROFILE, (line, profile: string, level: string) => {
    const offered = profile.toLowerCase();
    if (offered !== '4200' || known.includes(offered)) return line;
    if (!swapped.some(s => s.from === offered)) swapped.push({ from: offered, to: constrained });
    return `profile-level-id=${constrained}${level}`;
  });
  return { sdp, swapped };
}

/** The answer as the agent has to get it: the profiles it offered. */
export function answerForAgent(answerSdp: string, swapped: ProfileSwap[]): string {
  if (swapped.length === 0) return answerSdp;
  return answerSdp.replace(PROFILE, (line, profile: string, level: string) => {
    const swap = swapped.find(s => s.to === profile.toLowerCase());
    return swap ? `profile-level-id=${swap.from}${level}` : line;
  });
}

/** Whether this answer refuses the video (the browser decodes none of the
 *  codecs offered). */
export function refusesVideo(answerSdp: string): boolean {
  return /^m=video 0 /m.test(answerSdp);
}
