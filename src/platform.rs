use std::fs;
use std::path::PathBuf;

use cleaner_core::platform::PlatformContext;

pub fn collect_desktop_cache_dirs() -> Vec<PathBuf> {
    let mut caches: Vec<PathBuf> = Vec::new();
    if let Some(base) = dirs::cache_dir() {
        if cfg!(windows) {
            for browser in [
                "Google/Chrome/User Data",
                "Microsoft/Edge/User Data",
                "BraveSoftware/Brave-Browser/User Data",
            ] {
                if let Ok(profiles) = fs::read_dir(base.join(browser)) {
                    for profile in profiles.filter_map(Result::ok) {
                        for name in ["Cache", "Code Cache", "GPUCache"] {
                            caches.push(profile.path().join(name));
                        }
                    }
                }
            }
            for name in ["pip/Cache", "npm-cache", "D3DSCache", "CrashDumps"] {
                caches.push(base.join(name));
            }
            if let Some(roaming) = dirs::config_dir() {
                for name in [
                    "discord/Cache",
                    "discord/Code Cache",
                    "Code/Cache",
                    "Code/CachedData",
                ] {
                    caches.push(roaming.join(name));
                }
            }
        } else {
            for name in [
                "google-chrome",
                "chromium",
                "Google/Chrome",
                "BraveSoftware",
                "microsoft-edge",
                "Microsoft Edge",
                "thumbnails",
                "pip",
            ] {
                caches.push(base.join(name));
            }
        }
        for firefox in [
            "Mozilla/Firefox/Profiles",
            "mozilla/firefox",
            "Firefox/Profiles",
        ] {
            if let Ok(profiles) = fs::read_dir(base.join(firefox)) {
                caches.extend(
                    profiles
                        .filter_map(Result::ok)
                        .map(|p| p.path().join("cache2")),
                );
            }
        }
    }
    caches
}

pub fn desktop_platform_context() -> PlatformContext {
    PlatformContext::desktop(
        dirs::home_dir(),
        Some(std::env::temp_dir()),
        collect_desktop_cache_dirs(),
    )
}
