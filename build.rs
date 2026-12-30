//! Embed the Windows application manifest, and do nothing else ever.
//!
//! `DESIGN.md` §2's rule is that nothing compiles C and that a build needs a
//! Rust toolchain and nothing else. This holds to both: it prints two linker
//! arguments, and the linker that was already linking the binary embeds
//! `packaging/windows/slipcase.manifest`. The obvious way, `rc.exe` or
//! `windres`, would need a resource compiler. Read §2 before adding a second
//! thing here.
//!
//! Author: David M. Anderson
//! Built with AI assistance (Claude, Anthropic)

#![forbid(unsafe_code)]

use std::path::Path;

fn main() {
    // The manifest lives with the rest of this platform's files rather than at
    // the crate root, which is the same rule as staying inside your own
    // directory under `packaging/`.
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("packaging")
        .join("windows")
        .join("slipcase.manifest");

    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed={}", manifest.display());

    // Read from the environment rather than from `cfg!`, because a build script
    // is compiled for the host and `cfg!(windows)` in here answers about the
    // machine doing the building. Cross-checking from Linux with
    // `--target x86_64-pc-windows-msvc` is a thing this repository does, and it
    // would take the wrong branch.
    let os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if os != "windows" || env != "msvc" {
        return;
    }

    // `/MANIFEST:EMBED` is MSVC's, which is why the guard above tests the
    // environment and not just the operating system: a `windows-gnu` target
    // links with something that would not understand it.
    //
    // Named rather than `-bins`, because the package builds two binaries and
    // `corpus` is a console runner that has no window to be aware about.
    for arg in [
        "/MANIFEST:EMBED",
        &format!("/MANIFESTINPUT:{}", manifest.display()),
    ] {
        println!("cargo:rustc-link-arg-bin=slipcase-desktop={arg}");
    }
}
