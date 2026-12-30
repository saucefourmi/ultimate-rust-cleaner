use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum TargetPlatform {
    Windows,
    Android,
    Unix,
}

impl TargetPlatform {
    pub fn current() -> Self {
        if cfg!(windows) {
            Self::Windows
        } else if cfg!(target_os = "android") {
            Self::Android
        } else {
            Self::Unix
        }
    }

    pub fn is_case_insensitive_fs(self) -> bool {
        matches!(self, Self::Windows)
    }
}

#[derive(Clone, Debug)]
pub struct PlatformContext {
    pub platform: TargetPlatform,
    pub home_dir: Option<PathBuf>,
    pub trash_dir: Option<PathBuf>,
    pub temp_dir: Option<PathBuf>,
    pub cache_dirs: Vec<PathBuf>,
    pub android_storage_root: Option<PathBuf>,
}

impl PlatformContext {
    pub fn desktop(
        home_dir: Option<PathBuf>,
        temp_dir: Option<PathBuf>,
        cache_dirs: Vec<PathBuf>,
    ) -> Self {
        Self {
            platform: TargetPlatform::current(),
            home_dir,
            trash_dir: None,
            temp_dir,
            cache_dirs,
            android_storage_root: None,
        }
    }

    pub fn android(storage_root: PathBuf, trash_dir: PathBuf) -> Self {
        Self {
            platform: TargetPlatform::Android,
            home_dir: None,
            trash_dir: Some(trash_dir),
            temp_dir: None,
            cache_dirs: Vec::new(),
            android_storage_root: Some(storage_root),
        }
    }
}

impl Default for PlatformContext {
    fn default() -> Self {
        Self {
            platform: TargetPlatform::current(),
            home_dir: None,
            trash_dir: None,
            temp_dir: Some(std::env::temp_dir()),
            cache_dirs: Vec::new(),
            android_storage_root: None,
        }
    }
}

pub trait TrashProvider {
    fn trash_item(&mut self, path: &Path) -> Result<(), String>;
    fn empty_trash(&mut self) -> Result<(), String>;
    fn max_trash_item_bytes(&self) -> Option<u64> {
        None
    }
}

pub struct FnTrashProvider<F, E>
where
    F: FnMut(&Path) -> Result<(), String>,
    E: FnMut() -> Result<(), String>,
{
    pub trash_fn: F,
    pub empty_fn: E,
    pub max_bytes: Option<u64>,
}

impl<F, E> TrashProvider for FnTrashProvider<F, E>
where
    F: FnMut(&Path) -> Result<(), String>,
    E: FnMut() -> Result<(), String>,
{
    fn trash_item(&mut self, path: &Path) -> Result<(), String> {
        (self.trash_fn)(path)
    }

    fn empty_trash(&mut self) -> Result<(), String> {
        (self.empty_fn)()
    }

    fn max_trash_item_bytes(&self) -> Option<u64> {
        self.max_bytes
    }
}
