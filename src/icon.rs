//! The TypeOxide icon, drawn in code so the tray, the settings window, the app
//! menu and the packages all share one design.
//!
//! A rust-orange keycap on a darker base with sound-level bars on its face. The
//! muted variant is the same keycap in graphite with a small red speaker badge,
//! so it can't be mistaken for the system's volume icon.

/// RGBA colour, components 0..=1 (straight alpha).
#[derive(Clone, Copy)]
struct Rgba(f32, f32, f32, f32);

const fn hex(rgb: u32) -> Rgba {
    Rgba(
        ((rgb >> 16) & 0xff) as f32 / 255.0,
        ((rgb >> 8) & 0xff) as f32 / 255.0,
        (rgb & 0xff) as f32 / 255.0,
        1.0,
    )
}

struct Palette {
    base: Rgba,
    top_light: Rgba,
    top_dark: Rgba,
    bars: Rgba,
    rim: Rgba,
}

const NORMAL: Palette = Palette {
    base: hex(0x7a2d12),
    top_light: hex(0xf08a4b),
    top_dark: hex(0xc4511f),
    bars: hex(0xfff3e4),
    rim: hex(0xffb27f),
};

const MUTED: Palette = Palette {
    base: hex(0x2b2b2e),
    top_light: hex(0x6b6b70),
    top_dark: hex(0x47474c),
    bars: hex(0x9c9ca2),
    rim: hex(0x85858b),
};

const BADGE_RED: Rgba = hex(0xe5484d);
const BADGE_OUTLINE: Rgba = hex(0x1c1c1e);

/// Signed distance to a rounded rectangle centred at `c` with half-size `h`.
fn rounded_rect(p: (f32, f32), c: (f32, f32), h: (f32, f32), r: f32) -> f32 {
    let qx = (p.0 - c.0).abs() - h.0 + r;
    let qy = (p.1 - c.1).abs() - h.1 + r;
    let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    outside + qx.max(qy).min(0.0) - r
}

/// Is `p` inside the polygon (even-odd rule)?
fn in_polygon(p: (f32, f32), pts: &[(f32, f32)]) -> bool {
    let mut inside = false;
    let mut j = pts.len() - 1;
    for i in 0..pts.len() {
        let (a, b) = (pts[i], pts[j]);
        if (a.1 > p.1) != (b.1 > p.1) && p.0 < (b.0 - a.0) * (p.1 - a.1) / (b.1 - a.1) + a.0 {
            inside = !inside;
        }
        j = i;
    }
    inside
}

fn over(dst: Rgba, src: Rgba, coverage: f32) -> Rgba {
    let a = src.3 * coverage;
    let out_a = a + dst.3 * (1.0 - a);
    if out_a <= 0.0 {
        return Rgba(0.0, 0.0, 0.0, 0.0);
    }
    let mix = |s: f32, d: f32| (s * a + d * dst.3 * (1.0 - a)) / out_a;
    Rgba(mix(src.0, dst.0), mix(src.1, dst.1), mix(src.2, dst.2), out_a)
}

fn lerp(a: Rgba, b: Rgba, t: f32) -> Rgba {
    let t = t.clamp(0.0, 1.0);
    Rgba(a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t, a.2 + (b.2 - a.2) * t, a.3 + (b.3 - a.3) * t)
}

/// Speaker glyph in unit coordinates (body + cone), scaled by `s` around `o`.
fn speaker(o: (f32, f32), s: f32) -> Vec<(f32, f32)> {
    [(0.0, 0.32), (0.28, 0.32), (0.62, 0.0), (0.62, 1.0), (0.28, 0.68), (0.0, 0.68)]
        .iter()
        .map(|&(x, y)| (o.0 + x * s, o.1 + y * s))
        .collect()
}

/// Render the icon as straight-alpha RGBA bytes, `size`×`size`.
pub fn rgba(size: u32, muted: bool) -> Vec<u8> {
    let pal = if muted { &MUTED } else { &NORMAL };
    const SS: u32 = 4; // 4×4 supersampling
    let n = size as f32;
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    // Sound-level bars: (x centre, half height).
    let bars = [(0.355, 0.075), (0.45, 0.145), (0.55, 0.11), (0.645, 0.055)];
    // Muted badge: a dark disc in the corner holding a red speaker.
    let (badge_c, badge_r) = ((0.765, 0.765), 0.225);
    let speaker_fill = speaker((0.765 - 0.30 * 0.31, 0.765 - 0.5 * 0.31), 0.31);

    for py in 0..size {
        for px in 0..size {
            let mut acc = [0.0f32; 4];
            for sy in 0..SS {
                for sx in 0..SS {
                    let p = ((px as f32 + (sx as f32 + 0.5) / SS as f32) / n, (py as f32 + (sy as f32 + 0.5) / SS as f32) / n);
                    let mut c = Rgba(0.0, 0.0, 0.0, 0.0);
                    let cover = |d: f32| if d <= 0.0 { 1.0 } else { 0.0 };
                    // Keycap base (the sides), slightly wider at the bottom.
                    c = over(c, pal.base, cover(rounded_rect(p, (0.5, 0.53), (0.44, 0.41), 0.15)));
                    // Top face with a vertical gradient and a light rim.
                    let top = rounded_rect(p, (0.5, 0.455), (0.335, 0.305), 0.11);
                    c = over(c, pal.rim, cover(top));
                    let grad = lerp(pal.top_light, pal.top_dark, (p.1 - 0.17) / 0.58);
                    c = over(c, grad, cover(top + 0.012));
                    // Sound-level bars.
                    for &(x, h) in &bars {
                        let d = rounded_rect(p, (x, 0.455), (0.032, h), 0.032);
                        c = over(c, pal.bars, cover(d));
                    }
                    if muted {
                        let disc = ((p.0 - badge_c.0).powi(2) + (p.1 - badge_c.1).powi(2)).sqrt() - badge_r;
                        c = over(c, BADGE_OUTLINE, cover(disc));
                        c = over(c, BADGE_RED, if in_polygon(p, &speaker_fill) { 1.0 } else { 0.0 });
                    }
                    // Accumulate premultiplied so edges blend correctly.
                    acc[0] += c.0 * c.3;
                    acc[1] += c.1 * c.3;
                    acc[2] += c.2 * c.3;
                    acc[3] += c.3;
                }
            }
            let k = (SS * SS) as f32;
            let a = acc[3] / k;
            let un = |v: f32| if a > 0.0 { (v / k / a * 255.0).round().clamp(0.0, 255.0) as u8 } else { 0 };
            out.extend([un(acc[0]), un(acc[1]), un(acc[2]), (a * 255.0).round() as u8]);
        }
    }
    out
}

/// The icon as ARGB32 in network byte order (StatusNotifierItem pixmaps).
pub fn argb(size: u32, muted: bool) -> Vec<u8> {
    rgba(size, muted).as_chunks::<4>().0.iter().flat_map(|&[r, g, b, a]| [a, r, g, b]).collect()
}

/// Size of the PNG installed for app menus.
#[cfg(test)]
const PNG_SIZE: u32 = 256;

/// The app-menu icon (256 px PNG). Kept identical to [`rgba`] by a test, so it
/// needs no rendering at runtime.
pub const APP_PNG: &[u8] = include_bytes!("../packaging/typeoxide.png");

/// The icon encoded as PNG.
#[cfg(test)]
fn png(size: u32) -> Vec<u8> {
    let mut buf = std::io::Cursor::new(Vec::new());
    image::write_buffer_with_format(&mut buf, &rgba(size, false), size, size, image::ExtendedColorType::Rgba8, image::ImageFormat::Png)
        .expect("encoding PNG in memory");
    buf.into_inner()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn px(img: &[u8], size: u32, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * size + x) * 4) as usize;
        [img[i], img[i + 1], img[i + 2], img[i + 3]]
    }

    #[test]
    fn corners_are_transparent_and_centre_is_opaque() {
        for size in [16, 22, 32, 64] {
            let img = rgba(size, false);
            assert_eq!(img.len(), (size * size * 4) as usize);
            assert_eq!(px(&img, size, 0, 0)[3], 0);
            assert_eq!(px(&img, size, size / 2, size / 2)[3], 255);
        }
    }

    #[test]
    fn muted_is_darker_and_has_a_red_badge() {
        let s = 64;
        let (normal, muted) = (rgba(s, false), rgba(s, true));
        let lum = |p: [u8; 4]| p[0] as u32 + p[1] as u32 + p[2] as u32;
        // A point on the keycap face away from the bars and badge.
        assert!(lum(px(&muted, s, 14, 14)) < lum(px(&normal, s, 14, 14)));
        // Speaker badge: red, bottom right.
        let b = px(&muted, s, 46, 49);
        assert!(b[0] > 180 && b[1] < 110 && b[2] < 110, "badge pixel {b:?}");
        let n = px(&normal, s, 46, 49);
        assert!(!(n[0] > 180 && n[1] < 110 && n[2] < 110), "no badge when not muted");
    }

    #[test]
    fn argb_reorders_channels() {
        let (rgba, argb) = (rgba(8, false), argb(8, false));
        for (p, q) in rgba.chunks(4).zip(argb.chunks(4)) {
            assert_eq!([p[3], p[0], p[1], p[2]], [q[0], q[1], q[2], q[3]]);
        }
    }

    /// The PNG shipped in packages must match what the code draws.
    #[test]
    fn packaged_png_is_up_to_date() {
        let shipped = image::load_from_memory(APP_PNG).expect("valid PNG").to_rgba8();
        assert_eq!(shipped.dimensions(), (PNG_SIZE, PNG_SIZE));
        assert!(
            shipped.as_raw() == &rgba(PNG_SIZE, false),
            "packaging/typeoxide.png is stale: run `cargo test write_packaged_png -- --ignored`"
        );
    }

    /// Regenerates `packaging/typeoxide.png` (and previews of both states in target/).
    #[test]
    #[ignore]
    fn write_packaged_png() {
        let dir = env!("CARGO_MANIFEST_DIR");
        std::fs::write(format!("{dir}/packaging/typeoxide.png"), png(PNG_SIZE)).unwrap();
        for (muted, name) in [(false, "normal"), (true, "muted")] {
            for size in [22u32, 64, 256] {
                let mut buf = std::io::Cursor::new(Vec::new());
                image::write_buffer_with_format(&mut buf, &rgba(size, muted), size, size, image::ExtendedColorType::Rgba8, image::ImageFormat::Png).unwrap();
                std::fs::write(format!("{dir}/target/icon-{name}-{size}.png"), buf.into_inner()).unwrap();
            }
        }
    }
}
