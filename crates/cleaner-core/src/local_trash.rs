use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use serde::{Deserialize, Serialize};

use crate::models::{format_io_error, now_timestamp_string, now_unix_secs};
use crate::platform::{PlatformContext, TrashProvider};
use crate::safety::{is_protected_with, is_symlink_or_reparse_point};
use crate::scanners::dir_size;

pub const TRASH_DIR_NAME: &str = ".UltimateCleanerTrash";
const MANIFEST_FILE: &str = "manifest.json";
const ITEMS_SUBDIR: &str = "items";

static TRASH_SEQ: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TrashedItem {
    pub id: String,
    pub original_path: PathBuf,
    pub trashed_path: PathBuf,
    pub size: u64,
    pub is_dir: bool,
    pub trashed_at_ts: i64,
    pub trashed_at_display: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct TrashManifest {
    items: Vec<TrashedItem>,
}

pub struct LocalTrash {
    root: PathBuf,
    ctx: PlatformContext,
}

impl LocalTrash {
    pub fn new(root: PathBuf, ctx: PlatformContext) -> Self {
        Self { root, ctx }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    fn manifest_path(&self) -> PathBuf {
        self.root.join(MANIFEST_FILE)
    }

    fn items_dir(&self) -> PathBuf {
        self.root.join(ITEMS_SUBDIR)
    }

    fn ensure_structure(&self) -> Result<(), String> {
        fs::create_dir_all(self.items_dir()).map_err(|e| format_io_error(&e))?;
        let nomedia = self.root.join(".nomedia");
        if !nomedia.exists() {
            let _ = fs::write(&nomedia, b"");
        }
        Ok(())
    }

    fn load_manifest(&self) -> TrashManifest {
        let path = self.manifest_path();
        let Ok(raw) = fs::read_to_string(&path) else {
            return TrashManifest::default();
        };
        serde_json::from_str::<TrashManifest>(&raw).unwrap_or_default()
    }

    fn save_manifest(&self, manifest: &TrashManifest) -> Result<(), String> {
        self.ensure_structure()?;
        let path = self.manifest_path();
        let tmp = path.with_extension("json.tmp");
        let json = serde_json::to_string_pretty(manifest)
            .map_err(|e| format!("Sérialisation de la corbeille impossible : {e}"))?;
        fs::write(&tmp, json).map_err(|e| format_io_error(&e))?;
        fs::rename(&tmp, &path).map_err(|e| format_io_error(&e))
    }

    pub fn list_items(&self) -> Vec<TrashedItem> {
        let mut items: Vec<TrashedItem> = self
            .load_manifest()
            .items
            .into_iter()
            .filter(|entry| entry.trashed_path.exists())
            .collect();
        items.sort_by(|a, b| b.trashed_at_ts.cmp(&a.trashed_at_ts));
        items
    }

    pub fn total_bytes(&self) -> u64 {
        self.list_items().iter().map(|i| i.size).sum()
    }

    pub fn move_to_trash(&mut self, path: &Path) -> Result<TrashedItem, String> {
        if is_protected_with(path, &[], &self.ctx) {
            return Err("Chemin protégé refusé".into());
        }
        if is_symlink_or_reparse_point(path) {
            return Err("Lien symbolique non suivi".into());
        }
        let meta = fs::symlink_metadata(path).map_err(|e| format_io_error(&e))?;
        let is_dir = meta.is_dir();
        let size = if is_dir {
            let cancel = AtomicBool::new(false);
            dir_size(path, &[], &self.ctx, &cancel)
        } else {
            meta.len()
        };

        self.ensure_structure()?;

        let ts = now_unix_secs();
        let seq = TRASH_SEQ.fetch_add(1, Ordering::Relaxed);
        let id = format!("{ts}_{seq}");
        let file_name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "element".into());
        let safe_name = file_name.replace(['/', '\\', '\0'], "_");
        let dest = self.items_dir().join(format!("{id}_{safe_name}"));

        move_path(path, &dest, is_dir)?;

        let item = TrashedItem {
            id,
            original_path: path.to_path_buf(),
            trashed_path: dest,
            size,
            is_dir,
            trashed_at_ts: ts,
            trashed_at_display: now_timestamp_string(),
        };

        let mut manifest = self.load_manifest();
        manifest.items.retain(|i| i.trashed_path.exists());
        manifest.items.push(item.clone());
        self.save_manifest(&manifest)?;

        Ok(item)
    }

    pub fn restore_item(&mut self, id: &str) -> Result<PathBuf, String> {
        let mut manifest = self.load_manifest();
        let Some(pos) = manifest.items.iter().position(|i| i.id == id) else {
            return Err("Élément introuvable dans la corbeille.".into());
        };
        let entry = manifest.items[pos].clone();
        if !entry.trashed_path.exists() {
            manifest.items.remove(pos);
            let _ = self.save_manifest(&manifest);
            return Err("Le fichier n'existe plus dans la corbeille.".into());
        }
        if entry.original_path.exists() {
            return Err(
                "Conflit : un élément existe déjà à l'emplacement d'origine (non écrasé).".into(),
            );
        }
        if let Some(parent) = entry.original_path.parent()
            && !parent.exists()
        {
            fs::create_dir_all(parent).map_err(|e| format_io_error(&e))?;
        }
        move_path(&entry.trashed_path, &entry.original_path, entry.is_dir)?;
        manifest.items.remove(pos);
        self.save_manifest(&manifest)?;
        Ok(entry.original_path)
    }

    pub fn delete_permanently(&mut self, id: &str) -> Result<u64, String> {
        let mut manifest = self.load_manifest();
        let Some(pos) = manifest.items.iter().position(|i| i.id == id) else {
            return Err("Élément introuvable dans la corbeille.".into());
        };
        let entry = manifest.items[pos].clone();
        remove_entry_path(&entry.trashed_path, entry.is_dir)?;
        manifest.items.remove(pos);
        self.save_manifest(&manifest)?;
        Ok(entry.size)
    }

    pub fn empty_all(&mut self) -> Result<(usize, u64), String> {
        let manifest = self.load_manifest();
        let mut count = 0usize;
        let mut freed = 0u64;
        let mut remaining = Vec::new();
        let mut first_error: Option<String> = None;

        for entry in manifest.items {
            if !entry.trashed_path.exists() {
                continue;
            }
            match remove_entry_path(&entry.trashed_path, entry.is_dir) {
                Ok(()) => {
                    count += 1;
                    freed = freed.saturating_add(entry.size);
                }
                Err(e) => {
                    if first_error.is_none() {
                        first_error = Some(e);
                    }
                    remaining.push(entry);
                }
            }
        }

        // Nettoie aussi d'éventuels résidus orphelins dans items/ s'il n'y a plus d'éléments suivis.
        if remaining.is_empty()
            && let Ok(entries) = fs::read_dir(self.items_dir())
        {
            for res in entries.flatten() {
                let p = res.path();
                let is_dir = fs::symlink_metadata(&p)
                    .map(|m| m.is_dir())
                    .unwrap_or(false);
                let _ = remove_entry_path(&p, is_dir);
            }
        }

        self.save_manifest(&TrashManifest { items: remaining })?;
        if let Some(err) = first_error
            && count == 0
        {
            return Err(err);
        }
        Ok((count, freed))
    }
}

impl TrashProvider for LocalTrash {
    fn trash_item(&mut self, path: &Path) -> Result<(), String> {
        self.move_to_trash(path).map(|_| ())
    }

    fn empty_trash(&mut self) -> Result<(), String> {
        self.empty_all().map(|_| ())
    }

    fn max_trash_item_bytes(&self) -> Option<u64> {
        None
    }
}

fn remove_entry_path(path: &Path, is_dir: bool) -> Result<(), String> {
    if !path.exists() {
        return Ok(());
    }
    if is_dir {
        fs::remove_dir_all(path).map_err(|e| format_io_error(&e))
    } else {
        fs::remove_file(path).map_err(|e| format_io_error(&e))
    }
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> std::io::Result<()> {
    fs::create_dir_all(dst)?;
    for entry_res in fs::read_dir(src)? {
        let entry = entry_res?;
        let src_path = entry.path();
        let dst_path = dst.join(entry.file_name());
        let meta = fs::symlink_metadata(&src_path)?;
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_dir() {
            copy_dir_recursive(&src_path, &dst_path)?;
        } else {
            fs::copy(&src_path, &dst_path)?;
        }
    }
    Ok(())
}

fn move_path(src: &Path, dst: &Path, is_dir: bool) -> Result<(), String> {
    match fs::rename(src, dst) {
        Ok(()) => Ok(()),
        Err(rename_err) => {
            // Repli copie + suppression en cas de déplacement inter-volumes.
            if is_dir {
                copy_dir_recursive(src, dst).map_err(|_| format_io_error(&rename_err))?;
                fs::remove_dir_all(src).map_err(|e| format_io_error(&e))
            } else {
                fs::copy(src, dst).map_err(|_| format_io_error(&rename_err))?;
                fs::remove_file(src).map_err(|e| format_io_error(&e))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    static DIR_COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_workspace(label: &str) -> (PathBuf, PathBuf, PlatformContext) {
        let id = DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!(
            "urc_local_trash_test_{}_{}_{}",
            std::process::id(),
            id,
            label
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let trash_dir = root.join(TRASH_DIR_NAME);
        let ctx = PlatformContext {
            platform: crate::platform::TargetPlatform::current(),
            home_dir: None,
            trash_dir: Some(trash_dir.clone()),
            temp_dir: None,
            cache_dirs: Vec::new(),
            android_storage_root: None,
        };
        (root, trash_dir, ctx)
    }

    #[test]
    fn test_move_list_restore_and_nomedia() {
        let (root, trash_dir, ctx) = temp_workspace("restore");
        let file = root.join("photo.jpg");
        fs::write(&file, b"image-bytes-123").unwrap();

        let mut trash = LocalTrash::new(trash_dir.clone(), ctx);
        let trashed = trash.move_to_trash(&file).unwrap();
        assert!(!file.exists());
        assert!(trashed.trashed_path.exists());
        assert!(trash_dir.join(".nomedia").exists());
        assert_eq!(trash.list_items().len(), 1);
        assert_eq!(trash.total_bytes(), 15);

        let restored = trash.restore_item(&trashed.id).unwrap();
        assert_eq!(restored, file);
        assert!(file.exists());
        assert_eq!(fs::read(&file).unwrap(), b"image-bytes-123");
        assert!(trash.list_items().is_empty());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn test_restore_conflict_does_not_overwrite() {
        let (root, trash_dir, ctx) = temp_workspace("conflict");
        let file = root.join("doc.pdf");
        fs::write(&file, b"old-pdf").unwrap();

        let mut trash = LocalTrash::new(trash_dir, ctx);
        let trashed = trash.move_to_trash(&file).unwrap();

        fs::write(&file, b"new-pdf").unwrap();
        let err = trash.restore_item(&trashed.id).unwrap_err();
        assert!(err.contains("Conflit"));
        assert_eq!(fs::read(&file).unwrap(), b"new-pdf");
        assert_eq!(trash.list_items().len(), 1);

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn test_empty_all_removes_files_and_dirs() {
        let (root, trash_dir, ctx) = temp_workspace("empty");
        let f1 = root.join("a.tmp");
        let sub = root.join("cache_dir");
        fs::create_dir_all(&sub).unwrap();
        fs::write(&f1, b"12345").unwrap();
        fs::write(sub.join("b.bin"), b"67890").unwrap();

        let mut trash = LocalTrash::new(trash_dir, ctx);
        trash.move_to_trash(&f1).unwrap();
        trash.move_to_trash(&sub).unwrap();
        assert_eq!(trash.list_items().len(), 2);

        let (count, freed) = trash.empty_all().unwrap();
        assert_eq!(count, 2);
        assert_eq!(freed, 10);
        assert!(trash.list_items().is_empty());

        let _ = fs::remove_dir_all(&root);
    }
}
