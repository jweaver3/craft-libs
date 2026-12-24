//! Placeholder items: footage that names no file.

use craft_aep::{AepFile, Chunk, Project};
use std::borrow::Cow;

/// The `opti` of a record: its tag, a version, its size and `data`, in 256 bytes and the header.
fn opti(tag: &[u8; 4], data: &[u8]) -> Vec<u8> {
    let mut b = [tag.as_slice(), &[0, 2, 0, 0, 1, 10], data].concat();
    b.resize(266, 0);
    b
}

/// The name of a footage item with this `opti`.
fn name(opti: Vec<u8>) -> Option<String> {
    let mut idta = vec![0u8; 60];
    idta[1] = 7;
    let pin = Chunk::list(*b"Pin ", vec![Chunk::data(*b"sspc", vec![0u8; 212]), Chunk::data(*b"opti", opti)]);
    let item = Chunk::list(*b"Item", vec![Chunk::data(*b"idta", idta), Chunk::data(*b"Utf8", Vec::new()), pin]);
    let file = AepFile { chunks: vec![Chunk::list(*b"Fold", vec![item])], trailer: Cow::Borrowed(&[]) };
    let project = Project::new(&file).unwrap();
    project.all_items()[0].display_name()
}

#[test]
fn a_placeholder_shows_its_name() {
    assert_eq!(name(opti(&[0; 4], b"Missing Footage")).as_deref(), Some("Missing Footage"));
    // Without one, it has none.
    assert_eq!(name(opti(&[0; 4], b"")), None);
    // A solid still has its colour first.
    assert_eq!(name(opti(b"Soli", &[&[0x3f; 16], b"Blue".as_slice()].concat())).as_deref(), Some("Blue"));
}
