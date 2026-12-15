//! An application window's own taskbar button: its application's name and
//! icon (told by the host, `window_icon`), not the Lunaris app's.
//!
//! Each application window is a process of its own. On Linux a desktop
//! groups windows, and finds their icon, by their app id (the desktop
//! entry's name): each application gets one of its own
//! (`lunaris-app-<host>-<app>`, set before the window is made), whose entry
//! (hidden from menus) names the icon saved here. The window's own icon is
//! set too (Windows, X11, and Wayland desktops that take a window's icon).

use std::path::PathBuf;

/// The app id of application `app_id` of host `host_id`: letters and
/// digits of the host's id (its first 12), the application's number.
pub fn desktop_id(host_id: &str, app_id: Option<u32>) -> Option<String> {
    let app = app_id.filter(|id| *id > 0)?;
    let host: String = host_id.chars().filter(|c| c.is_ascii_alphanumeric()).take(12).collect::<String>().to_ascii_lowercase();
    (!host.is_empty()).then(|| format!("lunaris-app-{host}-{app}"))
}

/// The PNG bytes of a `data:image/png;base64,...` URL.
pub fn png_of(data_url: &str) -> Option<Vec<u8>> {
    use base64::Engine;
    let b64 = data_url.strip_prefix("data:image/png;base64,")?;
    base64::engine::general_purpose::STANDARD.decode(b64.trim()).ok()
}

fn data_home() -> Option<PathBuf> {
    std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).or_else(|| dirs::data_local_dir())
}

/// A desktop entry's value: one line.
fn one_line(s: &str) -> String {
    s.chars().map(|c| if c.is_control() { ' ' } else { c }).collect()
}

/// The text of the hidden desktop entry for `id`.
fn entry_text(id: &str, name: &str, host_name: &str, icon: &std::path::Path) -> String {
    let shown = if host_name.is_empty() { one_line(name) } else { format!("{} ({})", one_line(name), one_line(host_name)) };
    format!(
        "[Desktop Entry]\nType=Application\nName={shown}\nIcon={}\nExec=lunaris-client\nNoDisplay=true\nStartupWMClass={id}\n",
        icon.display()
    )
}

/// The Lunaris app's icon: its badge.
const LUNARIS_ICON: &[u8] = include_bytes!("../qml/icon.png");

/// Size of the icon saved (the application's, scaled), and of the badge on it.
const CANVAS: u32 = 128;
const BADGE: u32 = 54;

/// An RGBA8 picture.
struct Picture {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

fn decode(bytes: &[u8]) -> Option<Picture> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut buf).ok()?;
    let data = &buf[..info.buffer_size()];
    let rgba: Vec<u8> = match info.color_type {
        png::ColorType::Rgba => data.to_vec(),
        png::ColorType::Rgb => data.chunks_exact(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect(),
        png::ColorType::GrayscaleAlpha => data.chunks_exact(2).flat_map(|p| [p[0], p[0], p[0], p[1]]).collect(),
        png::ColorType::Grayscale => data.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        png::ColorType::Indexed => return None,
    };
    (rgba.len() == (info.width * info.height * 4) as usize).then_some(Picture { width: info.width, height: info.height, rgba })
}

fn encode(p: &Picture) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, p.width, p.height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.write_header().ok()?.write_image_data(&p.rgba).ok()?;
    }
    Some(out)
}

/// `p` scaled to `size` x `size` (each output pixel the average of the
/// part of `p` it covers, alpha weighted; bilinear when made larger).
fn scaled(p: &Picture, size: u32) -> Picture {
    let (sw, sh) = (p.width as f64, p.height as f64);
    let px = |x: i64, y: i64| {
        let x = x.clamp(0, p.width as i64 - 1) as usize;
        let y = y.clamp(0, p.height as i64 - 1) as usize;
        let i = (y * p.width as usize + x) * 4;
        let a = p.rgba[i + 3] as f64 / 255.0;
        [p.rgba[i] as f64 * a, p.rgba[i + 1] as f64 * a, p.rgba[i + 2] as f64 * a, a]
    };
    let mut rgba = Vec::with_capacity((size * size * 4) as usize);
    for dy in 0..size {
        for dx in 0..size {
            let (x0, x1) = (dx as f64 * sw / size as f64, (dx + 1) as f64 * sw / size as f64);
            let (y0, y1) = (dy as f64 * sh / size as f64, (dy + 1) as f64 * sh / size as f64);
            let mut sum = [0.0; 4];
            if x1 - x0 <= 1.0 {
                // Larger: bilinear between the four nearest.
                let (fx, fy) = ((x0 + x1) / 2.0 - 0.5, (y0 + y1) / 2.0 - 0.5);
                let (ix, iy) = (fx.floor(), fy.floor());
                let (tx, ty) = (fx - ix, fy - iy);
                for (ox, oy, w) in [(0, 0, (1.0 - tx) * (1.0 - ty)), (1, 0, tx * (1.0 - ty)), (0, 1, (1.0 - tx) * ty), (1, 1, tx * ty)] {
                    let c = px(ix as i64 + ox, iy as i64 + oy);
                    for k in 0..4 {
                        sum[k] += c[k] * w;
                    }
                }
            } else {
                let mut n = 0.0;
                for y in y0.floor() as i64..y1.ceil() as i64 {
                    for x in x0.floor() as i64..x1.ceil() as i64 {
                        let c = px(x, y);
                        for k in 0..4 {
                            sum[k] += c[k];
                        }
                        n += 1.0;
                    }
                }
                for v in &mut sum {
                    *v /= n;
                }
            }
            let a = sum[3];
            let un = |v: f64| if a > 0.0 { (v / a).round().clamp(0.0, 255.0) as u8 } else { 0 };
            rgba.extend_from_slice(&[un(sum[0]), un(sum[1]), un(sum[2]), (a * 255.0).round() as u8]);
        }
    }
    Picture { width: size, height: size, rgba }
}

/// Paints `top` over `base` at (`x`, `y`).
fn paint(base: &mut Picture, top: &Picture, x: u32, y: u32) {
    for ty in 0..top.height {
        for tx in 0..top.width {
            let (bx, by) = (x + tx, y + ty);
            if bx >= base.width || by >= base.height {
                continue;
            }
            let t = ((ty * top.width + tx) * 4) as usize;
            let b = ((by * base.width + bx) * 4) as usize;
            let ta = top.rgba[t + 3] as f64 / 255.0;
            let ba = base.rgba[b + 3] as f64 / 255.0;
            let a = ta + ba * (1.0 - ta);
            for k in 0..3 {
                let v = (top.rgba[t + k] as f64 * ta + base.rgba[b + k] as f64 * ba * (1.0 - ta)) / a.max(1e-9);
                base.rgba[b + k] = v.round() as u8;
            }
            base.rgba[b + 3] = (a * 255.0).round() as u8;
        }
    }
}

/// The Lunaris mark in black and white, `size` wide: its two screens in
/// white on a dark disc with a thin light ring (seen on dark and colourful
/// icons alike).
fn badge(size: u32) -> Option<Picture> {
    let logo = decode(LUNARIS_ICON)?;
    // The mark: the logo's light parts (its screens), white, edges kept soft.
    let glyph_alpha = |p: &[u8]| {
        let luma = 0.299 * p[0] as f64 + 0.587 * p[1] as f64 + 0.114 * p[2] as f64;
        ((luma - 110.0) / 110.0).clamp(0.0, 1.0) * p[3] as f64 / 255.0
    };
    let mut glyph = Picture {
        width: logo.width,
        height: logo.height,
        rgba: logo.rgba.chunks_exact(4).flat_map(|p| [255, 255, 255, (glyph_alpha(p) * 255.0).round() as u8]).collect(),
    };
    // Cut to the mark (a square around it, centred).
    let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0, 0);
    for y in 0..glyph.height {
        for x in 0..glyph.width {
            if glyph.rgba[((y * glyph.width + x) * 4 + 3) as usize] > 64 {
                (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
            }
        }
    }
    if x0 <= x1 && y0 <= y1 {
        let side = (x1 - x0).max(y1 - y0) + 1;
        let (cx, cy) = ((x0 + x1) / 2, (y0 + y1) / 2);
        let (sx, sy) = (cx.saturating_sub(side / 2), cy.saturating_sub(side / 2));
        let mut square = Picture { width: side, height: side, rgba: vec![0; (side * side * 4) as usize] };
        for y in 0..side {
            for x in 0..side {
                let (gx, gy) = (sx + x, sy + y);
                if gx < glyph.width && gy < glyph.height {
                    let from = ((gy * glyph.width + gx) * 4) as usize;
                    let to = ((y * side + x) * 4) as usize;
                    square.rgba[to..to + 4].copy_from_slice(&glyph.rgba[from..from + 4]);
                }
            }
        }
        glyph = square;
    }
    // The disc and its ring, smooth edged.
    let mut disc = Picture { width: size, height: size, rgba: vec![0; (size * size * 4) as usize] };
    let r = size as f64 / 2.0;
    let ring = (size as f64 / 22.0).max(1.0);
    for y in 0..size {
        for x in 0..size {
            let d = ((x as f64 + 0.5 - r).powi(2) + (y as f64 + 0.5 - r).powi(2)).sqrt();
            let inside = (r - d).clamp(0.0, 1.0);
            if inside == 0.0 {
                continue;
            }
            // Light at the edge, dark inside.
            let light = (d - (r - ring - 0.5)).clamp(0.0, 1.0);
            let v = (28.0 + light * (235.0 - 28.0)).round() as u8;
            let i = ((y * size + x) * 4) as usize;
            disc.rgba[i..i + 4].copy_from_slice(&[v, v, v, (inside * 255.0).round() as u8]);
        }
    }
    let mark = (size as f64 * 0.62).round() as u32;
    let glyph = scaled(&glyph, mark);
    paint(&mut disc, &glyph, (size - mark) / 2, (size - mark) / 2);
    Some(disc)
}

/// The application's icon `png` with the Lunaris badge in its bottom right
/// corner: its window is told from the application on the computer itself.
pub fn badged(png: &[u8]) -> Option<Vec<u8>> {
    let mut icon = scaled(&decode(png)?, CANVAS);
    let badge = badge(BADGE)?;
    paint(&mut icon, &badge, CANVAS - BADGE, CANVAS - BADGE);
    encode(&icon)
}

/// Saves the icon `png` of the application with app id `id` (and, on Linux,
/// its desktop entry): the icon's file, for the window.
pub fn save(id: &str, name: &str, host_name: &str, png: &[u8]) -> Option<PathBuf> {
    let badged = badged(png);
    let png = badged.as_deref().unwrap_or(png);
    let dir = data_home()?.join("lunaris").join("app-icons");
    std::fs::create_dir_all(&dir).ok()?;
    let icon = dir.join(format!("{id}.png"));
    if std::fs::read(&icon).ok().as_deref() != Some(png) {
        std::fs::write(&icon, png).ok()?;
    }
    #[cfg(target_os = "linux")]
    {
        let apps = data_home()?.join("applications");
        if std::fs::create_dir_all(&apps).is_ok() {
            let entry = apps.join(format!("{id}.desktop"));
            let text = entry_text(id, name, host_name, &icon);
            if std::fs::read_to_string(&entry).ok().as_deref() != Some(text.as_str()) {
                let _ = std::fs::write(&entry, text);
            }
        }
    }
    #[cfg(not(target_os = "linux"))]
    let _ = (name, host_name);
    Some(icon)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_application_has_its_own_id() {
        assert_eq!(
            desktop_id("7FD9407B-2E0D-4CD4-848A-E02CB49FAA3B", Some(3)).as_deref(),
            Some("lunaris-app-7fd9407b2e0d-3")
        );
        assert_eq!(desktop_id("7FD9407B", Some(0)), None);
        assert_eq!(desktop_id("7FD9407B", None), None);
        assert_eq!(desktop_id("--", Some(1)), None);
    }

    #[test]
    fn the_icon_is_read_from_its_data_url() {
        assert_eq!(png_of("data:image/png;base64,iVBORw0KGgo=").as_deref(), Some(&[0x89, b'P', b'N', b'G', 13, 10, 26, 10][..]));
        assert_eq!(png_of("data:image/svg+xml;base64,AAAA"), None);
    }

    #[test]
    fn the_badge_is_in_the_bottom_right_corner() {
        // A red 48 px icon.
        let red = Picture { width: 48, height: 48, rgba: [220, 30, 30, 255].repeat(48 * 48) };
        let out = decode(&badged(&encode(&red).unwrap()).unwrap()).unwrap();
        assert_eq!((out.width, out.height), (CANVAS, CANVAS));
        let at = |x: u32, y: u32| out.rgba[((y * CANVAS + x) * 4) as usize..][..4].to_vec();
        assert_eq!(at(10, 10), vec![220, 30, 30, 255], "the icon itself");
        for (x, y) in [(CANVAS - BADGE / 2, CANVAS - BADGE / 2), (CANVAS - 3, CANVAS - BADGE / 2)] {
            let p = at(x, y);
            assert!(p[0] == p[1] && p[1] == p[2], "the badge is black and white at {x},{y}: {p:?}");
        }
        // A look at a real icon: LUNARIS_ICON_SAMPLE_DIR=<dir> (its icon.png
        // badged into badged.png).
        if let Ok(dir) = std::env::var("LUNARIS_ICON_SAMPLE_DIR") {
            let dir = std::path::Path::new(&dir);
            if let Ok(icon) = std::fs::read(dir.join("icon.png")) {
                std::fs::write(dir.join("badged.png"), badged(&icon).unwrap()).unwrap();
            }
        }
    }

    #[test]
    fn the_entry_is_hidden_and_names_its_icon() {
        let text = entry_text("lunaris-app-x-1", "Fire\nfox", "laptop", std::path::Path::new("/i/x.png"));
        assert!(text.contains("Name=Fire fox (laptop)\n"));
        assert!(text.contains("Icon=/i/x.png\n"));
        assert!(text.contains("NoDisplay=true\n"));
        assert!(text.contains("StartupWMClass=lunaris-app-x-1\n"));
    }
}
