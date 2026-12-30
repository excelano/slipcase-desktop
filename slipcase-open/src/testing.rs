//! The containers and sessions the tests work on.
//
// Author: David M. Anderson
// Built with AI assistance (Claude, Anthropic)

use std::fs::File;
use std::path::{Path, PathBuf};

use crate::{extract, session};

/// A container in `at` holding one content file.
pub fn container(at: &Path, name: &str, content_bytes: &[u8]) -> PathBuf {
    container_with(at, name, content_bytes, "")
}

/// The same, with `extra` in its flyleaf ahead of the content table.
pub fn container_with(at: &Path, name: &str, content_bytes: &[u8], extra: &str) -> PathBuf {
    let doc: slpc::toml_edit::DocumentMut =
        format!("slipcase_version = \"1.1\"\n{extra}\n[content]\nfile = \"{name}\"\n")
            .parse()
            .unwrap();
    let path = at.join(format!("{name}.slpc"));
    slpc::pack_reader(name, content_bytes, doc, File::create(&path).unwrap()).unwrap();
    path
}

/// A session on `container` with the content file already extracted into it.
pub fn opened(root: &Path, container: &Path, name: &str) -> session::Session {
    let mut s = session::create(root, container, name).unwrap();
    extract::extract(&mut slpc::Container::open(container).unwrap(), &mut s).unwrap();
    s
}
