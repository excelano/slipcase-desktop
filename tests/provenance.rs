//! Whether a content file still says where it came from.
//
// Author: David M. Anderson
// Built with AI assistance (Claude, Anthropic)
//
//! A container is saved, made and extracted from by this application, and each
//! is a place where the platform's mark on a downloaded file could be lost.

use std::path::Path;

/// A container holding `content`, written to `dir`.
fn container(dir: &Path, content: &[u8]) -> std::path::PathBuf {
    let path = dir.join("report.pdf.slpc");
    let mut bytes = Vec::new();
    slpc::pack_reader(
        "report.pdf",
        content,
        slpc::toml_edit::DocumentMut::new(),
        &mut bytes,
    )
    .expect("packs");
    std::fs::write(&path, &bytes).expect("writes");
    path
}

/// Mark `path` the way this platform's downloaders mark a file.
///
/// **Written directly rather than through `slpc::provenance`**, deliberately: a
/// test that marks a file with the code under test asks the library whether it
/// agrees with itself, and passes just as happily if both halves are wrong
/// together. `slpc-rust` has `testsupport` for exactly this and it is a member
/// of that workspace, not reachable from here.
///
/// Returns false where the filesystem will not hold the mark, which is a fact
/// about the machine rather than something this code can answer for.
fn mark_as_downloaded(path: &Path) -> bool {
    #[cfg(target_os = "macos")]
    {
        // `flags;timestamp;agent;event-uuid`. 0083 is what Safari writes for a
        // download it has not yet had assessed.
        xattr::set(path, "com.apple.quarantine", b"0083;68ae0000;Safari;").is_ok()
    }
    #[cfg(target_os = "linux")]
    {
        xattr::set(
            path,
            "user.xdg.origin.url",
            b"https://example.invalid/a.slpc",
        )
        .is_ok()
    }
    #[cfg(target_os = "windows")]
    {
        let mut stream = path.as_os_str().to_os_string();
        stream.push(":Zone.Identifier");
        std::fs::write(
            stream,
            b"[ZoneTransfer]\r\nZoneId=3\r\nHostUrl=https://example.invalid/a.slpc\r\n",
        )
        .is_ok()
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
    {
        let _ = path;
        false
    }
}

/// Editing a container that arrived from elsewhere keeps where it came from.
///
/// **The defect this catches was found by reading a security document and
/// checking its claims.** Every provenance rule in `DESIGN.md` §7 is about
/// extraction — a content file leaving a container. Saving is the same
/// question from the other side and nobody had asked it: `Destination::in_place`
/// replaces a file by renaming a fresh one over it, and a fresh file carries no
/// mark, so changing one key and pressing Save stripped whatever the platform
/// had recorded. Every content file extracted afterwards was unmarked too,
/// because carrying copies from the container.
///
/// Fixed in `slpc` 0.3.7 and held there by a test of its own. This is the same
/// property asked of the application, through the save path the window uses,
/// because that is what a person meets. Skipped where the filesystem will not
/// hold a mark, announced rather than passed quietly.
#[test]
fn saving_an_edit_keeps_where_the_container_came_from() {
    let dir = tempfile::tempdir().expect("a temporary directory");
    let path = container(dir.path(), b"the content file\n");

    if !mark_as_downloaded(&path) {
        eprintln!("skipped: this filesystem will not hold a mark");
        return;
    }
    assert!(slpc::provenance::arrived_from_elsewhere(&path));

    let mut opened = slipcase_desktop::Opened::open(&path);
    opened
        .flyleaf
        .as_mut()
        .expect("a document")
        .tree_mut()
        .insert("title", slpc::toml_edit::value("edited"));
    assert!(matches!(
        opened.save(None, &dir.path().join("locks")).expect("saves"),
        slipcase_desktop::Saved::Written
    ));

    assert!(
        slpc::provenance::arrived_from_elsewhere(&path),
        "the save laundered the container"
    );

    // And the edit actually landed, or the assertion above is about a file
    // nothing rewrote.
    let after = slipcase_desktop::Opened::open(&path);
    assert!(
        after
            .flyleaf
            .expect("a document")
            .tree()
            .get("title")
            .is_some_and(|v| v.as_str() == Some("edited")),
        "the edit did not land"
    );
}

/// A content file that arrived from elsewhere still says so after a trip
/// through a container this application made.
///
/// **The defect this catches is packing as a way to launder a download.** A
/// container this process writes carries no mark of its own, so without
/// `create` carrying the content file's onto it the round trip is complete:
/// pack a downloaded file, open the container — which the card then calls
/// local — extract it, and `copy_out` asks `provenance::carry` about a
/// container that records nothing and leaves an unmarked copy of a
/// file it had gated. Every step of that is somebody's ordinary use of the
/// window.
///
/// The whole trip rather than the container alone, because the container's own
/// mark is not what matters to anybody: what matters is the file the operating
/// system is handed at the end of it. Break it by taking the `carry` out of
/// `create` and this fails on the extracted content file as well as on the
/// card.
///
/// Skipped where the filesystem will not hold a mark, announced rather than
/// passed quietly, which is what `saving_an_edit_keeps_where_the_container_came_from`
/// above does for the same reason.
#[test]
fn packing_a_download_does_not_launder_it() {
    let dir = tempfile::tempdir().expect("a temporary directory");
    let content = dir.path().join("report.pdf");
    std::fs::write(&content, b"the content file").expect("writes the content file");

    if !mark_as_downloaded(&content) {
        eprintln!("skipped: this filesystem will not hold a mark");
        return;
    }

    let into = dir.path().join("report.pdf.slpc");
    let made = slipcase_desktop::create(&content, &into, &slipcase_desktop::Watch::new())
        .expect("makes a container");
    let slipcase_desktop::Created::Written { provenance, .. } = made else {
        panic!("a container was not made");
    };
    assert_eq!(provenance, None, "the mark could not be carried");

    // What the card reads.
    assert!(
        slipcase_desktop::Opened::open(&into).from_elsewhere,
        "the container does not say where its content file came from"
    );

    // And what the operating system would be handed.
    let out = tempfile::tempdir().expect("a temporary directory");
    let extracted =
        match slipcase_desktop::extract(&into, out.path(), &slipcase_desktop::Watch::new()) {
            Ok(slipcase_desktop::Extracted::Done(path)) => path,
            Ok(slipcase_desktop::Extracted::Cancelled) => panic!("an unwatched copy was cancelled"),
            Err(e) => panic!("extraction failed: {e}"),
        };
    assert!(
        slpc::provenance::arrived_from_elsewhere(&extracted),
        "the content file came back out of the container unmarked"
    );
}
