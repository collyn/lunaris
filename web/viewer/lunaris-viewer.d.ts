// Types of dist-viewer/lunaris-viewer.js (viewer/index.ts), for the page that
// embeds it (lunaris-space/web/src/vendor/lunaris-viewer).
import type { FC } from 'react';

export interface SignalingSocket {
  readonly readyState: number;
  send(text: string): void;
  close(): void;
}

export interface IdWasm {
  parseId(input: string): string | undefined;
}

export interface LoadedWasm extends IdWasm {
  displayId(id: string): string;
}

export declare class IdConnectError extends Error {
  readonly code: string;
}

export declare class IdChannel {
  readonly ice: string[];
  /** The computer's public key (hex): keep it for the next connection to this ID. */
  readonly agentKey: string;
  readonly open: boolean;
  socket(): SignalingSocket;
  onClose(listener: (why: string) => void): () => void;
  close(): void;
}

export interface ConnectOptions {
  hub: string;
  /** When someone is signed in; else `viewer` is needed. */
  ticket?: string;
  /** This page's own key (32 bytes) and the name shown at the computer. */
  viewer?: { secret: Uint8Array; name: string };
  id: string;
  password: string;
  /** The key kept from an earlier session with this ID: another one fails with `key_changed`. */
  knownKey?: string;
  wasm: IdWasm;
}

export declare const KEEPALIVE_MS: number;
export declare function connectById(opts: ConnectOptions): Promise<IdChannel>;
export declare function loadIdWasm(url: string): Promise<LoadedWasm>;
export declare function setPageLang(lang: 'en' | 'vi'): void;
export interface IceServer {
  urls: string[] | string;
  username?: string | null;
  credential?: string | null;
}

export declare const IdStream: FC<{
  channel: IdChannel;
  id: string;
  name: string;
  failureNote?: string;
  onEnd: (why: string) => void;
  /** The viewer's own STUN/TURN servers (a relay of its own): this browser only. */
  iceServers?: IceServer[];
  /** The computer's system once it says (windows, linux, macos, …). */
  onHostOs?: (os: string) => void;
}>;
