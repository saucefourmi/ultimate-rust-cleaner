use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use image::GenericImageView;
use image::imageops::FilterType;
use walkdir::WalkDir;

use crate::models::{Item, ScanReport, SkippedEntry, file_modified_ts, format_io_error};
use crate::platform::PlatformContext;
use crate::safety::{is_protected_with, is_symlink_or_reparse_point};

const IMAGE_EXTENSIONS: [&str; 8] = ["jpg", "jpeg", "png", "gif", "webp", "bmp", "tif", "tiff"];

fn is_image_path(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|ext| IMAGE_EXTENSIONS.contains(&ext.to_lowercase().as_str()))
        .unwrap_or(false)
}

pub fn compute_dhash_and_dims(path: &Path) -> Result<(u64, u32, u32), String> {
    let img = image::open(path).map_err(|e| format!("Image illisible : {e}"))?;
    let (w, h) = img.dimensions();
    let gray = img.to_luma8();
    let small = image::imageops::resize(&gray, 9, 8, FilterType::Triangle);
    let mut hash = 0u64;
    for y in 0..8u32 {
        for x in 0..8u32 {
            let left = small.get_pixel(x, y)[0];
            let right = small.get_pixel(x + 1, y)[0];
            if left > right {
                hash |= 1u64 << (y * 8 + x);
            }
        }
    }
    Ok((hash, w, h))
}

pub fn hamming_distance(a: u64, b: u64) -> u32 {
    (a ^ b).count_ones()
}

pub fn load_thumbnail_rgba(path: &Path, max_dim: u32) -> Result<(usize, usize, Vec<u8>), String> {
    let img = image::open(path).map_err(|e| format!("Aperçu indisponible : {e}"))?;
    let thumb = img.thumbnail(max_dim, max_dim).to_rgba8();
    let (w, h) = thumb.dimensions();
    Ok((w as usize, h as usize, thumb.into_raw()))
}

pub fn load_thumbnail_png(path: &Path, max_dim: u32) -> Result<Vec<u8>, String> {
    let img = image::open(path).map_err(|e| format!("Aperçu indisponible : {e}"))?;
    let thumb = img.thumbnail(max_dim, max_dim);
    let mut cursor = std::io::Cursor::new(Vec::new());
    thumb
        .write_to(&mut cursor, image::ImageFormat::Png)
        .map_err(|e| format!("Encodage miniature impossible : {e}"))?;
    Ok(cursor.into_inner())
}

struct UnionFind {
    parent: Vec<usize>,
}

impl UnionFind {
    fn new(n: usize) -> Self {
        Self {
            parent: (0..n).collect(),
        }
    }

    fn find(&mut self, mut x: usize) -> usize {
        while self.parent[x] != x {
            self.parent[x] = self.parent[self.parent[x]];
            x = self.parent[x];
        }
        x
    }

    fn union(&mut self, a: usize, b: usize) {
        let ra = self.find(a);
        let rb = self.find(b);
        if ra != rb {
            self.parent[rb] = ra;
        }
    }
}

struct PhotoCandidate {
    path: PathBuf,
    size: u64,
    hash: u64,
    width: u32,
    height: u32,
    modified_ts: Option<i64>,
}

pub fn scan_similar_photos(
    folder: &Path,
    max_distance: u32,
    excluded_dirs: &[PathBuf],
    ctx: &PlatformContext,
    cancel: &AtomicBool,
    on_progress: &mut dyn FnMut(usize, String, Option<f32>),
) -> ScanReport {
    let mut skipped = Vec::new();
    let mut paths = Vec::new();
    let mut scanned_count = 0usize;

    on_progress(0, "Recherche des photos…".into(), Some(0.05));
    for entry_res in WalkDir::new(folder)
        .follow_links(false)
        .into_iter()
        .filter_entry(|e| {
            if e.depth() == 0 {
                return true;
            }
            if is_symlink_or_reparse_point(e.path()) {
                return false;
            }
            let name = e.file_name().to_string_lossy().to_lowercase();
            !(e.file_type().is_dir()
                && matches!(
                    name.as_str(),
                    ".git"
                        | "node_modules"
                        | "appdata"
                        | ".thumbnails"
                        | ".ultimatecleanertrash"
                        | ".trash"
                ))
                && !is_protected_with(e.path(), excluded_dirs, ctx)
        })
    {
        if cancel.load(Ordering::Relaxed) {
            return ScanReport {
                items: Vec::new(),
                skipped,
                cancelled: true,
                scanned_count,
            };
        }
        scanned_count += 1;
        let entry = match entry_res {
            Ok(e) => e,
            Err(e) => {
                let p = e
                    .path()
                    .map(Path::to_path_buf)
                    .unwrap_or_else(|| folder.to_path_buf());
                let reason = e
                    .io_error()
                    .map(format_io_error)
                    .unwrap_or_else(|| e.to_string());
                skipped.push(SkippedEntry::new(p, reason));
                continue;
            }
        };
        if !entry.file_type().is_file() || !is_image_path(entry.path()) {
            continue;
        }
        match entry.metadata() {
            Ok(meta) => paths.push((entry.into_path(), meta)),
            Err(e) => {
                let reason = e
                    .io_error()
                    .map(format_io_error)
                    .unwrap_or_else(|| e.to_string());
                skipped.push(SkippedEntry::new(entry.into_path(), reason));
            }
        }
    }

    let total = paths.len();
    let mut candidates = Vec::with_capacity(total);
    for (idx, (path, meta)) in paths.into_iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            return ScanReport {
                items: Vec::new(),
                skipped,
                cancelled: true,
                scanned_count,
            };
        }
        let frac = if total > 0 {
            0.15 + 0.70 * (idx as f32 / total as f32)
        } else {
            0.85
        };
        on_progress(
            scanned_count,
            format!("Analyse visuelle ({}/{total})…", idx + 1),
            Some(frac),
        );
        match compute_dhash_and_dims(&path) {
            Ok((hash, width, height)) => candidates.push(PhotoCandidate {
                path,
                size: meta.len(),
                hash,
                width,
                height,
                modified_ts: file_modified_ts(&meta),
            }),
            Err(reason) => skipped.push(SkippedEntry::new(path, reason)),
        }
    }

    on_progress(
        scanned_count,
        "Regroupement des photos similaires…".into(),
        Some(0.92),
    );
    let n = candidates.len();
    let mut uf = UnionFind::new(n);
    for i in 0..n {
        if cancel.load(Ordering::Relaxed) {
            return ScanReport {
                items: Vec::new(),
                skipped,
                cancelled: true,
                scanned_count,
            };
        }
        for j in (i + 1)..n {
            if hamming_distance(candidates[i].hash, candidates[j].hash) <= max_distance {
                uf.union(i, j);
            }
        }
    }

    let mut clusters: HashMap<usize, Vec<usize>> = HashMap::new();
    for i in 0..n {
        clusters.entry(uf.find(i)).or_default().push(i);
    }

    let mut groups: Vec<Vec<usize>> = clusters.into_values().filter(|g| g.len() > 1).collect();
    groups.sort_by_key(|g| {
        let sum: u64 = g.iter().map(|&idx| candidates[idx].size).sum();
        std::cmp::Reverse(sum)
    });

    let mut items = Vec::new();
    for (g_idx, mut group) in groups.into_iter().enumerate() {
        let group_id = g_idx + 1;
        group.sort_by(|&a, &b| {
            let ca = &candidates[a];
            let cb = &candidates[b];
            let pixels_a = u64::from(ca.width) * u64::from(ca.height);
            let pixels_b = u64::from(cb.width) * u64::from(cb.height);
            pixels_b
                .cmp(&pixels_a)
                .then_with(|| cb.size.cmp(&ca.size))
                .then_with(|| ca.path.cmp(&cb.path))
        });
        let best_hash = candidates[group[0]].hash;
        for (pos, idx) in group.into_iter().enumerate() {
            let c = &candidates[idx];
            let dist = hamming_distance(best_hash, c.hash);
            let info = if pos == 0 {
                format!("Groupe {group_id} : Meilleure photo (à garder)")
            } else {
                format!("Groupe {group_id} : similaire (diff. {dist})")
            };
            items.push(
                Item::new(c.path.clone(), c.size, info, pos > 0)
                    .with_group(group_id)
                    .with_modified(c.modified_ts)
                    .with_dimensions(c.width, c.height)
                    .with_similarity(dist),
            );
        }
    }

    ScanReport {
        items,
        skipped,
        cancelled: false,
        scanned_count,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageBuffer, Rgb};
    use std::fs;
    use std::sync::atomic::AtomicU64;

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_dir(label: &str) -> PathBuf {
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "urc_core_similar_test_{}_{}_{}",
            std::process::id(),
            id,
            label
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write_gradient_png(path: &Path, w: u32, h: u32, invert: bool) {
        let img = ImageBuffer::from_fn(w, h, |x, y| {
            let base_r = ((x * 255) / w.max(1)) as u8;
            let base_g = ((y * 255) / h.max(1)) as u8;
            let base_b = (((x + y) * 127) / (w + h).max(1)) as u8;
            if invert {
                Rgb([255 - base_r, 255 - base_g, 255 - base_b])
            } else {
                Rgb([base_r, base_g, base_b])
            }
        });
        img.save(path).unwrap();
    }

    #[test]
    fn test_similar_photos_groups_resized_and_keeps_best() {
        let dir = temp_dir("resized");
        let big = dir.join("photo_hd.png");
        let small = dir.join("photo_petite.png");
        let other = dir.join("autre.png");
        // Cache miniatures Android à ignorer
        let thumb_dir = dir.join(".thumbnails");
        fs::create_dir_all(&thumb_dir).unwrap();
        write_gradient_png(&thumb_dir.join("thumb.png"), 32, 32, false);

        write_gradient_png(&big, 128, 128, false);
        write_gradient_png(&small, 48, 48, false);
        write_gradient_png(&other, 128, 128, true);

        let cancel = AtomicBool::new(false);
        let ctx = PlatformContext::default();
        let report = scan_similar_photos(&dir, 4, &[], &ctx, &cancel, &mut |_, _, _| {});
        assert!(!report.cancelled);
        assert_eq!(report.items.len(), 2);

        let kept = report.items.iter().find(|i| !i.checked).unwrap();
        let copy = report.items.iter().find(|i| i.checked).unwrap();
        assert_eq!(kept.path, big);
        assert_eq!(kept.dimensions, Some((128, 128)));
        assert_eq!(copy.path, small);
        assert_eq!(copy.dimensions, Some((48, 48)));
        assert!(!report.items.iter().any(|i| i.path == other));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_hamming_distance_basic() {
        assert_eq!(hamming_distance(0b1010, 0b1010), 0);
        assert_eq!(hamming_distance(0b1010, 0b1111), 2);
    }

    #[test]
    fn test_corrupt_image_is_skipped_gracefully() {
        let dir = temp_dir("corrupt");
        let bad = dir.join("casse.jpg");
        fs::write(&bad, b"ceci n est pas une image").unwrap();

        let cancel = AtomicBool::new(false);
        let ctx = PlatformContext::default();
        let report = scan_similar_photos(&dir, 8, &[], &ctx, &cancel, &mut |_, _, _| {});
        assert!(report.items.is_empty());
        assert_eq!(report.skipped.len(), 1);
        assert_eq!(report.skipped[0].path, bad);

        let _ = fs::remove_dir_all(&dir);
    }
}
