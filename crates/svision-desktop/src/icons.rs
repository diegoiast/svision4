// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! Where icons come from: the folders the application ships, then the
//! desktop's icon theme.
//!
//! An application adds its folders with [`add_icon_dir`], before its window
//! is made. A folder is searched as an XDG icon theme is laid out, in any
//! depth: `16/actions/document-open.svg`, `scalable/actions/…`, or flat
//! files. For a size, a file in a folder named for that size wins, then a
//! scalable one (an SVG, or a folder named `scalable`), then the closest
//! size. The desktop's theme is used after them, on Linux only.

use std::{
    path::{Path, PathBuf},
    sync::Mutex,
};

static ICON_DIRS: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

/// Adds a folder of icons the application ships. Folders are searched in the
/// order added, before the desktop's icon theme.
pub fn add_icon_dir(dir: impl Into<PathBuf>) {
    ICON_DIRS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .push(dir.into());
}

/// The file of the icon called `name` at `size` pixels: from the folders
/// the application added ([`add_icon_dir`]), then from the desktop's icon
/// theme ([`DesktopLook::find_icon`](crate::DesktopLook::find_icon)).
pub fn find_icon(name: &str, size: u16) -> Option<PathBuf> {
    let dirs = ICON_DIRS
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .clone();
    dirs.iter()
        .find_map(|dir| find_in_dir(dir, name, size))
        .or_else(|| crate::look().find_icon(name, size))
}

/// How deep folders are searched below an icon folder.
const MAX_DEPTH: usize = 6;

/// The best file called `name` (with an image extension) under `dir`, for
/// `size` pixels. See the module's rules.
pub(crate) fn find_in_dir(dir: &Path, name: &str, size: u16) -> Option<PathBuf> {
    let mut best: Option<(u32, PathBuf)> = None;
    search(dir, dir, name, size, 0, &mut best);
    best.map(|(_, path)| path)
}

fn search(
    root: &Path,
    dir: &Path,
    name: &str,
    size: u16,
    depth: usize,
    best: &mut Option<(u32, PathBuf)>,
) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        if path.is_dir() {
            if depth < MAX_DEPTH {
                search(root, &path, name, size, depth + 1, best);
            }
            continue;
        }
        if path.file_stem().and_then(|stem| stem.to_str()) != Some(name) {
            continue;
        }
        let Some(extension) = path.extension().and_then(|ext| ext.to_str()) else {
            continue;
        };
        let format = match extension.to_ascii_lowercase().as_str() {
            "svg" => 0,
            "png" => 1,
            _ => continue,
        };
        // The folders above the file name the size it is drawn at, if any.
        let fit = path
            .strip_prefix(root)
            .ok()
            .and_then(|relative| relative.parent())
            .into_iter()
            .flat_map(|folders| folders.iter())
            .filter_map(|folder| folder.to_str())
            .map(|folder| size_fit(folder, size))
            .min()
            .unwrap_or(1000);
        let score = fit * 2 + format;
        if best.as_ref().is_none_or(|(known, _)| score < *known) {
            *best = Some((score, path));
        }
    }
}

/// How well a folder called `folder` fits `size`: 0 for that exact size, 1
/// for a scalable one, then 2 plus the distance in sizes; 1000 when the
/// folder names no size.
fn size_fit(folder: &str, size: u16) -> u32 {
    if folder == "scalable" {
        return 1;
    }
    // "16" or "16x16": the first number is the size.
    let number = folder.split('x').next().unwrap_or("");
    match number.parse::<u32>() {
        Ok(pixels) if pixels == u32::from(size) => 0,
        Ok(pixels) => 2 + pixels.abs_diff(u32::from(size)),
        Err(_) => 1000,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fresh folder under the system's temporary directory, with files.
    fn folder(name: &str, files: &[&str]) -> PathBuf {
        let root =
            std::env::temp_dir().join(format!("svision-icons-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for file in files {
            let path = root.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, b"").unwrap();
        }
        root
    }

    #[test]
    fn the_file_for_the_size_wins() {
        let root = folder(
            "sizes",
            &[
                "16/actions/open.png",
                "22/actions/open.svg",
                "scalable/actions/open.svg",
            ],
        );
        let at = |size| find_in_dir(&root, "open", size).unwrap();
        assert!(at(16).ends_with("16/actions/open.png"));
        assert!(at(22).ends_with("22/actions/open.svg"));
        assert!(at(24).ends_with("scalable/actions/open.svg"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_scalable_icon_serves_any_size_and_the_closest_size_is_the_fallback() {
        let root = folder("scalable", &["scalable/actions/open.svg"]);
        assert!(
            find_in_dir(&root, "open", 16)
                .unwrap()
                .ends_with("scalable/actions/open.svg")
        );
        let _ = std::fs::remove_dir_all(&root);

        let root = folder("closest", &["16/actions/open.svg", "48/actions/open.svg"]);
        assert!(
            find_in_dir(&root, "open", 20)
                .unwrap()
                .ends_with("16/actions/open.svg")
        );
        assert!(
            find_in_dir(&root, "open", 40)
                .unwrap()
                .ends_with("48/actions/open.svg")
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_name_not_in_the_folder_is_not_found() {
        let root = folder("missing", &["16/actions/open.svg", "16/actions/open.txt"]);
        assert!(find_in_dir(&root, "open", 16).is_some());
        assert!(find_in_dir(&root, "close", 16).is_none());
        assert!(find_in_dir(&root, "open.txt", 16).is_none());
        let _ = std::fs::remove_dir_all(&root);
    }
}
