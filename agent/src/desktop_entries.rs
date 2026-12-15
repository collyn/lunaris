//! The applications of a Linux desktop: their `.desktop` files (the menu's
//! entries), for the web page's list of applications and to start one.
//!
//! An application of `apps.json` is the full path of its `.desktop` file
//! (`/usr/share/applications/org.kde.dolphin.desktop`), or a program. A
//! window is the application's when its Wayland app id is the file's name
//! (`org.kde.dolphin`), or when its program is one of `process_names`.
//!
//! Started with `systemd-run --user --scope`, as Plasma starts what its
//! menu does: in a scope of its own, so that the agent's service stopping
//! (an update) does not end it. Without systemd-run: a plain child.

use std::path::{Path, PathBuf};

/// A `.desktop` file of an application.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Its file name without `.desktop` (`org.kde.dolphin`).
    pub id: String,
    pub path: PathBuf,
    pub name: String,
    /// The `Exec` line as written.
    pub exec: String,
    pub icon: Option<String>,
    pub working_dir: Option<String>,
    pub no_display: bool,
}

/// The data directories, the person's own first (`XDG_DATA_HOME`, then
/// `XDG_DATA_DIRS`): a file of the same name in an earlier one wins.
fn data_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    match std::env::var_os("XDG_DATA_HOME").filter(|v| !v.is_empty()) {
        Some(home) => dirs.push(PathBuf::from(home)),
        None => {
            if let Some(home) = std::env::var_os("HOME") {
                dirs.push(PathBuf::from(home).join(".local/share"));
            }
        }
    }
    let system = std::env::var("XDG_DATA_DIRS").ok().filter(|v| !v.is_empty()).unwrap_or_else(|| "/usr/local/share:/usr/share".into());
    dirs.extend(system.split(':').filter(|d| !d.is_empty()).map(PathBuf::from));
    let mut seen = std::collections::HashSet::new();
    dirs.retain(|d| seen.insert(d.clone()));
    dirs
}

/// The value of `key` in the `[Desktop Entry]` group, in this person's
/// language when the file has it (`Name[vi]`).
fn parse(text: &str) -> std::collections::HashMap<String, String> {
    let mut group = false;
    let mut values = std::collections::HashMap::new();
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            group = line == "[Desktop Entry]";
            continue;
        }
        if !group || line.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            values.entry(k.trim().to_string()).or_insert_with(|| v.trim().to_string());
        }
    }
    values
}

/// The person's languages for localised keys: `vi_VN.UTF-8` gives
/// `vi_VN`, `vi`.
fn languages() -> Vec<String> {
    let lang = ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .find_map(|k| std::env::var(k).ok().filter(|v| !v.is_empty()))
        .unwrap_or_default();
    let base = lang.split(['.', '@']).next().unwrap_or("").to_string();
    let mut list = Vec::new();
    if !base.is_empty() && base != "C" && base != "POSIX" {
        list.push(base.clone());
        if let Some((short, _)) = base.split_once('_') {
            list.push(short.to_string());
        }
    }
    list
}

fn read_entry(path: &Path, id: String, langs: &[String]) -> Option<Entry> {
    let text = std::fs::read_to_string(path).ok()?;
    let v = parse(&text);
    if v.get("Type").map(String::as_str) != Some("Application") {
        return None;
    }
    let truthy = |k: &str| v.get(k).is_some_and(|x| x.eq_ignore_ascii_case("true"));
    if truthy("Hidden") {
        return None;
    }
    let exec = v.get("Exec").filter(|e| !e.is_empty())?.clone();
    let name = langs
        .iter()
        .find_map(|l| v.get(&format!("Name[{l}]")))
        .or_else(|| v.get("Name"))
        .cloned()
        .unwrap_or_else(|| id.clone());
    Some(Entry {
        id,
        path: path.to_path_buf(),
        name,
        exec,
        icon: v.get("Icon").filter(|i| !i.is_empty()).cloned(),
        working_dir: v.get("Path").filter(|p| !p.is_empty()).cloned(),
        no_display: truthy("NoDisplay"),
    })
}

/// Every application's `.desktop` file, once per id (the person's own
/// first).
pub fn entries() -> Vec<Entry> {
    let langs = languages();
    let mut seen = std::collections::HashSet::new();
    let mut list = Vec::new();
    for dir in data_dirs() {
        let apps = dir.join("applications");
        let mut stack = vec![apps.clone()];
        while let Some(d) = stack.pop() {
            let Ok(read) = std::fs::read_dir(&d) else { continue };
            for item in read.flatten() {
                let path = item.path();
                if path.is_dir() {
                    stack.push(path);
                    continue;
                }
                if path.extension().and_then(|e| e.to_str()) != Some("desktop") {
                    continue;
                }
                // A file in a sub-folder: its id joins the folders with "-".
                let Ok(rel) = path.strip_prefix(&apps) else { continue };
                let id = rel.with_extension("").to_string_lossy().replace('/', "-");
                if !seen.insert(id.clone()) {
                    continue;
                }
                if let Some(entry) = read_entry(&path, id, &langs) {
                    list.push(entry);
                }
            }
        }
    }
    list
}

/// The entry `path` names: a `.desktop` file's path, or its file name
/// (`org.kde.dolphin.desktop`).
pub fn find(path: &str) -> Option<Entry> {
    if !path.ends_with(".desktop") {
        return None;
    }
    let p = Path::new(path);
    if p.is_absolute() {
        let id = p.file_stem()?.to_string_lossy().into_owned();
        return read_entry(p, id, &languages());
    }
    let id = path.trim_end_matches(".desktop");
    entries().into_iter().find(|e| e.id == id)
}

/// The applications the menu shows, for the list of programs to add.
pub fn installed() -> Vec<common::AppSuggestion> {
    entries()
        .into_iter()
        .filter(|e| !e.no_display && !e.id.to_lowercase().contains("lunaris"))
        .map(|e| {
            let program = program_of(&e.exec);
            common::AppSuggestion {
                icon: e.icon.as_deref().and_then(icon_file).and_then(|f| png_data_url(&f)),
                name: e.name,
                path: e.path.to_string_lossy().into_owned(),
                // Its windows are also those of the program it runs.
                process_names: program.into_iter().collect(),
                ..Default::default()
            }
        })
        .collect()
}

/// The file name of the program an `Exec` line runs (`dolphin`); none for
/// a wrapper that runs another (`flatpak`, `env`).
fn program_of(exec: &str) -> Option<String> {
    let first = split_exec(exec).into_iter().next()?;
    let name = first.rsplit('/').next()?.to_string();
    (!["env", "flatpak", "sh", "bash", "snap", "kioclient", "kioclient5", "gtk-launch"].contains(&name.as_str())).then_some(name)
}

/// The icon of `path` (a `.desktop` file, by path or file name) as a PNG
/// data URL.
pub fn icon_of(path: &str) -> Option<String> {
    let icon = find(path)?.icon?;
    png_data_url(&icon_file(&icon)?)
}

/// A PNG of icon `name` in the icon themes (hicolor's sizes near 48 first),
/// or `name` itself when it is a PNG's path.
fn icon_file(name: &str) -> Option<PathBuf> {
    if name.starts_with('/') {
        return (name.ends_with(".png") && Path::new(name).is_file()).then(|| PathBuf::from(name));
    }
    let dirs = data_dirs();
    for size in ["48x48", "64x64", "32x32", "96x96", "128x128", "256x256"] {
        for dir in &dirs {
            let file = dir.join(format!("icons/hicolor/{size}/apps/{name}.png"));
            if file.is_file() {
                return Some(file);
            }
        }
    }
    let pixmap = PathBuf::from(format!("/usr/share/pixmaps/{name}.png"));
    pixmap.is_file().then_some(pixmap)
}

/// Icons larger than this are not sent.
const MAX_ICON_BYTES: u64 = 256 * 1024;

fn png_data_url(file: &Path) -> Option<String> {
    use base64::Engine;
    if std::fs::metadata(file).ok()?.len() > MAX_ICON_BYTES {
        return None;
    }
    let bytes = std::fs::read(file).ok()?;
    bytes.starts_with(b"\x89PNG").then(|| format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes)))
}

/// The words of an `Exec` line (the Desktop Entry spec's quoting), field
/// codes left as they are.
fn split_exec(exec: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut in_word = false;
    let mut quoted = false;
    let mut chars = exec.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                quoted = !quoted;
                in_word = true;
            }
            '\\' if quoted => {
                if let Some(next) = chars.next() {
                    word.push(next);
                }
            }
            ' ' | '\t' if !quoted => {
                if in_word {
                    words.push(std::mem::take(&mut word));
                    in_word = false;
                }
            }
            _ => {
                word.push(c);
                in_word = true;
            }
        }
    }
    if in_word {
        words.push(word);
    }
    words
}

/// The command an entry's `Exec` runs with no file: field codes taken out
/// (`%f`, `%U`...), `%i`, `%c`, `%k` filled in, `%%` a percent sign.
fn command_of(entry: &Entry) -> Vec<String> {
    let mut out = Vec::new();
    for word in split_exec(&entry.exec) {
        match word.as_str() {
            "%f" | "%F" | "%u" | "%U" | "%d" | "%D" | "%n" | "%N" | "%v" | "%m" => {}
            "%i" => {
                if let Some(icon) = &entry.icon {
                    out.push("--icon".into());
                    out.push(icon.clone());
                }
            }
            _ => {
                let mut w = String::new();
                let mut chars = word.chars().peekable();
                while let Some(c) = chars.next() {
                    if c != '%' {
                        w.push(c);
                        continue;
                    }
                    match chars.next() {
                        Some('%') => w.push('%'),
                        Some('c') => w.push_str(&entry.name),
                        Some('k') => w.push_str(&entry.path.to_string_lossy()),
                        _ => {}
                    }
                }
                if !w.is_empty() {
                    out.push(w);
                }
            }
        }
    }
    out
}

/// Starts `app` (its `.desktop` file, or its program) in the desktop
/// session.
pub fn launch(app: &crate::apps::AppEntry) -> Result<(), String> {
    let (mut command, unit_name, dir) = match find(&app.path) {
        Some(entry) => {
            let command = command_of(&entry);
            if command.is_empty() {
                return Err(format!("{}: its Exec line runs nothing", entry.path.display()));
            }
            let dir = app.working_dir.clone().or_else(|| entry.working_dir.clone());
            (command, entry.id, dir)
        }
        None if app.path.ends_with(".desktop") => return Err(format!("{} is not an application's .desktop file", app.path)),
        None => {
            let name = app.path.rsplit('/').next().unwrap_or("app").to_string();
            (vec![app.path.clone()], name, app.working_dir.clone())
        }
    };
    command.extend(app.args.iter().cloned());
    // A unit name has letters, digits and ":-_.\" only.
    let unit_name: String = unit_name.chars().map(|c| if c.is_ascii_alphanumeric() || "-_.".contains(c) { c } else { '_' }).collect();
    let unit = format!("app-lunaris-{unit_name}-{}.scope", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0));
    let has_systemd_run = std::process::Command::new("systemd-run").arg("--version").output().is_ok_and(|o| o.status.success());
    let mut cmd = if has_systemd_run {
        let mut c = std::process::Command::new("systemd-run");
        c.args(["--user", "--scope", "--quiet", "--collect", "--unit", &unit, "--"]).args(&command);
        c
    } else {
        let mut c = std::process::Command::new(&command[0]);
        c.args(&command[1..]);
        c
    };
    if let Some(dir) = dir.filter(|d| Path::new(d).is_dir()) {
        cmd.current_dir(dir);
    }
    cmd.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    let mut child = cmd.spawn().map_err(|e| format!("{} could not be started: {e}", command[0]))?;
    // Waited for on a thread of its own: no zombie when it ends.
    let _ = std::thread::Builder::new().name("lunaris-app".into()).spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(exec: &str) -> Entry {
        Entry {
            id: "org.example.App".into(),
            path: PathBuf::from("/usr/share/applications/org.example.App.desktop"),
            name: "Example".into(),
            exec: exec.into(),
            icon: Some("example".into()),
            working_dir: None,
            no_display: false,
        }
    }

    #[test]
    fn exec_lines() {
        assert_eq!(command_of(&entry("dolphin %u")), vec!["dolphin"]);
        assert_eq!(command_of(&entry("/usr/bin/flatpak run --branch=stable org.x.Y @@u %U @@")), vec!["/usr/bin/flatpak", "run", "--branch=stable", "org.x.Y", "@@u", "@@"]);
        assert_eq!(command_of(&entry(r#""/opt/My App/run" --name "a b" %F"#)), vec!["/opt/My App/run", "--name", "a b"]);
        assert_eq!(command_of(&entry("app %i --title=%c 100%%")), vec!["app", "--icon", "example", "--title=Example", "100%"]);
    }

    #[test]
    fn programs_of_exec_lines() {
        assert_eq!(program_of("/usr/bin/dolphin %u").as_deref(), Some("dolphin"));
        assert_eq!(program_of("env FOO=1 app"), None);
        assert_eq!(program_of("/usr/bin/flatpak run org.x.Y"), None);
    }

    #[test]
    fn desktop_entry_group_only() {
        let v = parse("[Desktop Entry]\nName=A\nName[vi]=Á\nExec=a\n[Desktop Action new]\nName=B\nExec=b\n");
        assert_eq!(v.get("Name").map(String::as_str), Some("A"));
        assert_eq!(v.get("Name[vi]").map(String::as_str), Some("Á"));
        assert_eq!(v.get("Exec").map(String::as_str), Some("a"));
    }
}
