//! STUN and TURN servers handed to both ends of a WebRTC connection (the
//! admin page "TURN/STUN servers"): the ones an administrator added, and two
//! public STUN services to choose from (Google's, Cloudflare's), each on or
//! off. The relay the server runs itself is apart (turn.rs).

use sqlx::SqlitePool;

/// The public STUN services offered as presets: (preset name, row id, urls,
/// on by default). Cloudflare's answered fastest from here (24 ms against
/// Google's 45 ms), so it is the default; Google's is there to add.
pub const PRESETS: [(&str, &str, &str, bool); 2] = [
    ("cloudflare", "preset-cloudflare-stun", "stun:stun.cloudflare.com:3478", true),
    (
        "google",
        "preset-google-stun",
        "stun:stun.l.google.com:19302,stun:stun1.l.google.com:19302",
        false,
    ),
];

/// Longest list of addresses one entry may hold.
const MAX_URLS_LEN: usize = 1024;

/// The addresses of an entry, checked (pure): comma-separated `stun:`,
/// `stuns:`, `turn:` or `turns:` URIs without spaces. Returns them joined
/// with ", " as stored.
pub fn normalize_urls(urls: &str) -> Result<String, &'static str> {
    if urls.len() > MAX_URLS_LEN {
        return Err("The address list is too long");
    }
    let list: Vec<&str> = urls.split(',').map(str::trim).filter(|u| !u.is_empty()).collect();
    if list.is_empty() {
        return Err("URL cannot be empty");
    }
    for url in &list {
        let scheme_ok = ["stun:", "stuns:", "turn:", "turns:"]
            .iter()
            .any(|s| url.len() > s.len() && url[..s.len()].eq_ignore_ascii_case(s));
        if !scheme_ok {
            return Err("The address must start with stun:, turn: or turns: (e.g. turn:turn.example.com:3478)");
        }
        if url.chars().any(|c| c.is_whitespace() || c.is_control()) {
            return Err("An address cannot contain spaces");
        }
    }
    Ok(list.join(", "))
}

/// Adds the `enabled` and `preset` columns and the presets (once). Where the
/// server used public STUN by itself (no entry of the administrator's) the
/// default preset is on (Cloudflare's); where an administrator had set
/// servers, both start off, so those servers alone stay in use.
pub async fn migrate(pool: &SqlitePool) -> Result<(), sqlx::Error> {
    let columns: Vec<String> = sqlx::query_scalar("SELECT name FROM pragma_table_info('turn_servers')")
        .fetch_all(pool)
        .await?;
    if !columns.iter().any(|c| c == "enabled") {
        sqlx::query("ALTER TABLE turn_servers ADD COLUMN enabled INTEGER NOT NULL DEFAULT 1;")
            .execute(pool)
            .await?;
    }
    if !columns.iter().any(|c| c == "preset") {
        let custom: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM turn_servers").fetch_one(pool).await?;
        sqlx::query("ALTER TABLE turn_servers ADD COLUMN preset TEXT;").execute(pool).await?;
        for (preset, id, urls, default_on) in PRESETS {
            let on = custom == 0 && default_on;
            sqlx::query(
                "INSERT OR IGNORE INTO turn_servers (id, urls, username, credential, enabled, preset) VALUES (?, ?, NULL, NULL, ?, ?)",
            )
            .bind(id)
            .bind(urls)
            .bind(on)
            .bind(preset)
            .execute(pool)
            .await?;
        }
    }
    Ok(())
}

/// The entries that are on, as handed to the peers.
pub async fn enabled(pool: &SqlitePool) -> Vec<common::RtcIceServer> {
    let rows: Result<Vec<(String, Option<String>, Option<String>)>, _> = sqlx::query_as(
        "SELECT urls, username, credential FROM turn_servers WHERE enabled = 1 ORDER BY preset IS NULL, created_at",
    )
    .fetch_all(pool)
    .await;
    match rows {
        Ok(rows) => rows
            .into_iter()
            .map(|(urls, username, credential)| common::RtcIceServer {
                urls: urls.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect(),
                username: username.filter(|s| !s.is_empty()),
                credential: credential.filter(|s| !s.is_empty()),
            })
            .collect(),
        Err(e) => {
            tracing::error!("Cannot read the STUN/TURN servers: {}", e);
            Vec::new()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_are_checked_and_tidied() {
        assert_eq!(
            normalize_urls(" turn:a.example:3478 ,turns:a.example:5349,, "),
            Ok("turn:a.example:3478, turns:a.example:5349".into())
        );
        assert_eq!(normalize_urls("STUN:stun.example:3478"), Ok("STUN:stun.example:3478".into()));
        assert!(normalize_urls("").is_err());
        assert!(normalize_urls(" , ").is_err());
        assert!(normalize_urls("http://example.com").is_err());
        assert!(normalize_urls("turn:").is_err());
        assert!(normalize_urls("turn:a b").is_err());
        assert!(normalize_urls(&"turn:x,".repeat(200)).is_err());
    }

    async fn pool() -> SqlitePool {
        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        sqlx::query(
            "CREATE TABLE turn_servers (id TEXT PRIMARY KEY, urls TEXT NOT NULL, username TEXT, credential TEXT, created_at TEXT DEFAULT CURRENT_TIMESTAMP);",
        )
        .execute(&pool)
        .await
        .unwrap();
        pool
    }

    #[tokio::test]
    async fn a_server_without_entries_keeps_public_stun() {
        let pool = pool().await;
        migrate(&pool).await.unwrap();
        migrate(&pool).await.unwrap(); // twice: nothing more
        // Cloudflare's on, Google's there but off.
        let servers = enabled(&pool).await;
        assert_eq!(servers.len(), 1);
        assert_eq!(servers[0].urls, vec!["stun:stun.cloudflare.com:3478"]);
        let off: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM turn_servers WHERE preset = 'google' AND enabled = 0")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(off, 1);
    }

    #[tokio::test]
    async fn an_administrators_servers_stay_the_only_ones() {
        let pool = pool().await;
        sqlx::query("INSERT INTO turn_servers (id, urls, username, credential) VALUES ('x', 'turn:t.example:3478', 'u', 'p')")
            .execute(&pool)
            .await
            .unwrap();
        migrate(&pool).await.unwrap();
        let servers = enabled(&pool).await;
        assert_eq!(servers.len(), 1);
        assert_eq!(servers[0].urls, vec!["turn:t.example:3478"]);
        assert_eq!(servers[0].username.as_deref(), Some("u"));
        // The presets are there, off.
        let presets: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM turn_servers WHERE preset IS NOT NULL AND enabled = 0")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(presets, 2);
        // Off entries are not handed out.
        sqlx::query("UPDATE turn_servers SET enabled = 0 WHERE id = 'x'").execute(&pool).await.unwrap();
        assert!(enabled(&pool).await.is_empty());
    }
}
