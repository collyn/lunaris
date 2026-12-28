# Developing Lunaris

How Lunaris is built, and how to run it from source.

[← Back to the README](../README.md)

## Architecture

```
┌──────────────────┐                      ┌──────────────────────┐                     ┌──────────────┐
│   Web Client     │◄────── WebRTC ──────►│   Central Server     │◄── WebRTC ────────►│ Host Agent   │
│   (React)        │   Video/Audio/Input   │   (Rust / Axum)      │    Signaling        │ + lunaris-   │
│                  │                       │   + API              │                      │   media      │
├──────────────────┤                       └──────────────────────┘                      └──────────────┘
│  Desktop Client  │
│  (Qt6/QML/Rust)  │
└──────────────────┘
```

| Component | Tech Stack | Role |
|---|---|---|
| **Central Server** | Rust, Axum, SQLite, WebRTC | API server, WebSocket signaling |
| **Web Client** | React, TypeScript, Vite | Dashboard + in-browser stream viewer |
| **Desktop Client** | Rust, Qt6/QML, FFmpeg, cpal | Native client with hardware video decoding and raw input |
| **Host Agent** | Rust (command line / service, no GUI) | Runs on the remote host; manages streaming via lunaris-media; managed from the web |
| **Approval helper** | Rust, Qt6/QML (optional tray) | Lets the person at the host accept connections made without the password |
| **lunaris-media** | Rust | Screen capture, GPU encoding, and audio capture library |
| **Common** | Rust | Shared types and protocol definitions |

## Building from source

### Prerequisites

- **Rust** 1.75+ (with `cargo`)
- **Node.js** 20+ and npm
- **FFmpeg** libraries (for the native desktop client)
- **Qt6** (for the QML desktop client)

### Run it

```bash
# Clone the repository
git clone https://github.com/collyn/lunaris.git
cd lunaris

# Terminal 1 — Start the backend server
cargo run --manifest-path server/Cargo.toml --bin server

# Terminal 2 — Start the web frontend dev server
cd web && npm install && npm run dev

# Open http://localhost:5173 in your browser
```

## Project structure

```
lunaris/
├── server/                 # lunaris-server — API, signaling, TURN relay, web client (embedded)
│   └── src/
│       ├── main.rs, lib.rs     # Command line (run, install, import, ...) and HTTP routes
│       ├── signaling.rs        # WebSocket signaling for agents and clients
│       ├── auth.rs, mfa.rs     # Sign-in (JWT), two-factor
│       ├── link_tickets.rs     # One-time tickets for the client's lunaris:// links
│       ├── db.rs               # SQLite database
│       ├── gateway.rs          # The server's own gateway agent (RustDesk, Sunshine, RDP, VNC)
│       ├── service.rs, takeover.rs  # The system service, and taking over a server run by hand
│       └── install/            # The one-line agent installers
│
├── agent/                  # lunaris-agent — capture, encode, input, sessions (no GUI)
│   └── src/
│       ├── main.rs, lib.rs     # The program, server and session logic
│       ├── bridge.rs           # WebRTC session of one viewer
│       ├── media_hub.rs        # One capture and encoder per screen, shared by its viewers
│       ├── direct.rs           # Direct connections (no server)
│       ├── connector/          # Other computers shown through the agent (RustDesk, Sunshine, RDP, VNC)
│       └── rustdesk/           # RustDesk clients connecting to this computer
│
├── web/                    # React frontend — dashboard and stream viewer
│   └── src/
│       ├── App.tsx             # Dashboard (sign-in, computers, settings, admin pages)
│       └── components/
│           └── StreamPlayer.tsx    # WebRTC stream viewer
│
├── client-qml/             # The Lunaris client (lunaris-client): the Qt6/QML stream window, hardware decoding
├── client-desktop/         # Its program (a separate crate: Qt's static QML plugin must link after the library)
├── approval-channel/       # Local channel between the agent (daemon) and the approval helper
├── approval-helper/        # lunaris-approval-helper: optional Qt tray that accepts connections
├── common/                 # Shared types and protocol messages
├── updater/                # Releases: updates of the client, the agent's restart, signature checks
├── connectors/template/    # Template for an external connector program
├── scripts/                # Packaging (deb, rpm, Arch, AppImage, Windows), host setup, branding
├── docs/                   # Design notes
└── Cargo.toml              # Rust workspace
```

## The web page and the app

Both do the same for a person, so a function made in one is made in the other
in the same change. `python3 scripts/parity.py` compares them: the server
addresses each one uses, the session messages each one knows, and what the web
page keeps as settings. It reads the code itself, and the "Web and app" check
runs it on every push. When only one of them has something, the check fails
until the other has it too or `scripts/parity.json` says why not (`only`) or
that it is still to be made (`todo`). `--list` prints what is still to be made.

It cannot see a button that talks to nothing (a filter, a layout): those are
compared by eye.

## Data flow

## Session Negotiation

```
Web Client                    Central Server                  Host Agent
    │                              │                                │
    ├── Request connection ───────►│                                │
    │                              ├── Wake / prepare ─────────────►│
    │                              │◄── Ready ─────────────────────┤
    │◄── SDP / ICE ───────────────┤                                │
    │                              │                                │
    │◄══════════ WebRTC Handshake (via STUN/TURN if needed) ═══════►│
```

## Streaming

- **Video/Audio:** lunaris-media (H.264/HEVC encode) → WebRTC RTP → Client (GPU decode and render)
- **Input:** Client (mouse/keyboard events) → WebRTC Data Channel → Host Agent → Host OS
