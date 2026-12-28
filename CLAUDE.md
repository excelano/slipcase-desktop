# CLAUDE.md

Slipcase, one product in two crates and two programs installed side by side. The root package
is `slipcase-desktop`, the window. The workspace member `slipcase-open/` is the engine and
command line that opens a content file in its own application and writes edits back; it is
what a double-click starts. Each has a `DESIGN.md`, and a bare `DESIGN` in a crate's
source means its own.

## The window

A desktop application that opens a `.slpc` container, shows its flyleaf as an editable
tree, starts `slipcase-open` to open the content file, and makes a container out of a file a
person chooses. Presented as **Slipcase**; the crate and
the binary are `slipcase-desktop`. It parses no containers: every read, write and verdict
comes from `slpc` in `excelano/slpc-rust`, and behavior that library lacks goes into that
library. The flyleaf tree is `flyleaf::render` from `excelano/flyleaf`, called once from
`src/main.rs` with `RequiredKeys`; behavior the widget lacks goes there. `SPEC.md` in
`excelano/slipcase` is the authority on the format and this repository neither restates nor
amends it. `DESIGN.md` here is the authority on the application.

## Commands

    ./check.sh                        # before every commit: fmt, clippy, both suites
    cargo build --release --workspace
    cargo check --workspace --target x86_64-pc-windows-msvc    # cross-check from Linux
    cargo run --example corpus -- /path/to/slipcase/conformance   # a command, never a test
    ./packaging/linux/check-libraries.sh               # needs a display
    ./packaging/debian/build-deb.sh && ./packaging/debian/check-upgrade.sh
    ./packaging/macos/build-app.sh
    powershell -ExecutionPolicy Bypass -File packaging\windows\check-imports.ps1
    ./po/update-po.sh                 # after changing any sentence a person reads
    ./po/pseudo.sh                    # then a debug build with POTEXT_LANG=en-x-pseudo

The target directory may not be `./target`: `[build] target-dir` moves it and no
environment variable says so, which is why the packaging scripts ask `cargo metadata`.
Releases: the apps in excelano/shipping, run from this directory. There is no release document.

## Rules for the window

Stay inside your own platform's arm: its `#[cfg]` arm of `src/opens_with.rs` and its directory
under `packaging/`. Reviewing another platform's arm
is worth doing and is how the worst defects here were found; what you cannot settle from
here goes to David rather than into a guess. `src/lib.rs` is `forbid(unsafe_code)` and does
not move; `src/main.rs` is `deny`, lifted for `src/opened_document.rs` alone, where macOS
delivers a double-clicked container as an Apple Event. A second such module is David's
decision. Nothing in this crate compiles C, and the check is always the artifact rather
than the manifest — `cargo tree -i cc` is non-empty and always will be
(`~/notes/pure_rust_preference.md`). Each platform has its own artifact check because each
had the same defect: `check-imports.ps1` walks the PE import table, `check-libraries.sh`
reads `/proc/PID/maps` under both display backends, and `build-app.sh` refuses a symbol no
public framework header declares. A `cargo update` or an `eframe` bump that moves winit off
the version `[patch.crates-io]` pins stops the patch applying, which is the moment to check whether the release it
lands on carries the `private-apple-apis` gate. No table maps filenames to types: what the
card says about a content file is what the platform said, and where it will not answer the card
says nothing (`DESIGN.md` §3). Every test's doc comment says what defect it would catch,
and a new test is broken deliberately once to watch it fail.

## slipcase-open

Double-click a
`.slpc`, the content file opens in whatever application normally handles it, and edits made
there are written back into the container. No flyleaf UI, no preview, no container
browsing. The engine is `src/lib.rs` and its modules, with no dependency on how the tool
presents itself; `src/main.rs` is the command line over it, which DESIGN §9 keeps as the
floor beneath the notifications and the tray. Every security-relevant decision —
validation, policy, the launch path, the write-back — lives in the engine, once, for all
three platforms. `DESIGN.md` is the reasoning.

**The verdict comes from the tool, never from its output.** Take the status from the
command: a pipeline through `grep` and `head` reports the first test binary's result and
exits zero while the second is failing. A gate that fails is a gate; a line that looks
reassuring is not.

**Five runs rather than one, and this is not caution.** The suite watches real directories
through the platform's notifier, and event timing moves with load. A watcher test that
passed on its first run has not been tested.

**Assert what the code guarantees, not what it happened to do.** `pump` decides from the
bytes, whether the content file differs from what the container holds, and not from how many
events arrived, because the event count is a function of how busy the machine is. A test
that counts events, or reads state a pump may or may not have reached yet, is measuring
the machine.

**A causal claim in a comment or a commit message is a finding and needs the same evidence
as one.** Before writing down *why* something broke, revert the fix and watch a test fail;
if it does not fail, say what was measured and stop there. An unproven claim in a doc
comment is worse than no comment, because the next reader cannot tell it apart from a
proven one.

**The catalog is declared in the engine, not in `main`.** `resident` composes every
report and every question and hands them to a `Channel` that only carries them, so DESIGN
§9's boundary holds for language too. What is translated is what the tool says about your
files — a notification, a question, the button on one, a line of `sessions`, the clause
`recover::State` renders. What is not is what it says about itself: `--help` is clap's, and
the `policy` report prints paths in a fixed-width table built to the width of English, read
beside the documentation and pasted into bug reports. **`Choice::key` is never translated
and `Choice::label` always is**: the key is what the notification service is handed and
echoes back, and `from_key` matches on it, so a German key is a button whose press this
build cannot recognize. `po/update-po.sh` is the only way the catalogs move, and
`po/pseudo.sh` with `POTEXT_LANG=en-x-pseudo` is what finds a sentence that never went
through `t`.
