//! Comments ([MS-DOC] §2.3.4), from original synthetic tables: who wrote them and when, their
//! text, what they are about, and which one they answer.

use std::io::Read;

use craft_wordmodel::CharProps;
use craft_wordmodel::Document;
use craft_wordmodel::para::InlineObject;

use super::drawing::patch_word;
use super::{FibSpec, Piece, plc, text_doc_with};
use crate::read;

/// A comment: its place, the author's index, the tag of its bookmark.
type Entry = (u32, u16, i32);

fn atrd((_, author, tag): Entry) -> Vec<u8> {
    let mut v = vec![0u8; 30];
    v[..6].copy_from_slice(&[2, 0, b'A', 0, b'B', 0]);
    v[20..22].copy_from_slice(&author.to_le_bytes());
    v[26..30].copy_from_slice(&tag.to_le_bytes());
    v
}

/// "One two three" with comments reading c0, c1, … at `entries`; `bookmarks` are the tag, first and
/// end position and the end's index of each comment bookmark; `depths` place replies.
fn commented(entries: &[Entry], bookmarks: &[(i32, u32, u32, u16)], depths: &[u32]) -> Document {
    let stories: String = (0..entries.len()).map(|i| format!("\u{5}c{i}\r")).collect();
    let len = stories.chars().count() as u32;
    let ends: Vec<u32> = (0..=entries.len() as u32).map(|i| i * 4).chain([len + 1]).collect();
    let mut at: Vec<u32> = entries.iter().map(|e| e.0).collect();
    at.push(14);
    let mut owners = Vec::new();
    for name in ["Ann", "Zoë"] {
        owners.extend((name.chars().count() as u16).to_le_bytes());
        owners.extend(name.encode_utf16().flat_map(u16::to_le_bytes));
    }
    let mut tags = vec![0xFF, 0xFF, bookmarks.len() as u8, 0, 10, 0];
    let (mut starts, mut fbkf, mut closes) = (Vec::new(), Vec::new(), vec![0u32; bookmarks.len()]);
    for &(tag, start, end, ibkl) in bookmarks {
        tags.extend([0, 0, 0, 1]);
        tags.extend(tag.to_le_bytes());
        tags.extend([0xFF; 4]);
        starts.push(start);
        fbkf.extend([ibkl.to_le_bytes(), [0, 0]].concat());
        if let Some(slot) = closes.get_mut(usize::from(ibkl)) {
            *slot = end;
        }
    }
    starts.push(14);
    closes.push(14);
    // 09:30 on 5 March 2024.
    let dttm: u32 = 30 | 9 << 6 | 5 << 11 | 3 << 16 | 124 << 20;
    let post: Vec<u8> = depths.iter().flat_map(|d| [&dttm.to_le_bytes()[..], &[0, 0], &d.to_le_bytes(), &[0; 8]].concat()).collect();
    let tables = [
        (4, plc(&at, &entries.iter().flat_map(|e| atrd(*e)).collect::<Vec<_>>())),
        (5, plc(&ends, &[])),
        (36, owners),
        (37, tags),
        // Moved to pair 112, which a Word 97 FIB doesn't have.
        (38, post),
        (42, plc(&starts, &fbkf)),
        (43, plc(&closes, &[])),
    ];
    let tables: Vec<(usize, &[u8])> = tables.iter().map(|(pair, b)| (*pair, &b[..])).collect();
    let main = Piece { compressed: false, text: "One two three\r".into() };
    let file = text_doc_with(&[main], &[Piece { compressed: false, text: stories }], FibSpec::default(), &tables);
    let mut word = Vec::new();
    let mut comp = cfb::CompoundFile::open(std::io::Cursor::new(file.clone())).unwrap();
    comp.open_stream("/WordDocument").unwrap().read_to_end(&mut word).unwrap();
    let field = |at: usize| u32::from_le_bytes(word[at..at + 4].try_into().unwrap());
    let pair = |i: usize| 0x9A + i * 8;
    let extra = [(pair(112), field(pair(38))), (pair(112) + 4, field(pair(38) + 4))];
    // rglw[7] = ccpAtn, then the number of pairs (and the start of pair 0, which is unused).
    read(&patch_word(&file, &[(0x5C, len), (0x98, 113), extra[0], extra[1]])).expect("opens")
}

/// Each comment's text, author and the text it is about, in the order of their starts.
fn told(d: &Document) -> Vec<(String, String, String)> {
    let p = d.body[0].as_para().expect("a paragraph");
    let objects: Vec<(usize, &InlineObject)> = p.objects_with_offsets().collect();
    let about = |id: u32| {
        let from = objects.iter().find(|(_, o)| matches!(o, InlineObject::CommentStart { id: i } if *i == id)).expect("starts").0;
        let to = objects.iter().find(|(_, o)| matches!(o, InlineObject::CommentEnd { id: i } if *i == id)).expect("ends").0;
        p.text[from..to].replace('\u{FFFC}', "")
    };
    let story = |part: u32| d.parts[&part].blocks.iter().filter_map(|b| b.as_para()).map(|p| p.text.clone()).collect::<String>();
    d.comments.iter().map(|(id, c)| (story(c.part), c.author.clone(), about(*id))).collect()
}

fn row(text: &str, author: &str, about: &str) -> (String, String, String) {
    (text.into(), author.into(), about.into())
}

#[test]
fn comments_keep_their_text_author_and_place() {
    // About "two", without a bookmark, and about all the text: the last one's end comes second.
    let d = commented(&[(7, 1, 72), (8, 0, -1), (13, 0, 71)], &[(71, 0, 13, 1), (72, 4, 7, 0)], &[0, 0, 0]);
    assert_eq!(told(&d), [row("c0", "Zoë", "two"), row("c1", "Ann", ""), row("c2", "Ann", "One two three")]);
    assert_eq!(super::body_texts(&d)[0].replace('\u{FFFC}', ""), "One two three");
    let c = &d.comments[&0];
    assert_eq!((c.initials.as_str(), c.date.as_str(), c.parent), ("AB", "2024-03-05T09:30:00Z", None));
}

#[test]
fn a_comments_reply_names_the_comment_it_answers() {
    let d = commented(&[(3, 0, -1), (3, 1, -1), (3, 0, -1), (3, 1, -1), (7, 0, -1)], &[], &[0, 1, 2, 1, 0]);
    assert_eq!(d.comments.values().map(|c| c.parent).collect::<Vec<_>>(), [None, Some(0), Some(1), Some(0), None]);
}

#[test]
fn hostile_comment_tables_open() {
    // A place and a bookmark past the text, an unknown author, an end that isn't there, and depths
    // no comment above has.
    let d = commented(&[(3, 9, 71), (4000, 0, -1), (13, 0, 72)], &[(71, 2, 9000, 0), (72, 5, 6, 40)], &[7, u32::MAX, 3]);
    assert_eq!(told(&d), [row("c0", "", "e two three"), row("c2", "Ann", "")]);
    assert_eq!(d.comments.values().map(|c| c.parent).collect::<Vec<_>>(), [None, Some(0)]);
}

/// A document of `text`, with comments on the byte ranges `at`, by `author` and reading `story`.
fn with_comments(text: &str, at: &[(usize, usize, &str, &str)]) -> Document {
    let mut d = Document::from_text(text);
    for (i, &(start, end, author, story)) in at.iter().enumerate() {
        let id = 10 + i as u32;
        let blocks = Document::from_text(story).body;
        let part = d.add_part(craft_wordmodel::PartKind::Comment, blocks);
        let comment = craft_wordmodel::Comment { author: author.into(), initials: "XY".into(), part, ..Default::default() };
        d.comments.insert(id, comment);
        let craft_wordmodel::Block::Para(p) = std::sync::Arc::make_mut(&mut d.body[0]) else { panic!("a paragraph") };
        // Objects put in before have moved the text on.
        let place = |p: &craft_wordmodel::Paragraph, n: usize| {
            p.text.char_indices().filter(|(_, c)| *c != '\u{FFFC}').nth(n).map_or(p.text.len(), |(i, _)| i)
        };
        let to = place(p, end);
        p.insert_object(to, InlineObject::CommentEnd { id }, &CharProps::default()).unwrap();
        let from = place(p, start);
        p.insert_object(from, InlineObject::CommentStart { id }, &CharProps::default()).unwrap();
    }
    d
}

#[test]
fn comments_survive_saving() {
    let d = with_comments("One two three", &[(0, 13, "Zoë", "All of it"), (4, 7, "Ann", "A word\nAnd more"), (8, 13, "Zoë", "The end")]);
    let saved = read(&crate::write(&d).expect("writes")).expect("opens");
    assert_eq!(super::body_texts(&saved)[0].replace('\u{FFFC}', ""), "One two three");
    let mut told = told(&saved);
    told.sort();
    assert_eq!(told, [row("A wordAnd more", "Ann", "two"), row("All of it", "Zoë", "One two three"), row("The end", "Zoë", "three")]);
    assert!(saved.comments.values().all(|c| c.initials == "XY"));
}

#[test]
fn a_comment_whose_marks_are_damaged_saves() {
    // No comment has the first id, the second has no end, the third ends twice.
    let mut d = with_comments("One two three", &[(0, 3, "Ann", "gone"), (4, 7, "Ann", "open"), (8, 13, "Ann", "kept")]);
    d.comments.remove(&10);
    let craft_wordmodel::Block::Para(p) = std::sync::Arc::make_mut(&mut d.body[0]) else { panic!("a paragraph") };
    for o in &mut p.objects {
        if matches!(o, InlineObject::CommentEnd { id: 11 }) {
            *o = InlineObject::CommentEnd { id: 12 };
        }
    }
    let saved = read(&crate::write(&d).expect("writes")).expect("opens");
    assert_eq!(super::body_texts(&saved)[0].replace('\u{FFFC}', ""), "One two three");
    assert_eq!(saved.comments.len(), 1);
}
