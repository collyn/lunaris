import { useEffect } from 'react';
import '../App.css';
import type { IdChannel } from '../idChannel';
import type { HandedServer } from '../iceServers';
import { StreamPlayer } from './StreamPlayer';

interface IdStreamProps {
  /** The open channel to the computer (idChannel.ts connectById). */
  channel: IdChannel;
  /** The computer's ID, 12 digits. */
  id: string;
  /** Shown as the computer's name (the ID, grouped). */
  name: string;
  /** Added to the message when the two computers cannot reach each other. */
  failureNote?: string;
  /** The session is over (keep it the same function across renders): `left` (the viewer ended it), `host` (the
   *  computer ended it: the person there, or a server), `failed` (the stream could not
   *  start or was lost, no try left), `closed` (the
   *  computer or the hub closed the channel), `protocol` (a record that did
   *  not open). */
  onEnd: (why: string) => void;
  /** The viewer's own STUN/TURN servers (a relay of its own): used by this
   *  browser only, never sent to the computer or the hub. */
  iceServers?: HandedServer[];
  /** The computer's system once it says (windows, linux, macos, …). */
  onHostOs?: (os: string) => void;
}

/** A stream of a computer reached by its ID (ID access): the session's
 *  signaling goes in the sealed channel, and only what an ID session has is
 *  offered. */
export function IdStream({ channel, id, name, failureNote, onEnd, iceServers, onHostOs }: IdStreamProps) {
  useEffect(() => channel.onClose(onEnd), [channel, onEnd]);
  return (
    <StreamPlayer
      hostId={id}
      hostName={name}
      token="id"
      appId={0}
      signaling={() => channel.socket()}
      idSession
      extraIceServers={iceServers}
      onHostOs={onHostOs}
      failureNote={failureNote}
      onBack={() => channel.close()}
      onGiveUp={() => channel.fail()}
    />
  );
}
