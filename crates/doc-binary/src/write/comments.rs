//! Comments, as [`crate::comments`] reads them. The file is written in Word 97's layout, which has
//! no place for a comment's date or for which comment a reply answers.

use craft_wordmodel::para::Paragraph;
use craft_wordmodel::{Comment, Document};

use super::grpprl::Grpprl;
use super::story::{CommentAt, MainComments, PARA, Text};
use super::{TableStream, fkp};
use crate::comments as pairs;

/// The comments of the main text, and their subdocument.
#[derive(Default)]
pub(super) struct Comments<'d> {
    /// Each comment, with its place in the main text.
    list: Vec<(CommentAt, &'d Comment)>,
    /// Where each story starts in the subdocument.
    starts: Vec<u32>,
    /// The subdocument's length.
    pub(super) ccp: u32,
}

/// Write the stories of the comments the main text has, in the order of their marks.
pub(super) fn stories<'d>(t: &mut Text<'_>, doc: &'d Document, comments: MainComments) -> Comments<'d> {
    let start = t.cp();
    let mut out = Comments::default();
    // A comment without an end has no mark to stand at.
    t.dropped.comments += comments.open.values().flatten().count();
    for at in comments.marked {
        let Some((comment, part)) = doc.comments.get(&at.id).and_then(|c| Some((c, doc.parts.get(&c.part)?))) else { continue };
        t.dropped.comment_details += usize::from(!comment.date.is_empty() || comment.parent.is_some());
        out.starts.push(t.cp() - start);
        t.comment_mark();
        if part.blocks.is_empty() {
            t.mark(&Paragraph::new(), PARA, &Grpprl::default());
        }
        t.blocks(&part.blocks, false);
        t.close_fields();
        out.list.push((at, comment));
    }
    if !out.list.is_empty() {
        // The guard paragraph mark after the last story.
        t.mark(&Paragraph::new(), PARA, &Grpprl::default());
        out.ccp = t.cp() - start;
    }
    out
}

/// A string as an `Xst`: its length in 16-bit units, at most `max`, and the units.
fn xst(s: &str, max: usize) -> Vec<u8> {
    let mut units: Vec<u16> = Vec::new();
    for c in s.chars().filter(|c| !c.is_control()) {
        if units.len() + c.len_utf16() > max {
            break;
        }
        units.extend(c.encode_utf16(&mut [0; 2]).iter());
    }
    [units.len() as u16].iter().chain(&units).flat_map(|u| u.to_le_bytes()).collect()
}

impl Comments<'_> {
    /// Put the comments' tables in the Table stream.
    pub(super) fn tables(&self, tbl: &mut TableStream, ccp_text: u32) {
        if self.list.is_empty() {
            return;
        }
        let mut authors: Vec<&str> = Vec::new();
        let mut refs = Vec::with_capacity(self.list.len() + 1);
        let mut atrds: Vec<Vec<u8>> = Vec::with_capacity(self.list.len());
        // The text each comment is about: start, end and the comment's tag.
        let mut ranges: Vec<(u32, u32, u32)> = Vec::new();
        for (tag, (at, comment)) in (0u32..).zip(&self.list) {
            refs.push(at.mark);
            let author = authors.iter().position(|a| *a == comment.author).unwrap_or_else(|| {
                authors.push(&comment.author);
                authors.len() - 1
            });
            let mut atrd = xst(&comment.initials, 9);
            atrd.resize(20, 0);
            atrd.extend((author.min(usize::from(u16::MAX)) as u16).to_le_bytes());
            atrd.extend([0; 4]);
            // A comment on a place has no bookmark: its mark is its place.
            let bookmark = at.start < at.mark && ranges.len() < 0x3FFF;
            atrd.extend(if bookmark { tag } else { u32::MAX }.to_le_bytes());
            atrds.push(atrd);
            if bookmark {
                ranges.push((at.start, at.mark, tag));
            }
        }
        refs.push(ccp_text);
        tbl.put(pairs::PLCF_AND_REF, &fkp::plc(&refs, &atrds.iter().map(|a| &a[..]).collect::<Vec<_>>()));
        let mut texts = self.starts.clone();
        texts.extend([self.ccp - 1, self.ccp]);
        tbl.put(pairs::PLCF_AND_TXT, &fkp::plc(&texts, &[]));
        tbl.put(pairs::GRP_XST_ATN_OWNERS, &authors.iter().flat_map(|a| xst(a, 255)).collect::<Vec<_>>());
        ranges.sort();
        bookmarks(tbl, &ranges, ccp_text);
    }
}

/// The comment bookmarks: tags, starts with the index of their end, ends.
fn bookmarks(tbl: &mut TableStream, ranges: &[(u32, u32, u32)], ccp_text: u32) {
    if ranges.is_empty() {
        return;
    }
    let mut ends: Vec<(u32, usize)> = ranges.iter().enumerate().map(|(i, r)| (r.1, i)).collect();
    ends.sort();
    let mut fbkf = vec![[0u8; 4]; ranges.len()];
    for (ibkl, (_, i)) in (0u16..).zip(&ends) {
        if let Some(f) = fbkf.get_mut(*i) {
            f[..2].copy_from_slice(&ibkl.to_le_bytes());
        }
    }
    // An ATNBE: bmc (0x0100), the tag, and no older tag.
    let tags: Vec<(String, Vec<u8>)> = ranges.iter().map(|r| (String::new(), [&[0, 1], &r.2.to_le_bytes()[..], &[0xFF; 4]].concat())).collect();
    tbl.put(pairs::STTBF_ATN_BKMK, &fkp::sttb_ext(&tags, 10));
    let limit = ccp_text + 1;
    let starts: Vec<u32> = ranges.iter().map(|r| r.0).chain([limit]).collect();
    tbl.put(pairs::PLCF_ATN_BKF, &fkp::plc(&starts, &fbkf.iter().map(|f| &f[..]).collect::<Vec<_>>()));
    let ends: Vec<u32> = ends.iter().map(|e| e.0).chain([limit]).collect();
    tbl.put(pairs::PLCF_ATN_BKL, &fkp::plc(&ends, &[]));
}
