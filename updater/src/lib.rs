//! What the agent and the server share about Lunaris releases: the restart
//! of the agent (`lunaris-agent`, no window) when its program file is
//! replaced ([`restart`]), and for the server the latest release on GitHub
//! ([`release`]), the version comparison ([`version`]) and the Ed25519
//! check of a release's `SHA256SUMS` ([`verify`]): the "a new version
//! exists" notice and the one-line installer's checksums. (The client is
//! updated by its package or installer: it opens only from links.)

pub mod release;
pub mod restart;
pub mod verify;
pub mod version;

/// GitHub repository the releases come from.
pub const REPO: &str = "collyn/lunaris";
/// The latest stable release (GitHub leaves drafts and prereleases out).
pub const LATEST_RELEASE_API: &str = "https://api.github.com/repos/collyn/lunaris/releases/latest";
/// Where a person downloads a release by hand.
pub const RELEASES_PAGE: &str = "https://github.com/collyn/lunaris/releases/latest";
/// The release files on GitHub: `v<version>/<file>` under this address.
pub const DOWNLOAD_PREFIX: &str = "https://github.com/collyn/lunaris/releases/download/";
/// The same files, copied by CI to Lunadesk's storage (release.yml, "Copy to
/// R2"): asked first.
pub const MIRROR_PREFIX: &str = "https://lunadesk.net/download/lunaris/";
/// Where release files are downloaded from, in this order, and from nowhere
/// else. A source that fails in any way (also with files that do not check
/// out) is left for the next one: neither is trusted, the signature of
/// `SHA256SUMS` is ([`verify`]).
pub const DOWNLOAD_SOURCES: [&str; 2] = [MIRROR_PREFIX, DOWNLOAD_PREFIX];
/// Generic User-Agent: nothing about the user or the computer is sent.
pub const USER_AGENT: &str = "lunaris-updater";
/// This build's version (the workspace version, root Cargo.toml).
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
