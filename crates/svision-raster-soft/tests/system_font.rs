// Copyright (C) 2027 Diego Iastrubni <diegoiast@gmail.com>
// SPDX-License-Identifier: MIT

//! The default font is the system family the application names: the
//! rasterizer draws with it, not only measures with it.

use svision_core::{DefaultFace, set_default_face};
use svision_raster_soft::load_default_font;

/// The name of the default font, as its file names it.
fn default_font_name() -> Option<String> {
    load_default_font().and_then(|font| font.name().map(str::to_string))
}

#[test]
#[cfg(all(unix, not(target_os = "macos")))]
fn the_named_family_is_the_default_font() {
    // Needs the family installed, as on a system with fontconfig.
    if std::process::Command::new("fc-match")
        .args(["--format=%{file}", "Noto Sans"])
        .output()
        .map(|out| !String::from_utf8_lossy(&out.stdout).contains("Noto"))
        .unwrap_or(true)
    {
        return;
    }
    set_default_face(DefaultFace {
        family: Some("Noto Sans".to_string()),
        ..DefaultFace::default()
    });
    let name = default_font_name();
    set_default_face(DefaultFace::default());
    let name = name.expect("the default font loads");
    assert!(name.contains("Noto Sans"), "the default font is {name:?}");
}

/// Whether fontconfig finds `family`, so the face tests can run.
#[cfg(all(unix, not(target_os = "macos")))]
fn installed(family: &str) -> bool {
    std::process::Command::new("fc-match")
        .args(["--format=%{family}", family])
        .output()
        .map(|out| String::from_utf8_lossy(&out.stdout).contains(family))
        .unwrap_or(false)
}

#[test]
#[cfg(all(unix, not(target_os = "macos")))]
fn a_bold_face_is_the_family_s_bold_file() {
    if !installed("Noto Sans") {
        return;
    }
    let regular = svision_raster_soft::load_face("Noto Sans", false, false).expect("regular");
    let bold = svision_raster_soft::load_face("Noto Sans", true, false).expect("bold");
    assert!(bold.name().unwrap_or_default().contains("Bold"));
    assert_ne!(regular.name(), bold.name());
}

#[test]
#[cfg(all(unix, not(target_os = "macos")))]
fn a_spec_asks_for_its_own_family_and_face() {
    use std::rc::Rc;
    use svision_core::FontSpec;
    use svision_raster_soft::FaceCache;

    if !installed("Noto Sans") {
        return;
    }
    let base = load_default_font().expect("a default font");
    let faces = FaceCache::with_base(Rc::clone(&base));

    let mut spec = FontSpec::new(16.0);
    spec.family = Some("Noto Sans".to_string());
    spec.bold = true;
    let face = faces.face(&spec);
    assert!(face.name().unwrap_or_default().contains("Bold"));

    // A family that is not installed is not replaced by another font: the
    // default face is used.
    let mut missing = FontSpec::new(16.0);
    missing.family = Some("No Such Family Anywhere".to_string());
    assert_eq!(faces.face(&missing).name(), base.name());
}
