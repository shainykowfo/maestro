//! Cover art color palette extraction.
//! Produces 3 distinct, non-gray `#rrggbb` colors where white text (`#ffffff`) has readable contrast (>= 4.5:1).
use image::{imageops::FilterType, DynamicImage, GenericImageView};
use std::collections::HashMap;

pub type Palette = [String; 3];

const NEUTRAL_PALETTE: [&str; 3] = ["#2a2a2e", "#202024", "#18181c"];

/// Fast FNV-1a 64-bit hash for caching palettes by image content instead of track title.
pub fn content_hash(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

/// Extract 3 colors from encoded image bytes.
pub fn extract_from_bytes(bytes: &[u8]) -> Palette {
    if bytes.is_empty() {
        return [
            NEUTRAL_PALETTE[0].into(),
            NEUTRAL_PALETTE[1].into(),
            NEUTRAL_PALETTE[2].into(),
        ];
    }
    match image::load_from_memory(bytes) {
        Ok(img) => extract_from_image(&img),
        Err(_) => [
            NEUTRAL_PALETTE[0].into(),
            NEUTRAL_PALETTE[1].into(),
            NEUTRAL_PALETTE[2].into(),
        ],
    }
}

/// Extract 3 distinct, non-gray colors from an image.
pub fn extract_from_image(img: &DynamicImage) -> Palette {
    let small = img.resize_exact(32, 32, FilterType::Triangle);
    // 24 hue bins (15 degrees each) accumulating weighted RGB and saturation score
    let mut bins = [(0.0f64, 0.0f64, 0.0f64, 0.0f64); 24];

    for (_, _, px) in small.pixels() {
        if px[3] < 128 {
            continue;
        }
        let (r, g, b) = (px[0] as f64 / 255.0, px[1] as f64 / 255.0, px[2] as f64 / 255.0);
        let (h, s, l) = rgb_to_hsl(r, g, b);
        // Skip near-gray, near-black, near-white pixels
        if s < 0.16 || l < 0.06 || l > 0.94 {
            continue;
        }
        let weight = s * (1.0 - (l - 0.45).abs() * 1.4).max(0.15);
        let idx = ((h / 15.0).floor() as usize) % 24;
        bins[idx].0 += r * weight;
        bins[idx].1 += g * weight;
        bins[idx].2 += b * weight;
        bins[idx].3 += weight;
    }

    let mut candidates: Vec<(f64, f64, f64, f64)> = Vec::new();
    for b in &bins {
        if b.3 > 0.01 {
            let (r, g, bch) = (b.0 / b.3, b.1 / b.3, b.2 / b.3);
            let (h, s, l) = rgb_to_hsl(r, g, bch);
            // Boost slightly low saturation and clamp lightness so white text reads clearly
            let (h, s, l) = normalize_for_white_text(h, s.max(0.45), l);
            candidates.push((b.3, h, s, l));
        }
    }

    // Sort by weight descending
    candidates.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));

    let mut picked: Vec<(f64, f64, f64)> = Vec::new();

    // Pick candidates separated by hue distance >= 42° first, then relax to 25°
    for min_hue_dist in [42.0f64, 25.0] {
        for &(_, h, s, l) in &candidates {
            if picked.len() >= 3 {
                break;
            }
            if picked.iter().all(|&(ph, _, _)| hue_distance(h, ph) >= min_hue_dist) {
                picked.push((h, s, l));
            }
        }
    }

    // Fill remaining slots using the same hue at different lightness (never invent unrelated hues).
    // For grayscale / monochrome images, return neutral shades.
    if picked.is_empty() {
        return [
            NEUTRAL_PALETTE[0].into(),
            NEUTRAL_PALETTE[1].into(),
            NEUTRAL_PALETTE[2].into(),
        ];
    } else {
        let (base_h, base_s, base_l) = picked[0];
        let lightness_variants = [
            (base_l * 0.68).max(0.14),
            (base_l * 1.28).min(0.42),
            (base_l * 0.48).max(0.10),
        ];
        let mut i = 0;
        while picked.len() < 3 && i < lightness_variants.len() {
            let (h, s, l) = normalize_for_white_text(base_h, base_s, lightness_variants[i]);
            picked.push((h, s, l));
            i += 1;
        }
    }

    let out = [
        hsl_to_hex(picked[0].0, picked[0].1, picked[0].2),
        hsl_to_hex(picked[1].0, picked[1].1, picked[1].2),
        hsl_to_hex(picked[2].0, picked[2].1, picked[2].2),
    ];
    out
}

/// Ensures saturation >= 0.42 (never gray) and contrast against `#ffffff` >= 4.5:1.
fn normalize_for_white_text(h: f64, s: f64, l: f64) -> (f64, f64, f64) {
    let h = h.rem_euclid(360.0);
    let s = s.clamp(0.45, 0.85);
    let mut l = l.clamp(0.18, 0.42);
    // Iteratively darken if white text contrast is below 4.5:1
    for _ in 0..20 {
        let (r, g, b) = hsl_to_rgb(h, s, l);
        if contrast_with_white(r, g, b) >= 4.5 {
            break;
        }
        l = (l - 0.02).max(0.10);
    }
    (h, s, l)
}

pub fn hue_distance(a: f64, b: f64) -> f64 {
    let d = (a - b).abs().rem_euclid(360.0);
    if d > 180.0 { 360.0 - d } else { d }
}

pub fn relative_luminance(r: f64, g: f64, b: f64) -> f64 {
    let lin = |c: f64| {
        if c <= 0.03928 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b)
}

pub fn contrast_with_white(r: f64, g: f64, b: f64) -> f64 {
    let lum = relative_luminance(r, g, b);
    (1.0 + 0.05) / (lum + 0.05)
}

pub fn rgb_to_hsl(r: f64, g: f64, b: f64) -> (f64, f64, f64) {
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let l = (max + min) / 2.0;
    let d = max - min;
    if d.abs() < 1e-6 {
        return (0.0, 0.0, l);
    }
    let s = if l > 0.5 { d / (2.0 - max - min) } else { d / (max + min) };
    let h = if (max - r).abs() < 1e-6 {
        ((g - b) / d + if g < b { 6.0 } else { 0.0 }) * 60.0
    } else if (max - g).abs() < 1e-6 {
        ((b - r) / d + 2.0) * 60.0
    } else {
        ((r - g) / d + 4.0) * 60.0
    };
    (h.rem_euclid(360.0), s, l)
}

pub fn hsl_to_rgb(h: f64, s: f64, l: f64) -> (f64, f64, f64) {
    if s.abs() < 1e-6 {
        return (l, l, l);
    }
    let q = if l < 0.5 { l * (1.0 + s) } else { l + s - l * s };
    let p = 2.0 * l - q;
    let hk = h.rem_euclid(360.0) / 360.0;
    let ch = |mut t: f64| {
        if t < 0.0 { t += 1.0; }
        if t > 1.0 { t -= 1.0; }
        if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 0.5 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        }
    };
    (ch(hk + 1.0 / 3.0), ch(hk), ch(hk - 1.0 / 3.0))
}

fn hsl_to_hex(h: f64, s: f64, l: f64) -> String {
    let (r, g, b) = hsl_to_rgb(h, s, l);
    format!(
        "#{:02x}{:02x}{:02x}",
        (r.clamp(0.0, 1.0) * 255.0).round() as u8,
        (g.clamp(0.0, 1.0) * 255.0).round() as u8,
        (b.clamp(0.0, 1.0) * 255.0).round() as u8,
    )
}

pub fn parse_hex(hex: &str) -> (f64, f64, f64) {
    let h = hex.trim_start_matches('#');
    let r = u8::from_str_radix(&h[0..2], 16).unwrap_or(0) as f64 / 255.0;
    let g = u8::from_str_radix(&h[2..4], 16).unwrap_or(0) as f64 / 255.0;
    let b = u8::from_str_radix(&h[4..6], 16).unwrap_or(0) as f64 / 255.0;
    (r, g, b)
}

/// Bounded palette cache keyed by image content hash so a new thumbnail for the same song recomputes.
pub struct PaletteCache {
    map: HashMap<u64, Palette>,
    order: std::collections::VecDeque<u64>,
    cap: usize,
}

impl PaletteCache {
    pub fn new(cap: usize) -> Self {
        Self {
            map: HashMap::new(),
            order: std::collections::VecDeque::new(),
            cap: cap.max(8),
        }
    }

    pub fn get_or_compute(&mut self, bytes: &[u8]) -> Palette {
        let key = content_hash(bytes);
        if let Some(p) = self.map.get(&key) {
            return p.clone();
        }
        let p = extract_from_bytes(bytes);
        if self.order.len() >= self.cap {
            if let Some(old) = self.order.pop_front() {
                self.map.remove(&old);
            }
        }
        self.order.push_back(key);
        self.map.insert(key, p.clone());
        p
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgba, RgbaImage};

    fn solid_img(r: u8, g: u8, b: u8) -> DynamicImage {
        DynamicImage::ImageRgba8(RgbaImage::from_pixel(64, 64, Rgba([r, g, b, 255])))
    }

    fn assert_readable_palette(name: &str, p: &Palette) {
        for h in p {
            assert_eq!(h.len(), 7, "{name}: bad hex {h}");
            assert!(h.starts_with('#'), "{name}: missing # in {h}");
            let (r, g, b) = parse_hex(h);
            let contrast = contrast_with_white(r, g, b);
            assert!(contrast >= 4.5, "{name}: color {h} has contrast {contrast:.2} < 4.5");
        }
    }

    fn encode_png(img: &DynamicImage) -> Vec<u8> {
        let mut buf = std::io::Cursor::new(Vec::new());
        img.write_to(&mut buf, image::ImageFormat::Png).unwrap();
        buf.into_inner()
    }

    #[test]
    fn orange_image_does_not_produce_green() {
        let p = extract_from_image(&solid_img(255, 110, 20));
        assert_readable_palette("orange", &p);
        for h in &p {
            let (r, g, b) = parse_hex(h);
            let (hue, _s, _l) = rgb_to_hsl(r, g, b);
            assert!(
                !(hue > 75.0 && hue < 175.0),
                "orange produced green-ish color {h} (hue={hue:.1})"
            );
        }
    }

    #[test]
    fn purple_image_produces_purple() {
        let p = extract_from_image(&solid_img(150, 40, 220));
        assert_readable_palette("purple", &p);
        let (r, g, b) = parse_hex(&p[0]);
        let (hue, s, _l) = rgb_to_hsl(r, g, b);
        assert!(s >= 0.40, "purple should stay saturated, got sat={s:.2}");
        assert!(hue >= 245.0 && hue <= 315.0, "expected purple hue, got {hue:.1} ({})", p[0]);
    }

    #[test]
    fn gray_image_produces_neutral() {
        let p = extract_from_image(&solid_img(128, 128, 128));
        assert_readable_palette("gray", &p);
        for h in &p {
            let (r, g, b) = parse_hex(h);
            let (_hue, s, _l) = rgb_to_hsl(r, g, b);
            assert!(s < 0.15, "gray should be neutral, got {h} (sat={s:.2})");
        }
    }

    #[test]
    fn same_song_with_new_image_changes_color() {
        let mut cache = PaletteCache::new(8);
        let orange = encode_png(&solid_img(255, 110, 20));
        let purple = encode_png(&solid_img(150, 40, 220));
        let p1 = cache.get_or_compute(&orange);
        let p2 = cache.get_or_compute(&purple);
        assert_ne!(p1[0], p2[0], "new image must produce new palette");
    }

    #[test]
    fn palette_cache_reuses_and_bounds_memory() {
        let mut cache = PaletteCache::new(8);
        let orange = encode_png(&solid_img(255, 110, 20));
        let p1 = cache.get_or_compute(&orange);
        let p2 = cache.get_or_compute(&orange);
        assert_eq!(p1, p2);
        for i in 0..30u8 {
            let img = encode_png(&solid_img(i * 8, 50, 120));
            let _ = cache.get_or_compute(&img);
        }
        assert!(cache.map.len() <= 8);
    }
}
