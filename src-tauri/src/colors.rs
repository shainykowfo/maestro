//! Cover art color palette extraction.
//! Produces 3 distinct, non-gray `#rrggbb` colors where white text (`#ffffff`) has readable contrast (>= 4.5:1).
use image::{imageops::FilterType, DynamicImage, GenericImageView};
use std::collections::HashMap;

pub type Palette = [String; 3];

const FALLBACK_PALETTE: [&str; 3] = ["#1d3a6b", "#5c255e", "#1c544e"];

/// Extract 3 distinct, saturated, white-text-readable colors from encoded image bytes.
pub fn extract_from_bytes(bytes: &[u8]) -> Palette {
    match image::load_from_memory(bytes) {
        Ok(img) => extract_from_image(&img),
        Err(_) => [
            FALLBACK_PALETTE[0].into(),
            FALLBACK_PALETTE[1].into(),
            FALLBACK_PALETTE[2].into(),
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

    // Fill remaining slots harmoniously around the primary hue (or tasteful defaults for grayscale art)
    if picked.is_empty() {
        picked.push(rgb_hex_to_hsl(FALLBACK_PALETTE[0]));
        picked.push(rgb_hex_to_hsl(FALLBACK_PALETTE[1]));
        picked.push(rgb_hex_to_hsl(FALLBACK_PALETTE[2]));
    } else {
        let base_h = picked[0].0;
        let base_s = picked[0].2.min(0.68).max(0.48);
        let offsets = [110.0, 220.0, 55.0, 165.0];
        let mut i = 0;
        while picked.len() < 3 && i < offsets.len() {
            let nh = (base_h + offsets[i]) % 360.0;
            if picked.iter().all(|&(ph, _, _)| hue_distance(nh, ph) >= 35.0) {
                let (h, s, l) = normalize_for_white_text(nh, base_s, 0.34);
                picked.push((h, s, l));
            }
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

fn rgb_hex_to_hsl(hex: &str) -> (f64, f64, f64) {
    let (r, g, b) = parse_hex(hex);
    rgb_to_hsl(r, g, b)
}

/// Bounded per-track palette cache so colors are computed once per track and memory stays flat.
pub struct PaletteCache {
    map: HashMap<String, Palette>,
    order: std::collections::VecDeque<String>,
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

    pub fn get_or_compute(&mut self, key: &str, bytes: &[u8]) -> Palette {
        if let Some(p) = self.map.get(key) {
            return p.clone();
        }
        let p = extract_from_bytes(bytes);
        if self.order.len() >= self.cap {
            if let Some(old) = self.order.pop_front() {
                self.map.remove(&old);
            }
        }
        self.order.push_back(key.to_string());
        self.map.insert(key.to_string(), p.clone());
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

    fn split_img(colors: &[[u8; 3]]) -> DynamicImage {
        let mut img = RgbaImage::new(64, 64);
        for y in 0..64 {
            for x in 0..64 {
                let idx = (x as usize * colors.len()) / 64;
                let c = colors[idx.min(colors.len() - 1)];
                img.put_pixel(x, y, Rgba([c[0], c[1], c[2], 255]));
            }
        }
        DynamicImage::ImageRgba8(img)
    }

    fn assert_valid_palette(name: &str, p: &Palette) {
        let parsed: Vec<_> = p.iter().map(|h| {
            assert_eq!(h.len(), 7, "{name}: bad hex {h}");
            assert!(h.starts_with('#'), "{name}: missing # in {h}");
            let (r, g, b) = parse_hex(h);
            let contrast = contrast_with_white(r, g, b);
            assert!(contrast >= 4.5, "{name}: color {h} has contrast {contrast:.2} < 4.5");
            let (hue, sat, _l) = rgb_to_hsl(r, g, b);
            assert!(sat >= 0.40, "{name}: color {h} is too gray (sat={sat:.2})");
            (hue, h.clone())
        }).collect();

        for i in 0..3 {
            for j in (i + 1)..3 {
                let d = hue_distance(parsed[i].0, parsed[j].0);
                assert!(
                    d >= 24.0,
                    "{name}: colors {} and {} too close (hue diff {d:.1})",
                    parsed[i].1,
                    parsed[j].1
                );
            }
        }
    }

    #[test]
    fn twelve_diverse_covers_produce_distinct_readable_colors() {
        let covers: Vec<(&str, DynamicImage)> = vec![
            ("pure_black", solid_img(0, 0, 0)),
            ("pure_white", solid_img(255, 255, 255)),
            ("mid_gray", solid_img(128, 128, 128)),
            ("neon_red", solid_img(255, 20, 40)),
            ("bright_yellow", solid_img(250, 240, 60)),
            ("deep_blue", solid_img(10, 30, 180)),
            ("cyan_mint", solid_img(0, 230, 200)),
            ("rgb_trio", split_img(&[[220, 30, 30], [30, 200, 50], [30, 60, 220]])),
            ("sunset", split_img(&[[255, 90, 20], [210, 30, 140], [60, 20, 110]])),
            ("forest", split_img(&[[20, 100, 40], [90, 160, 40], [20, 60, 70]])),
            ("pastel_pink_blue", split_img(&[[255, 190, 210], [180, 210, 255], [220, 255, 200]])),
            ("purple_gold", split_img(&[[120, 20, 190], [240, 180, 30], [10, 10, 15]])),
        ];
        assert_eq!(covers.len(), 12);
        for (name, img) in covers {
            let p = extract_from_image(&img);
            assert_valid_palette(name, &p);
        }
    }

    #[test]
    fn palette_cache_reuses_and_bounds_memory() {
        let mut cache = PaletteCache::new(8);
        let p1 = cache.get_or_compute("track-1", b"invalid");
        let p2 = cache.get_or_compute("track-1", b"different-bytes");
        assert_eq!(p1, p2);
        for i in 0..30 {
            let _ = cache.get_or_compute(&format!("track-{i}"), b"invalid");
        }
        assert!(cache.map.len() <= 8);
    }
}
