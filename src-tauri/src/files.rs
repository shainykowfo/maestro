//! Действия полки: картинки меньше, в JPG, в один PDF и всё в ZIP.
//! Исходные файлы не трогаем: новый ложится рядом с первым из них.
use image::codecs::jpeg::JpegEncoder;
use image::{DynamicImage, ImageDecoder, ImageReader, Rgb, RgbImage};
use std::fs;
use std::path::{Path, PathBuf};

/// Длинная сторона уменьшенной картинки: хватает и для экрана, и для печати на лист.
const SMALL_SIDE: u32 = 2000;

fn say(e: impl std::fmt::Display) -> String {
    e.to_string()
}

/// Картинка так, как её видит человек: с поворотом из телефона.
pub fn picture(path: &Path) -> Result<DynamicImage, String> {
    let mut decoder = ImageReader::open(path).map_err(say)?.with_guessed_format().map_err(say)?.into_decoder().map_err(say)?;
    let turn = decoder.orientation().ok();
    let mut img = DynamicImage::from_decoder(decoder).map_err(say)?;
    if let Some(turn) = turn {
        img.apply_orientation(turn);
    }
    Ok(img)
}

/// Прозрачное ложится на белый: в JPG и PDF прозрачности нет.
fn flat(img: &DynamicImage) -> RgbImage {
    if !img.color().has_alpha() {
        return img.to_rgb8();
    }
    let src = img.to_rgba8();
    RgbImage::from_fn(src.width(), src.height(), |x, y| {
        let [r, g, b, a] = src.get_pixel(x, y).0;
        let on = |c: u8| ((c as u32 * a as u32 + 255 * (255 - a as u32)) / 255) as u8;
        Rgb([on(r), on(g), on(b)])
    })
}

pub fn jpeg(img: &DynamicImage, quality: u8) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    JpegEncoder::new_with_quality(&mut out, quality).encode_image(&flat(img)).map_err(say)?;
    Ok(out)
}

fn shrink(img: DynamicImage, side: u32) -> DynamicImage {
    if img.width().max(img.height()) <= side {
        return img;
    }
    img.resize(side, side, image::imageops::FilterType::Lanczos3)
}

/// Свободное имя: чужой файл не перезаписываем.
fn free(dir: &Path, stem: &str, ext: &str) -> PathBuf {
    let first = dir.join(format!("{stem}.{ext}"));
    if !first.exists() {
        return first;
    }
    (2..).map(|n| dir.join(format!("{stem} {n}.{ext}"))).find(|p| !p.exists()).unwrap_or(first)
}

fn place(path: &Path) -> (PathBuf, String) {
    let dir = path.parent().unwrap_or(Path::new(".")).to_path_buf();
    (dir, path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "file".into()))
}

fn save(dir: &Path, stem: &str, ext: &str, bytes: &[u8]) -> Result<PathBuf, String> {
    let to = free(dir, stem, ext);
    fs::write(&to, bytes).map_err(say)?;
    Ok(to)
}

pub fn to_jpg(path: &Path) -> Result<PathBuf, String> {
    let (dir, stem) = place(path);
    save(&dir, &stem, "jpg", &jpeg(&picture(path)?, 90)?)
}

pub fn to_small(path: &Path, lang: &str) -> Result<PathBuf, String> {
    let (dir, stem) = place(path);
    let tail = if lang == "en" { "small" } else { "меньше" };
    save(&dir, &format!("{stem} {tail}"), "jpg", &jpeg(&shrink(picture(path)?, SMALL_SIDE), 80)?)
}

/// Картинки по порядку, каждая на своей странице шириной с лист A4.
pub fn to_pdf(paths: &[PathBuf], lang: &str) -> Result<PathBuf, String> {
    let first = paths.first().ok_or_else(|| if lang == "en" { "No pictures".to_string() } else { "Нет картинок".to_string() })?;
    let mut pages = Vec::new();
    for p in paths {
        let img = shrink(picture(p)?, 2400);
        pages.push((img.width(), img.height(), jpeg(&img, 85)?));
    }
    let (dir, stem) = place(first);
    save(&dir, &stem, "pdf", &pdf(&pages))
}

fn pdf(pages: &[(u32, u32, Vec<u8>)]) -> Vec<u8> {
    let mut out = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut at = Vec::new();
    let mut object = |out: &mut Vec<u8>, head: String, body: Option<&[u8]>| {
        at.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{head}\n", at.len()).as_bytes());
        if let Some(body) = body {
            out.extend_from_slice(b"stream\n");
            out.extend_from_slice(body);
            out.extend_from_slice(b"\nendstream\n");
        }
        out.extend_from_slice(b"endobj\n");
    };
    let kids: Vec<String> = (0..pages.len()).map(|i| format!("{} 0 R", 3 + i * 3)).collect();
    object(&mut out, "<< /Type /Catalog /Pages 2 0 R >>".into(), None);
    object(&mut out, format!("<< /Type /Pages /Kids [{}] /Count {} >>", kids.join(" "), pages.len()), None);
    for (i, (w, h, data)) in pages.iter().enumerate() {
        let (pw, ph, id) = (595.0, 595.0 * *h as f64 / (*w).max(1) as f64, 3 + i * 3);
        let draw = format!("q {pw:.2} 0 0 {ph:.2} 0 0 cm /I Do Q");
        object(&mut out, format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {pw:.2} {ph:.2}] /Resources << /XObject << /I {} 0 R >> >> /Contents {} 0 R >>", id + 2, id + 1), None);
        object(&mut out, format!("<< /Length {} >>", draw.len()), Some(draw.as_bytes()));
        object(&mut out, format!("<< /Type /XObject /Subtype /Image /Width {w} /Height {h} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>", data.len()), Some(data));
    }
    let start = out.len();
    let mut tail = format!("xref\n0 {}\n0000000000 65535 f \n", at.len() + 1);
    for a in &at {
        tail.push_str(&format!("{a:010} 00000 n \n"));
    }
    tail.push_str(&format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n", at.len() + 1));
    out.extend_from_slice(tail.as_bytes());
    out
}

/// Всё в один архив, папки — целиком. Одинаковые имена получают номер.
pub fn to_zip(paths: &[PathBuf], lang: &str) -> Result<PathBuf, String> {
    let first = paths.first().ok_or_else(|| if lang == "en" { "Shelf is empty".to_string() } else { "Полка пуста".to_string() })?;
    let (dir, stem) = place(first);
    let to = free(&dir, &stem, "zip");
    let done = pack(&to, paths);
    if done.is_err() {
        let _ = fs::remove_file(&to);
    }
    done.map(|_| to)
}

fn pack(to: &Path, paths: &[PathBuf]) -> Result<(), String> {
    let mut zip = zip::ZipWriter::new(std::io::BufWriter::new(fs::File::create(to).map_err(say)?));
    let mut taken = std::collections::HashSet::new();
    for p in paths {
        let (_, stem) = place(p);
        let ext = p.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
        let mut name = format!("{stem}{ext}");
        let mut n = 2;
        while !taken.insert(name.to_lowercase()) {
            name = format!("{stem} {n}{ext}");
            n += 1;
        }
        put(&mut zip, p, &name, to)?;
    }
    zip.finish().map(|_| ()).map_err(say)
}

fn put<W: std::io::Write + std::io::Seek>(zip: &mut zip::ZipWriter<W>, path: &Path, name: &str, own: &Path) -> Result<(), String> {
    // ссылки могут вести по кругу, а сам архив внутрь себя не кладём
    let about = fs::symlink_metadata(path).map_err(say)?;
    if about.file_type().is_symlink() || path == own {
        return Ok(());
    }
    let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated).large_file(about.len() > 0xF000_0000);
    if about.is_dir() {
        zip.add_directory(name, opts).map_err(say)?;
        for e in fs::read_dir(path).map_err(say)?.flatten() {
            put(zip, &e.path(), &format!("{name}/{}", e.file_name().to_string_lossy()), own)?;
        }
        return Ok(());
    }
    zip.start_file(name, opts).map_err(say)?;
    std::io::copy(&mut fs::File::open(path).map_err(say)?, zip).map_err(say)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("maestro_files_{name}_{}", std::process::id()));
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn pictures_become_smaller_and_the_original_stays() {
        let d = folder("small");
        let src = d.join("фото.png");
        image::RgbaImage::from_fn(3000, 1500, |x, _| image::Rgba([x as u8, 40, 90, 255])).save(&src).unwrap();
        let before = fs::read(&src).unwrap();
        let small = to_small(&src, "ru").unwrap();
        assert_eq!(small.file_name().unwrap().to_string_lossy(), "фото меньше.jpg");
        let img = picture(&small).unwrap();
        assert_eq!((img.width(), img.height()), (2000, 1000));
        assert!(to_small(&src, "ru").unwrap().ends_with("фото меньше 2.jpg"));
        assert_eq!(picture(&to_jpg(&src).unwrap()).unwrap().width(), 3000);
        assert_eq!(fs::read(&src).unwrap(), before);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn transparent_lies_on_white() {
        let img = DynamicImage::ImageRgba8(image::RgbaImage::from_pixel(8, 8, image::Rgba([0, 0, 0, 0])));
        assert_eq!(flat(&img).get_pixel(3, 3).0, [255, 255, 255]);
    }

    #[test]
    fn pdf_has_a_page_for_every_picture_and_true_offsets() {
        let d = folder("pdf");
        let paths: Vec<PathBuf> = [(40, 60), (90, 30)]
            .iter()
            .enumerate()
            .map(|(i, (w, h))| {
                let p = d.join(format!("p{i}.png"));
                RgbImage::from_pixel(*w, *h, Rgb([10, 20, 30])).save(&p).unwrap();
                p
            })
            .collect();
        let out = fs::read(to_pdf(&paths, "ru").unwrap()).unwrap();
        let text = String::from_utf8_lossy(&out);
        assert!(text.contains("/Count 2") && text.trim_end().ends_with("%%EOF"));
        let start: usize = text.rsplit("startxref\n").next().unwrap().lines().next().unwrap().parse().unwrap();
        assert!(out[start..].starts_with(b"xref"));
        let table = String::from_utf8_lossy(&out[start..]).into_owned();
        for (i, row) in table.lines().skip(3).take(8).enumerate() {
            let at: usize = row[..10].parse().unwrap();
            assert!(out[at..].starts_with(format!("{} 0 obj", i + 1).as_bytes()), "{row}");
        }
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn zip_keeps_names_folders_and_twins() {
        let d = folder("zip");
        let sub = d.join("Папка");
        fs::create_dir_all(&sub).unwrap();
        fs::write(d.join("заметка.txt"), "один").unwrap();
        fs::write(sub.join("заметка.txt"), "два").unwrap();
        let zip = to_zip(&[d.join("заметка.txt"), sub.join("заметка.txt"), sub.clone()], "ru").unwrap();
        assert!(zip.ends_with("заметка.zip"));
        let mut z = zip::ZipArchive::new(fs::File::open(&zip).unwrap()).unwrap();
        let mut names: Vec<String> = z.file_names().map(|n| n.unwrap().into_owned()).collect();
        names.sort();
        assert_eq!(names, ["Папка/", "Папка/заметка.txt", "заметка 2.txt", "заметка.txt"]);
        let mut text = String::new();
        std::io::Read::read_to_string(&mut z.by_name("заметка 2.txt").unwrap(), &mut text).unwrap();
        assert_eq!(text, "два");
        let _ = fs::remove_dir_all(&d);
    }
}
