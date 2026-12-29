//! File shelf storing up to 20 absolute paths (never copies, modifies, or deletes files on disk).
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

pub const MAX_ITEMS: usize = 20;
const SHELF_FILE: &str = "shelf.json";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ShelfItem {
    pub id: String,
    pub path: String,
    pub name: String,
    pub kind: String, // "image" | "file" | "folder"
    pub size: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub thumb: Option<String>,
}

#[derive(Default)]
pub struct Shelf {
    items: Vec<ShelfItem>,
    dir: Option<PathBuf>,
    next_id: u64,
}

impl Shelf {
    pub fn load(dir: PathBuf) -> Self {
        let path = dir.join(SHELF_FILE);
        let mut items: Vec<ShelfItem> = fs::read_to_string(&path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        items.retain(|it| Path::new(&it.path).exists());
        if items.len() > MAX_ITEMS {
            items.truncate(MAX_ITEMS);
        }
        for it in &mut items {
            it.thumb = None;
        }
        let max_id = items
            .iter()
            .filter_map(|i| i.id.parse::<u64>().ok())
            .max()
            .unwrap_or(0);
        Self { items, dir: Some(dir), next_id: max_id + 1 }
    }

    #[cfg(test)]
    pub fn memory() -> Self {
        Self { items: vec![], dir: None, next_id: 1 }
    }

    pub fn add_paths(&mut self, paths: Vec<String>) -> usize {
        let mut added = 0;
        for raw in paths {
            let p = Path::new(raw.trim());
            if !p.exists() {
                continue;
            }
            let abs = fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
            let abs_str = strip_verbatim(abs.to_string_lossy().into_owned());
            if self.items.iter().any(|it| it.path.eq_ignore_ascii_case(&abs_str)) {
                continue;
            }
            while self.items.len() >= MAX_ITEMS {
                self.items.remove(0);
            }
            let meta = fs::metadata(&abs).ok();
            let is_dir = meta.as_ref().map(|m| m.is_dir()).unwrap_or(false);
            let kind = if is_dir {
                "folder"
            } else if is_image_ext(&abs) {
                "image"
            } else {
                "file"
            };
            let size = if is_dir { 0 } else { meta.map(|m| m.len()).unwrap_or(0) };
            let name = abs
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| abs_str.clone());
            let thumb = make_thumb(&abs, kind);
            let id = self.next_id.to_string();
            self.next_id += 1;
            self.items.push(ShelfItem {
                id,
                path: abs_str,
                name,
                kind: kind.into(),
                size,
                thumb,
            });
            added += 1;
        }
        if added > 0 {
            self.save();
        }
        added
    }

    /// Картинки к файлам на диск не пишутся: после запуска их рисуем заново, в стороне от окна.
    pub fn without_thumbs(&self) -> Vec<(String, String, String)> {
        self.items.iter().filter(|i| i.thumb.is_none()).map(|i| (i.id.clone(), i.path.clone(), i.kind.clone())).collect()
    }

    pub fn set_thumb(&mut self, id: &str, thumb: Option<String>) {
        if let Some(it) = self.items.iter_mut().find(|i| i.id == id) {
            it.thumb = thumb;
        }
    }

    /// Пути по номерам; без номеров — вся полка. `images` оставляет только картинки.
    pub fn paths(&self, ids: &[String], images: bool) -> Vec<PathBuf> {
        self.items
            .iter()
            .filter(|i| (ids.is_empty() || ids.contains(&i.id)) && (!images || i.kind == "image"))
            .map(|i| PathBuf::from(&i.path))
            .collect()
    }

    pub fn clear(&mut self) {
        self.items.clear();
        self.save();
    }

    pub fn remove(&mut self, id: &str) -> bool {
        let before = self.items.len();
        self.items.retain(|it| it.id != id);
        let removed = self.items.len() < before;
        if removed {
            self.save();
        }
        removed
    }

    pub fn get(&self, id: &str) -> Option<&ShelfItem> {
        self.items.iter().find(|it| it.id == id)
    }

    pub fn snapshot_event(&self) -> Value {
        json!({ "type": "shelf", "list": self.items })
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    fn save(&self) {
        let Some(dir) = &self.dir else { return };
        let _ = fs::create_dir_all(dir);
        let tmp = dir.join(format!("{SHELF_FILE}.tmp"));
        let target = dir.join(SHELF_FILE);
        // Save without large base64 thumbnails? Keep them out and regenerate on load if desired,
        // or store lightweight paths only so disk stays tiny.
        let slim: Vec<ShelfItem> = self
            .items
            .iter()
            .map(|it| ShelfItem { thumb: None, ..it.clone() })
            .collect();
        if let Ok(data) = serde_json::to_vec_pretty(&slim) {
            if fs::write(&tmp, data).is_ok() {
                if fs::rename(&tmp, &target).is_err() {
                    let _ = fs::remove_file(&target);
                    let _ = fs::rename(&tmp, &target);
                }
            }
        }
    }
}

fn strip_verbatim(s: String) -> String {
    if let Some(rest) = s.strip_prefix(r"\\?\") {
        if rest.starts_with(r"UNC\") {
            format!(r"\\{}", &rest[4..])
        } else {
            rest.to_string()
        }
    } else {
        s
    }
}

fn is_image_ext(path: &Path) -> bool {
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "png" | "jpg" | "jpeg" | "webp" | "bmp" | "gif"
    )
}

pub fn make_thumb(path: &Path, kind: &str) -> Option<String> {
    if kind == "image" {
        if let Ok(meta) = fs::metadata(path) {
            // Avoid loading giant raw images into memory just for a tiny shelf thumbnail
            if meta.len() <= 20 * 1024 * 1024 {
                if let Ok(img) = crate::files::picture(path) {
                    use base64::Engine;
                    let thumb = img.thumbnail(260, 180);
                    let b64 = |b: Vec<u8>| base64::engine::general_purpose::STANDARD.encode(b);
                    let mut buf = std::io::Cursor::new(Vec::new());
                    if !thumb.color().has_alpha() {
                        if let Ok(bytes) = crate::files::jpeg(&thumb, 82) {
                            return Some(format!("data:image/jpeg;base64,{}", b64(bytes)));
                        }
                    } else if thumb.write_to(&mut buf, image::ImageFormat::Png).is_ok() {
                        return Some(format!("data:image/png;base64,{}", b64(buf.into_inner())));
                    }
                }
            }
        }
    }
    #[cfg(any(windows, target_os = "macos"))]
    {
        return crate::platform::shelf_os::file_icon_data_url(&path.to_string_lossy());
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn tmp_dir(name: &str) -> PathBuf {
        let n = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
        let d = std::env::temp_dir().join(format!("maestro_shelf_{name}_{n}"));
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn enforces_max_20_and_never_deletes_original_files() {
        let d = tmp_dir("max20");
        let mut shelf = Shelf::memory();
        let mut files = vec![];
        for i in 0..25 {
            let p = d.join(format!("file_{i}.txt"));
            fs::write(&p, format!("hello {i}")).unwrap();
            files.push(p.to_string_lossy().into_owned());
        }
        shelf.add_paths(files.clone());
        assert_eq!(shelf.len(), MAX_ITEMS);
        // Remove an item from shelf — file must still exist on disk
        let first_id = shelf.items[0].id.clone();
        let first_path = shelf.items[0].path.clone();
        assert!(shelf.remove(&first_id));
        assert!(Path::new(&first_path).exists());
        assert_eq!(shelf.len(), MAX_ITEMS - 1);
        // Deduplication
        let dup_added = shelf.add_paths(vec![files[24].clone()]);
        assert_eq!(dup_added, 0);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn persists_paths_and_ignores_missing() {
        let d = tmp_dir("persist");
        let f = d.join("keep.txt");
        fs::write(&f, "data").unwrap();
        let mut shelf = Shelf::load(d.clone());
        shelf.add_paths(vec![f.to_string_lossy().into_owned()]);
        assert_eq!(shelf.len(), 1);
        assert_eq!(shelf.items[0].kind, "file");
        assert_eq!(shelf.items[0].size, 4);

        let reloaded = Shelf::load(d.clone());
        assert_eq!(reloaded.len(), 1);
        let _ = fs::remove_dir_all(&d);
    }
}
