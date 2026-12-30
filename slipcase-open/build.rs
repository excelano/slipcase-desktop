//! Embed the Windows application manifest, and do nothing else ever.
//!
//! It exists for one line of XML, the DPI declaration in
//! `packaging/windows/slipcase.manifest`: a message box and a tray icon are
//! what a person sees of this program, and an unaware process has both
//! bitmap-stretched.
//!
//! The usual way to embed a manifest is `rc.exe` or `windres`, and a build
//! should need a Rust toolchain and nothing else. This prints two linker
//! arguments, and the linker that was already linking the binary does the
//! embedding.
//!
//! Author: David M. Anderson
//! Built with AI assistance (Claude, Anthropic)

#![forbid(unsafe_code)]

use std::path::Path;

fn main() {
    // Beside the rest of this platform's files rather than at the crate root,
    // which is the same rule everything else under `packaging/` follows.
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("packaging")
        .join("windows")
        .join("slipcase.manifest");

    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed={}", manifest.display());

    // **Read from the environment and not from `cfg!`.** A build script is
    // compiled for the host, so `cfg!(windows)` in here answers about the
    // machine doing the building rather than the machine being built for — and
    // this repository does cross-check the Windows target from Linux, which
    // would take the wrong branch.
    let os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if os != "windows" || env != "msvc" {
        return;
    }

    // `/MANIFEST:EMBED` is MSVC's, which is why the guard above tests the
    // environment as well as the operating system: a `windows-gnu` target links
    // with something that would not understand it.
    //
    // Named rather than blanket, so that this applies to the binary that has a
    // dialog to draw and would silently follow along to any other the package
    // grew later.
    for arg in [
        "/MANIFEST:EMBED",
        &format!("/MANIFESTINPUT:{}", manifest.display()),
    ] {
        println!("cargo:rustc-link-arg-bin=slipcase-open={arg}");
    }
}
