//! Run the Slipcase conformance corpus against this application.
//!
//! Not a test. It needs a checkout of `excelano/slipcase` with its cases
//! generated, neither of which `cargo test` implies, and a test that has to
//! choose between skipping quietly and failing on a machine that was never
//! going to have those things is worse than a command run on purpose.
//!
//! What it checks that `slpc-rust`'s runner does not is the mapping DESIGN.md
//! §6 states from what the library answers to what the window shows, and that
//! every container built to break a reader produces a rendered state rather
//! than a panic.
//!
//! An example rather than a second binary, so that the package has one
//! executable: `corpus` on a person's PATH is a name that claims nothing and
//! collides with anything.
//
// Author: David M. Anderson
// Built with AI assistance (Claude, Anthropic)

#![forbid(unsafe_code)]
#![warn(clippy::pedantic)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use slpc::toml_edit::DocumentMut;
use slpc::{Error, Malformed};

use slipcase_desktop::{
    add_key, create, extract_at, rename_key, Created, Kind, Opened, Saved, Watch,
};

/// One disagreement, for the report: which case, what this build said about it,
/// and whatever the manifest had to say.
fn detail(c: &Case, said: &str) -> String {
    let mut out = format!("  {}\n      {said}", c.id);
    if !c.note.is_empty() {
        out.push_str("\n      ");
        out.push_str(&c.note);
    }
    out
}

/// One case, as the manifest describes it.
struct Case {
    id: String,
    expect: String,
    note: String,
    file: PathBuf,
}

/// The four answers a case may expect. An `expect` outside these is a manifest
/// this build cannot check rather than a case that failed.
const KNOWN: [&str; 4] = ["accept", "reject", "undetermined", "out-of-scope"];

/// Nothing else opens a scratch copy, so this is a lock left held.
const BUSY: &str = "something else held the lock on a scratch copy";

/// Whether DESIGN.md §6 owes this container a tree past its verdict.
///
/// A conformant container's flyleaf member parsed, so it shows a tree.
/// `undetermined` is the answer given when the flyleaf member could not be
/// read, so there is nothing to show and showing something would contradict the
/// verdict. `reject` and `out-of-scope` each cover rows on both sides of the
/// table: a container with no flyleaf member has no tree, and one whose
/// `content.file` names nothing has one. A 1.1 flyleaf declaring another
/// version has a tree, and a 1.0 container's flyleaf is not one this build
/// reads, which the archive's member names tell apart. Nothing is owed for
/// `reject`, and `None` says so.
fn owed_tree(c: &Case) -> Option<bool> {
    match c.expect.as_str() {
        "accept" => Some(true),
        "out-of-scope" => Some(has_flyleaf_member(&c.file)),
        "undetermined" => Some(false),
        _ => None,
    }
}

fn has_flyleaf_member(file: &Path) -> bool {
    std::fs::File::open(file)
        .ok()
        .and_then(|f| zip::ZipArchive::new(f).ok())
        .is_some_and(|z| {
            z.file_names()
                .any(|n| n.is_ok_and(|n| n == slpc::FLYLEAF_MEMBER))
        })
}

/// Whether DESIGN.md §6 owes this container a content card.
///
/// One row of the table has one. A conformant container is the only kind with a
/// content file this build has located: a container declaring another version
/// has a content file the library deliberately did not look for, and every
/// other row failed before there was a content file to name.
fn owed_card(expect: &str) -> bool {
    expect == "accept"
}

/// An `s` where one is owed. `1 cases` is the tell of a program that was never
/// run on its failing path.
fn s(n: usize) -> &'static str {
    if n == 1 {
        ""
    } else {
        "s"
    }
}

fn main() -> ExitCode {
    let Some(dir) = std::env::args_os().nth(1) else {
        eprintln!(
            "usage: corpus <conformance-directory>\n\n\
             The `conformance` directory of a checkout of excelano/slipcase."
        );
        return ExitCode::FAILURE;
    };
    match run(Path::new(&dir)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("corpus: {e}");
            ExitCode::FAILURE
        }
    }
}

/// What the run has seen.
#[derive(Default)]
struct Report {
    agreed: usize,
    trees: usize,
    cards: usize,
    extracted: usize,
    /// Conformant containers the Open button cannot serve. Not failures: SPEC
    /// §2.5 puts encryption and compression method outside conformance.
    unextractable: Vec<String>,
    rewritten: usize,
    /// Saves refused because a damaged member could not be copied.
    refused: usize,
    renamed: usize,
    replaced: usize,
    packed: usize,
    /// Content files the card refused before anything was pressed, in the same
    /// words extraction then used.
    foretold: usize,
    disagreements: BTreeMap<String, Vec<String>>,
}

impl Report {
    fn disagree(&mut self, what: String, c: &Case, said: &str) {
        self.disagreements
            .entry(what)
            .or_default()
            .push(detail(c, said));
    }

    /// Say what happened, and fail where anything did not agree.
    fn print(&self, total: usize) -> Result<(), String> {
        if self.disagreements.is_empty() {
            println!(
                "{total} cases, all agree. {} showed a flyleaf tree, {} a content card.",
                self.trees, self.cards
            );
            println!(
                "{} of {} content files extracted at their declared length.",
                self.extracted,
                self.extracted + self.unextractable.len()
            );
            for one in &self.unextractable {
                println!("  the Open button cannot serve {one}");
            }
            println!(
                "{} of those the card refused before anything was pressed, in the same words. \
                 Every other content file extracted, but for one whose damage is not in the central \
                 directory the card reads.",
                self.foretold
            );
            println!(
                "{} rewritten through Repack and read back conformant, and untouched when nothing was edited.",
                self.rewritten
            );
            println!(
                "{} saves were refused over a damaged member, and left the file as it was.",
                self.refused
            );
            println!(
                "{} renamed a key and got the others back in the order they were written.",
                self.renamed
            );
            println!(
                "{} had their content file replaced, under its own name and under a new one.",
                self.replaced
            );
            println!(
                "{} content files were packed into a container of their own and read back conformant.",
                self.packed
            );
            return Ok(());
        }

        let failed = total - self.agreed;
        println!("{total} cases: {} agree, {failed} did not.\n", self.agreed);
        for (what, which) in &self.disagreements {
            println!("=== {what}  ({} case{})", which.len(), s(which.len()));
            for line in which {
                println!("{line}");
            }
            println!();
        }
        Err(format!("{failed} of {total} cases did not agree"))
    }
}

fn run(conformance: &Path) -> Result<(), String> {
    let cases = read_manifest(conformance)?;

    // A corpus that could not be found must never come out as agreement. The
    // counts below are worth reading only because these three refused first.
    if cases.is_empty() {
        return Err(format!(
            "{} describes no cases",
            conformance.join("manifest.toml").display()
        ));
    }
    missing_files(&cases)?;
    ungoverned_files(conformance, &cases)?;

    // One directory for all of them. Content file names repeat across the
    // corpus, so each extraction overwrites the last, which is all this needs:
    // the check is that the bytes arrived, not that they stayed.
    let scratch = tempfile::Builder::new()
        .prefix("slipcase-corpus-")
        .tempdir()
        .map_err(|e| format!("no temporary directory to extract into: {e}"))?;

    let mut report = Report::default();
    for c in &cases {
        check(c, scratch.path(), &mut report)?;
    }
    report.print(cases.len())
}

/// One case, against every column of DESIGN.md §6 this build has reached.
fn check(c: &Case, scratch: &Path, report: &mut Report) -> Result<(), String> {
    if !KNOWN.contains(&c.expect.as_str()) {
        return Err(format!(
            "{}: the manifest expects {:?}, which is not one of the four answers this build knows",
            c.id, c.expect
        ));
    }

    let expect = c.expect.as_str();

    let opened = Opened::open(&c.file);
    let mut ok = true;

    let got = opened.verdict_word();
    if got != expect {
        ok = false;
        report.disagree(
            format!("the verdict: expected {expect}, got {got}"),
            c,
            &opened.verdict_line(),
        );
    }

    let shown = opened.flyleaf.is_some();
    if shown {
        report.trees += 1;
    }
    if let Some(owed) = owed_tree(c) {
        if shown != owed {
            ok = false;
            let said = if shown {
                "a tree, where §6 shows the verdict and nothing further"
            } else {
                "no tree, where §6 shows the verdict and the tree"
            };
            report.disagree(
                format!("the tree: a {expect} container showed {said}"),
                c,
                &opened.verdict_line(),
            );
        }
    }

    let card = opened.content.is_some();
    if card {
        report.cards += 1;
    }
    if card != owed_card(expect) {
        ok = false;
        let said = if card {
            "a card, where §6 gives one to a conformant container alone"
        } else {
            "no card, where §6 shows everything"
        };
        report.disagree(
            format!("the card: a {expect} container showed {said}"),
            c,
            &opened.verdict_line(),
        );
    }

    // Only a conformant container has a content file to extract, or a flyleaf
    // worth writing back.
    if expect == "accept" {
        let answers = match damaged(c) {
            None => vec![
                extracts(c, &opened, scratch, report),
                rewrites(c, scratch, report),
                replaces(c, scratch, report),
                packs(c, &opened, scratch, report),
            ],
            Some(Damaged::Content) => vec![
                fails_to_extract(c, &opened, scratch, report),
                refuses_an_edit(c, scratch, report),
                replaces(c, scratch, report),
            ],
            Some(Damaged::Additional) => vec![
                extracts(c, &opened, scratch, report),
                refuses_an_edit(c, scratch, report),
                refuses_a_replacement(c, scratch, report),
                packs(c, &opened, scratch, report),
            ],
        };
        ok &= answers.into_iter().all(|agreed| agreed);
    }

    if ok {
        report.agreed += 1;
    }
    Ok(())
}

/// Which member of a conformant container has a damaged local file header.
///
/// Conformance is read from the central directory, so the container is sound
/// and the member's bytes are out of reach. SPEC §3 has a rewrite preserve
/// every member, so one that would have to copy this member is refused.
enum Damaged {
    Content,
    Additional,
}

fn damaged(c: &Case) -> Option<Damaged> {
    match c.id.as_str() {
        "accept/content-file-local-header-invalid" => Some(Damaged::Content),
        "accept/extra-member-local-header-invalid" => Some(Damaged::Additional),
        _ => None,
    }
}

/// The card cannot foretell this one: it answers from the central directory,
/// which is whole.
fn fails_to_extract(c: &Case, opened: &Opened, scratch: &Path, report: &mut Report) -> bool {
    let said = match extract_into(opened, scratch) {
        Err(Error::Malformed(why @ Malformed::NotAnArchive(_))) => {
            report.unextractable.push(format!("{}: {why}", c.id));
            return true;
        }
        Err(e) => e.to_string(),
        Ok(_) => "it extracted".to_owned(),
    };
    report.disagree(
        "the content file: a damaged one was not refused as damaged".to_owned(),
        c,
        &said,
    );
    false
}

fn refuses_an_edit(c: &Case, scratch: &Path, report: &mut Report) -> bool {
    let Some((copy, _)) = copied(c, scratch, &c.id.replace('/', "-"), report) else {
        return false;
    };
    let mut opened = Opened::open(&copy);
    if !unedited_writes_nothing(c, &copy, &opened, report) {
        return false;
    }
    let added = opened
        .flyleaf
        .as_mut()
        .is_some_and(|d| add_key(d.tree_mut().as_table_mut(), ADDED, Kind::Text));
    if !added {
        report.disagree(
            "the rewrite: a key could not be added".to_owned(),
            c,
            "add_key refused a name no case carries",
        );
        return false;
    }
    refuses(c, &opened, None, report)
}

fn refuses_a_replacement(c: &Case, scratch: &Path, report: &mut Report) -> bool {
    let Some((copy, _)) = copied(c, scratch, &c.id.replace('/', "-"), report) else {
        return false;
    };
    let file = scratch.join(REPLACEMENT);
    if let Err(e) = std::fs::write(&file, NEW_NAME) {
        report.disagree(
            "the replacement: the replacement file could not be written".to_owned(),
            c,
            &e.to_string(),
        );
        return false;
    }
    refuses(c, &Opened::open(&copy), Some(&file), report)
}

/// Whether a save that cannot copy a damaged member is refused and leaves the
/// container on disk as it was.
fn refuses(c: &Case, opened: &Opened, replacing: Option<&Path>, report: &mut Report) -> bool {
    let before = std::fs::read(&opened.path).ok();
    let said = match opened.save(replacing, &opened.path.with_file_name("locks")) {
        Err(Error::Malformed(Malformed::NotAnArchive(_))) => {
            if before.is_some() && std::fs::read(&opened.path).ok() == before {
                report.refused += 1;
                return true;
            }
            "the save was refused and the file changed".to_owned()
        }
        Err(e) => e.to_string(),
        Ok(_) => "the save was not refused".to_owned(),
    };
    report.disagree(
        "the refusal: a member that cannot be copied has to stop the save".to_owned(),
        c,
        &said,
    );
    false
}

/// Whether a content file can be packed into a container of its own.
///
/// The other direction from every other pass here, and the reason it belongs
/// in the harness rather than in a fixture of its own: what `create` is handed
/// is a file on disk under whatever name a container recorded, and the corpus
/// is where the awkward ones are. `accept/content-file-name-bidi-override`
/// alone is worth the pass — its content file is called `report<U+202E>fdp.exe`,
/// and packing it means writing that name into `content.file` and getting it
/// back.
///
/// It extracts again rather than being handed what `extracts` already wrote.
/// That check is about the card and what pressing Open comes to, and threading
/// a path out of it to serve this would make it about two things; the second
/// extraction costs a copy of a content file the corpus already bounds.
///
/// Skipped where the content file cannot be decoded, which is the one
/// conformant container SPEC §2.5 leaves out of reach — there is nothing to
/// pack.
fn packs(c: &Case, opened: &Opened, scratch: &Path, report: &mut Report) -> bool {
    if opened.content.as_ref().is_some_and(|p| !p.can_be_decoded()) {
        return true;
    }
    // A failure here is already reported by `extracts`, which asks the same
    // question first.
    let Ok(content) = extract_into(opened, scratch) else {
        return true;
    };
    // Named after the case rather than after the content file, because content
    // file names repeat across the corpus and this one has to be read back.
    let into = scratch.join(format!("{}.packed.slpc", c.id.replace('/', "-")));

    let made = match create(&content, &into, &Watch::new()) {
        Ok(Created::Written { .. }) => Opened::open(&into),
        Ok(Created::Cancelled) => {
            report.disagree(
                "packing: an unwatched pack was stopped".to_owned(),
                c,
                "nothing asked it to",
            );
            return false;
        }
        Ok(Created::Refused(v)) => {
            report.disagree(
                "packing: what was packed did not read back conformant".to_owned(),
                c,
                &v.to_string(),
            );
            return false;
        }
        Err(e) => {
            report.disagree(
                "packing: the content file would not pack".to_owned(),
                c,
                &e.to_string(),
            );
            return false;
        }
    };

    let Some(card) = &made.content else {
        report.disagree(
            "packing: the container that was packed showed no card".to_owned(),
            c,
            &made.verdict_line(),
        );
        return false;
    };

    // The name the content file went in under is the name the container
    // reports, and it came off a file on disk rather than out of the container
    // it started in — which is what makes the awkward names worth packing.
    let expected = content.file_name().unwrap_or_default().to_string_lossy();
    if card.name != expected {
        report.disagree(
            "packing: the container names a content file other than the file that went in"
                .to_owned(),
            c,
            &format!("{:?} went in, content.file says {:?}", expected, card.name),
        );
        return false;
    }
    let declared = opened.content.as_ref().map_or(0, |p| p.size);
    if card.size != declared {
        report.disagree(
            "packing: the packed content file is a different length".to_owned(),
            c,
            &format!("{} bytes went in, {} came back", declared, card.size),
        );
        return false;
    }

    report.packed += 1;
    true
}

fn copied(c: &Case, scratch: &Path, stem: &str, report: &mut Report) -> Option<(PathBuf, String)> {
    let copy = scratch.join(format!("replace-{stem}.slpc"));
    if let Err(e) = std::fs::copy(&c.file, &copy) {
        report.disagree(
            "the replacement: the case could not be copied to write to".to_owned(),
            c,
            &e.to_string(),
        );
        return None;
    }

    let opened = Opened::open(&copy);
    let Some(content) = &opened.content else {
        report.disagree(
            "the replacement: a conformant container arrived without a card".to_owned(),
            c,
            &opened.verdict_line(),
        );
        return None;
    };
    let own_name = content.name.clone();
    Some((copy, own_name))
}

/// Whether the content file can be replaced, DESIGN.md §5's second explicit
/// action.
///
/// Twice, because the two cases are different writes. Under the content file's
/// own name the flyleaf has nothing to say, so it has to come back byte for
/// byte: the corpus holds a document with a byte order mark and one with CRLF
/// line endings, and both would be rewritten by a build that handed the
/// document over when nobody had edited it. Under a new name `content.file`
/// has to move with the content file, which is the one key a replacement may
/// change.
///
/// This runs on every conformant case, the encrypted content file included.
/// Nothing reads that member to replace it, so a container the Open button
/// cannot serve is still one whose content file can be swapped out.
///
/// On a copy. The corpus is the arbiter and nothing here may change it.
fn replaces(c: &Case, scratch: &Path, report: &mut Report) -> bool {
    let stem = c.id.replace('/', "-");
    let Some((copy, own_name)) = copied(c, scratch, &stem, report) else {
        return false;
    };

    // Content file names repeat across the corpus, so each case gets a
    // directory to hold a file under the name its own container uses.
    let holding = scratch.join(format!("replacement-{stem}"));
    if let Err(e) = std::fs::create_dir_all(&holding) {
        report.disagree(
            "the replacement: no directory to hold the replacement file".to_owned(),
            c,
            &e.to_string(),
        );
        return false;
    }

    // Through `content_path` for the same reason `extract` goes through it: the
    // first name below is the container's, and on Windows a handful of names
    // are devices wherever they appear rather than files in a directory.
    // `accept/content-file-name-windows-reserved` is the case that found this,
    // and it found it by hanging the whole run rather than by disagreeing.
    let named = |name: &str| slpc::content_path(&holding, name);
    let (Ok(same), Ok(renamed)) = (named(&own_name), named(REPLACEMENT)) else {
        report.disagree(
            "the replacement: the holding directory could not be named".to_owned(),
            c,
            "content_path refused the holding directory",
        );
        return false;
    };
    for (path, bytes) in [(&same, SAME_NAME), (&renamed, NEW_NAME)] {
        if let Err(e) = std::fs::write(path, bytes) {
            report.disagree(
                "the replacement: the replacement file could not be written".to_owned(),
                c,
                &e.to_string(),
            );
            return false;
        }
    }

    let before = match slpc::Container::open(&copy) {
        Ok(container) => container.flyleaf_bytes().to_vec(),
        Err(e) => {
            report.disagree(
                "the replacement: the copy could not be read".to_owned(),
                c,
                &e.to_string(),
            );
            return false;
        }
    };

    if !swapped(c, &copy, &same, &own_name, SAME_NAME, report) {
        return false;
    }

    // The one thing this write may not have touched.
    match slpc::Container::open(&copy) {
        Ok(container) if container.flyleaf_bytes() == before => {}
        Ok(_) => {
            report.disagree(
                "the replacement: replacing the content file rewrote a flyleaf nobody edited"
                    .to_owned(),
                c,
                "the flyleaf member came back with different bytes",
            );
            return false;
        }
        Err(e) => {
            report.disagree(
                "the replacement: the replaced container could not be read".to_owned(),
                c,
                &e.to_string(),
            );
            return false;
        }
    }

    if !swapped(c, &copy, &renamed, REPLACEMENT, NEW_NAME, report) {
        return false;
    }

    // The old name is gone from the document as well as from the archive.
    let after = Opened::open(&copy);
    let document = after
        .flyleaf
        .as_ref()
        .map(flyleaf::flyleaf_core::Document::render)
        .unwrap_or_default();
    if !document.contains(REPLACEMENT) {
        report.disagree(
            "the replacement: content.file did not move with the content file".to_owned(),
            c,
            &document,
        );
        return false;
    }

    report.replaced += 1;
    true
}

/// Put a file in as the content file and read the container back.
fn swapped(
    c: &Case,
    copy: &Path,
    file: &Path,
    name: &str,
    bytes: &[u8],
    report: &mut Report,
) -> bool {
    let opened = Opened::open(copy);
    match opened.save(Some(file), &copy.with_file_name("locks")) {
        Ok(Saved::Written) => {}
        Ok(Saved::Unchanged) => {
            report.disagree(
                "the replacement: a content file to write is something to write".to_owned(),
                c,
                "save said nothing had changed",
            );
            return false;
        }
        Ok(Saved::Busy) => {
            report.disagree("the replacement: not written".to_owned(), c, BUSY);
            return false;
        }
        Ok(Saved::Refused(v)) => {
            report.disagree(
                "the replacement: what was written did not read back conformant".to_owned(),
                c,
                &v.to_string(),
            );
            return false;
        }
        Err(e) => {
            report.disagree(
                "the replacement: the write failed".to_owned(),
                c,
                &e.to_string(),
            );
            return false;
        }
    }

    let after = Opened::open(copy);
    if after.verdict_word() != "accept" {
        report.disagree(
            "the replacement: the container is no longer conformant".to_owned(),
            c,
            &after.verdict_line(),
        );
        return false;
    }

    let Some(card) = &after.content else {
        report.disagree(
            "the replacement: the replaced container has no card".to_owned(),
            c,
            &after.verdict_line(),
        );
        return false;
    };
    if card.name != name || card.size != bytes.len() as u64 {
        report.disagree(
            "the replacement: the card describes something other than what went in".to_owned(),
            c,
            &format!(
                "{} at {} bytes, expecting {name} at {}",
                card.name,
                card.size,
                bytes.len()
            ),
        );
        return false;
    }

    // And the bytes themselves, which is the only proof that the member holds
    // the file and not a reference to it.
    let out = copy.with_extension("content");
    match extract_at(copy, &out, &Watch::new()) {
        Ok(_) => {}
        Err(e) => {
            report.disagree(
                "the replacement: the new content file would not come back out".to_owned(),
                c,
                &e.to_string(),
            );
            return false;
        }
    }
    match std::fs::read(&out) {
        Ok(got) if got == bytes => true,
        Ok(got) => {
            report.disagree(
                "the replacement: the content file that came back is not the one that went in"
                    .to_owned(),
                c,
                &format!("{} bytes back, {} in", got.len(), bytes.len()),
            );
            false
        }
        Err(e) => {
            report.disagree(
                "the replacement: the extracted content file could not be read".to_owned(),
                c,
                &e.to_string(),
            );
            false
        }
    }
}

/// What goes in under the content file's own name, and under a new one.
/// Different lengths, so a check that read the wrong one would not pass by
/// accident.
const SAME_NAME: &[u8] = b"a content file put in under the name the container already used";
const NEW_NAME: &[u8] = b"a content file put in under a name of its own";

/// The new name, distinctive enough not to collide with a member the corpus
/// put in a container on purpose.
const REPLACEMENT: &str = "x-slipcase-desktop-replacement.bin";

/// Whether the container survives being written back: untouched when nothing
/// was edited, and still conformant when something was.
///
/// On a copy. The corpus is the arbiter and nothing here may change it.
fn rewrites(c: &Case, scratch: &Path, report: &mut Report) -> bool {
    let copy = scratch.join(format!("rewrite-{}.slpc", c.id.replace('/', "-")));
    if let Err(e) = std::fs::copy(&c.file, &copy) {
        report.disagree(
            "the rewrite: the case could not be copied to write to".to_owned(),
            c,
            &e.to_string(),
        );
        return false;
    }

    let untouched = Opened::open(&copy);
    let order_before = top_level_keys(&untouched);

    unedited_writes_nothing(c, &copy, &untouched, report)
        && edited_round_trips(c, &copy, &order_before, report)
        && rename_round_trips(c, &copy, &order_before, report)
}

/// The key added a moment ago, renamed, saved, and read back.
///
/// `rename_key` takes every entry out of the table and puts it back, which is
/// what keeps a renamed key in its place. Doing that to 37 real documents is
/// the check worth having: what could go wrong is the other keys moving.
fn rename_round_trips(c: &Case, copy: &Path, order_before: &[String], report: &mut Report) -> bool {
    let mut opened = Opened::open(copy);
    let Some(document) = opened.flyleaf.as_mut() else {
        return false;
    };
    if !rename_key(document.tree_mut().as_table_mut(), ADDED, RENAMED) {
        report.disagree(
            "the rename: the key added a moment ago would not rename".to_owned(),
            c,
            "rename_key refused a key it had just been shown",
        );
        return false;
    }

    match opened.save(None, &copy.with_file_name("locks")) {
        Ok(Saved::Written) => {}
        Ok(other) => {
            let said = match other {
                Saved::Unchanged => "a rename reported nothing to do".to_owned(),
                Saved::Refused(v) => format!("what was written did not validate: {v}"),
                Saved::Busy => BUSY.to_owned(),
                Saved::Written => unreachable!(),
            };
            report.disagree("the rename: not written".to_owned(), c, &said);
            return false;
        }
        Err(e) => {
            report.disagree("the rename: the save failed".to_owned(), c, &e.to_string());
            return false;
        }
    }

    let again = Opened::open(copy);
    if again.verdict_word() != "accept" {
        report.disagree(
            "the rename: the container is no longer conformant".to_owned(),
            c,
            &again.verdict_line(),
        );
        return false;
    }

    let keys = top_level_keys(&again);
    if !keys.iter().any(|k| k == RENAMED) {
        report.disagree(
            "the rename: the new name is not there".to_owned(),
            c,
            &format!("{keys:?}"),
        );
        return false;
    }

    let others: Vec<String> = keys.into_iter().filter(|k| k != RENAMED).collect();
    if others != order_before {
        report.disagree(
            "the rename: it moved the other keys".to_owned(),
            c,
            &format!("{order_before:?} became {others:?}"),
        );
        return false;
    }

    report.renamed += 1;
    true
}

/// DESIGN.md §5: a container nothing has changed in is not written. Checked on
/// the bytes, because "not written" is a claim about the file.
fn unedited_writes_nothing(c: &Case, copy: &Path, untouched: &Opened, report: &mut Report) -> bool {
    let Ok(before) = std::fs::read(copy) else {
        return false;
    };

    match untouched.save(None, &copy.with_file_name("locks")) {
        Ok(Saved::Unchanged) => {}
        Ok(_) => {
            report.disagree(
                "the rewrite: an unedited container was written anyway".to_owned(),
                c,
                "DESIGN §5 says a container nothing has changed in is not written",
            );
            return false;
        }
        Err(e) => {
            report.disagree(
                "the rewrite: an unedited container would not save".to_owned(),
                c,
                &e.to_string(),
            );
            return false;
        }
    }

    if std::fs::read(copy).ok().as_ref() == Some(&before) {
        true
    } else {
        report.disagree(
            "the rewrite: an unedited save changed the file".to_owned(),
            c,
            "the bytes on disk moved with nothing edited",
        );
        false
    }
}

/// One unknown key added, saved, and read back: still conformant, the edit
/// still there, and the keys still in the order they were written.
fn edited_round_trips(c: &Case, copy: &Path, order_before: &[String], report: &mut Report) -> bool {
    let mut edited = Opened::open(copy);
    let Some(document) = edited.flyleaf.as_mut() else {
        report.disagree(
            "the rewrite: a conformant container had no document to edit".to_owned(),
            c,
            "every accept case parses its flyleaf member",
        );
        return false;
    };
    // SPEC §2.5 leaves unknown keys unconstrained, so adding one keeps every
    // case conformant.
    if !add_key(document.tree_mut().as_table_mut(), ADDED, Kind::Text) {
        report.disagree(
            "the rewrite: a key could not be added".to_owned(),
            c,
            "add_key refused a name no case carries",
        );
        return false;
    }

    match edited.save(None, &copy.with_file_name("locks")) {
        Ok(Saved::Written) => {}
        Ok(Saved::Unchanged) => {
            report.disagree(
                "the rewrite: an edited container was not written".to_owned(),
                c,
                "a key was added and the save reported nothing to do",
            );
            return false;
        }
        Ok(Saved::Busy) => {
            report.disagree("the rewrite: not written".to_owned(), c, BUSY);
            return false;
        }
        Ok(Saved::Refused(v)) => {
            report.disagree(
                "the rewrite: what was written back did not validate".to_owned(),
                c,
                &v.to_string(),
            );
            return false;
        }
        Err(e) => {
            report.disagree("the rewrite: the save failed".to_owned(), c, &e.to_string());
            return false;
        }
    }

    // Read it back as a container rather than as the file just written.
    let again = Opened::open(copy);
    if again.verdict_word() != "accept" {
        report.disagree(
            "the rewrite: the rewritten container is no longer conformant".to_owned(),
            c,
            &again.verdict_line(),
        );
        return false;
    }
    if !again
        .flyleaf
        .as_ref()
        .is_some_and(|d| d.tree().contains_key(ADDED))
    {
        report.disagree(
            "the rewrite: the edit did not survive the round trip".to_owned(),
            c,
            "the key added before saving is not in the container that came back",
        );
        return false;
    }

    // DESIGN.md §4: document order is preserved and never sorted. A rewrite is
    // where that would quietly stop being true.
    let order_after: Vec<String> = top_level_keys(&again)
        .into_iter()
        .filter(|k| k != ADDED)
        .collect();
    if order_after != order_before {
        report.disagree(
            "the rewrite: the keys came back in a different order".to_owned(),
            c,
            &format!("{order_before:?} became {order_after:?}"),
        );
        return false;
    }

    report.rewritten += 1;
    true
}

/// What the added key is renamed to, to exercise renaming on every case.
const RENAMED: &str = "x_slipcase_desktop_renamed";

/// The key this adds to prove a rewrite happened. SPEC §2.5 leaves unknown keys
/// unconstrained, so adding one keeps every case conformant.
const ADDED: &str = "x_slipcase_desktop_corpus";

/// The top-level keys of a container's flyleaf, in document order.
fn top_level_keys(opened: &Opened) -> Vec<String> {
    opened.flyleaf.as_ref().map_or_else(Vec::new, |d| {
        d.tree()
            .as_table()
            .iter()
            .map(|(k, _)| k.to_owned())
            .collect()
    })
}

/// Extract the content file into `dir` under its own name, which `content_path`
/// keeps a file where Windows would find a device.
fn extract_into(opened: &Opened, dir: &Path) -> slpc::Result<PathBuf> {
    let container = slpc::Container::open(&opened.path)?;
    let out = slpc::content_path(dir, container.content_name())?;
    extract_at(&opened.path, &out, &Watch::new())?;
    Ok(out)
}

/// Whether the content file came out whole, and whether a refusal was one
/// SPEC §2.5 allows.
fn extracts(c: &Case, opened: &Opened, scratch: &Path, report: &mut Report) -> bool {
    // What the card said before anything was pressed, to be held against what
    // pressing it does. The pre-flight is only worth having if the two agree:
    // a card that greys the Open button on a content file that would have
    // extracted has taken away something that worked, and one that offers it
    // on a content file that cannot be decoded has put the refusal back where
    // it was.
    let foretold = opened.content.as_ref().and_then(|p| p.unreadable.clone());

    match extract_into(opened, scratch) {
        Ok(path) => {
            if let Some(why) = &foretold {
                report.disagree(
                    "the pre-flight: the card refused a content file that then extracted"
                        .to_owned(),
                    c,
                    why,
                );
                return false;
            }
            let declared = opened.content.as_ref().map_or(0, |p| p.size);
            let arrived = std::fs::metadata(&path)
                .map(|m| m.len())
                .unwrap_or_default();
            if arrived == declared {
                report.extracted += 1;
                return true;
            }
            report.disagree(
                "the content file: extracted a different length than the central directory declared"
                    .to_owned(),
                c,
                &format!("{arrived} bytes arrived, {declared} declared"),
            );
            false
        }
        // A sound container whose content file this build cannot decode. Not a
        // disagreement, and the population the Open button cannot serve.
        Err(Error::Unsupported(u)) => {
            let said = u.to_string();
            match &foretold {
                Some(why) if *why == said => {
                    report.foretold += 1;
                    report.unextractable.push(format!("{}: {u}", c.id));
                    true
                }
                Some(why) => {
                    report.disagree(
                        "the pre-flight: the card refused for a different reason".to_owned(),
                        c,
                        &format!("the card said {why}, extraction said {said}"),
                    );
                    false
                }
                None => {
                    report.disagree(
                        "the pre-flight: the card offered a content file that cannot be decoded"
                            .to_owned(),
                        c,
                        &said,
                    );
                    false
                }
            }
        }
        Err(e) => {
            report.disagree(
                "the content file: a conformant container would not extract".to_owned(),
                c,
                &e.to_string(),
            );
            false
        }
    }
}

/// The cases the manifest describes.
fn read_manifest(conformance: &Path) -> Result<Vec<Case>, String> {
    let path = conformance.join("manifest.toml");
    let text = std::fs::read_to_string(&path).map_err(|e| {
        format!(
            "cannot read {}: {e}. Point this at the `conformance` directory of a checkout of excelano/slipcase.",
            path.display()
        )
    })?;
    let doc: DocumentMut = text
        .parse()
        .map_err(|e| format!("{} is not valid TOML: {e}", path.display()))?;

    let listed = doc
        .get("case")
        .and_then(slpc::toml_edit::Item::as_array_of_tables)
        .ok_or_else(|| format!("{} has no [[case]] tables", path.display()))?;

    let mut cases = Vec::with_capacity(listed.len());
    for (n, t) in listed.iter().enumerate() {
        let string = |key: &str| t.get(key).and_then(|v| v.as_str()).map(str::to_owned);
        let id = string("id").ok_or_else(|| format!("case {n} has no id"))?;
        let expect = string("expect").ok_or_else(|| format!("{id} has no expected verdict"))?;
        // A case whose subject is the container's name on disk says so.
        let file = conformance
            .join("cases")
            .join(string("filename").unwrap_or_else(|| format!("{id}.slpc")));

        cases.push(Case {
            id,
            expect,
            note: string("note").unwrap_or_default(),
            file,
        });
    }
    Ok(cases)
}

/// Refuse a corpus whose cases have not been generated.
fn missing_files(cases: &[Case]) -> Result<(), String> {
    let absent: Vec<&str> = cases
        .iter()
        .filter(|c| !c.file.exists())
        .map(|c| c.id.as_str())
        .collect();
    match absent.len() {
        0 => Ok(()),
        // All of them, which is what an ungenerated corpus looks like.
        n if n == cases.len() => Err(
            "no case files are there. Run `python3 generate.py` in that directory first; `cases/` is generated and is not committed."
                .to_owned(),
        ),
        n => Err(format!(
            "the manifest describes {n} case{} with no file: {}",
            s(n),
            absent.join(", ")
        )),
    }
}

/// Refuse a corpus holding containers the manifest says nothing about.
///
/// Reporting agreement on the cases that were described, while files sat beside
/// them unread, is the same false pass as reporting it on no cases at all.
fn ungoverned_files(conformance: &Path, cases: &[Case]) -> Result<(), String> {
    let described: BTreeSet<&Path> = cases.iter().map(|c| c.file.as_path()).collect();

    let mut loose = Vec::new();
    let mut dirs = vec![conformance.join("cases")];
    while let Some(d) = dirs.pop() {
        let entries =
            std::fs::read_dir(&d).map_err(|e| format!("cannot read {}: {e}", d.display()))?;
        for e in entries {
            let e = e.map_err(|e| format!("cannot read {}: {e}", d.display()))?;
            let p = e.path();
            if p.is_dir() {
                dirs.push(p);
            } else if p.extension().is_some_and(|x| x == "slpc") && !described.contains(p.as_path())
            {
                loose.push(p.display().to_string());
            }
        }
    }

    if loose.is_empty() {
        Ok(())
    } else {
        loose.sort();
        Err(format!(
            "cases/ holds {} container{} the manifest does not describe and nothing would have checked: {}",
            loose.len(),
            s(loose.len()),
            loose.join(", ")
        ))
    }
}
