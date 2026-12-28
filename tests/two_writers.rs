//! The window saves a flyleaf while an open session writes its content back.
//
// Author: David M. Anderson
// Built with AI assistance (Claude, Anthropic)

use std::path::{Path, PathBuf};
use std::sync::Barrier;
use std::thread;
use std::time::Duration;

use slipcase_desktop::{Opened, Saved};
use slipcase_open::session::Session;
use slipcase_open::{extract, lock, session, writeback};
use slpc::toml_edit::{value, DocumentMut};

struct Shelf {
    dir: tempfile::TempDir,
    container: PathBuf,
}

impl Shelf {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let container = dir.path().join("report.txt.slpc");
        let flyleaf: DocumentMut = "title = \"first\"\n".parse().unwrap();
        slpc::pack_reader(
            "report.txt",
            &b"first"[..],
            flyleaf,
            std::fs::File::create(&container).unwrap(),
        )
        .unwrap();
        Self { dir, container }
    }

    fn sessions(&self) -> PathBuf {
        self.dir.path().join("state").join("sessions")
    }

    fn locks(&self) -> PathBuf {
        lock::dir(&self.sessions())
    }

    fn session(&self) -> Session {
        let mut container = slpc::Container::open(&self.container).unwrap();
        let mut session = session::create(&self.sessions(), &self.container, "report.txt").unwrap();
        extract::extract(&mut container, &mut session).unwrap();
        session
    }
}

fn retitle(opened: &mut Opened, title: &str) {
    let tree = opened.flyleaf.as_mut().unwrap().tree_mut();
    tree.insert("title", value(title));
}

fn held_in(container: &Path) -> (String, String) {
    let mut held = slpc::Container::open(container).unwrap();
    let mut content = String::new();
    std::io::Read::read_to_string(&mut held.content().unwrap(), &mut content).unwrap();
    let opened = Opened::open(container);
    let tree = opened.flyleaf.as_ref().unwrap().tree();
    (tree["title"].as_str().unwrap().to_owned(), content)
}

#[test]
fn a_flyleaf_save_and_a_write_back_at_once_both_survive() {
    let shelf = Shelf::new();
    let mut session = shelf.session();
    let start = Barrier::new(2);

    for round in 0..15 {
        let said = format!("round {round}");
        let mut opened = Opened::open(&shelf.container);
        retitle(&mut opened, &said);
        std::fs::write(session.content_path(), &said).unwrap();

        thread::scope(|s| {
            s.spawn(|| {
                start.wait();
                let saved = opened.save(None, &shelf.locks()).unwrap();
                assert!(matches!(saved, Saved::Written));
            });
            start.wait();
            writeback::write_back(&mut session).unwrap();
        });

        assert_eq!(held_in(&shelf.container), (said.clone(), said));
    }
}

#[test]
fn a_flyleaf_edited_before_a_write_back_saves_beside_it() {
    let shelf = Shelf::new();
    let mut session = shelf.session();

    let mut opened = Opened::open(&shelf.container);
    retitle(&mut opened, "typed first");
    std::fs::write(session.content_path(), "written second").unwrap();
    writeback::write_back(&mut session).unwrap();

    let saved = opened.save(None, &shelf.locks()).unwrap();
    assert!(matches!(saved, Saved::Written));
    assert_eq!(
        held_in(&shelf.container),
        ("typed first".to_owned(), "written second".to_owned())
    );
}

#[test]
fn a_container_another_program_is_writing_is_left_alone() {
    let shelf = Shelf::new();
    let mut opened = Opened::open(&shelf.container);
    retitle(&mut opened, "too soon");

    let _held = lock::acquire(&shelf.locks(), &shelf.container, Duration::ZERO)
        .unwrap()
        .unwrap();
    let saved = opened.save(None, &shelf.locks()).unwrap();
    assert!(matches!(saved, Saved::Busy));
    assert_eq!(held_in(&shelf.container).0, "first");
}
