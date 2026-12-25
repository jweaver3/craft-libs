//! Comments ([MS-DOC] §2.3.4): their stories lie in the comment subdocument (`PlcfandTxt`), and
//! `PlcfandRef` states where each stands in the text, its author and the tag of the comment
//! bookmark (`SttbfAtnBkmk`, `PlcfAtnBkf`, `PlcfAtnBkl`) over the text it is about.

use craft_wordmodel::{Comment, Document, PartKind};

use crate::fib::Fib;
use crate::notes::Mark;
use crate::{DocbinError, MAX_PARTS, WalkCtx, media};

/// FIB pairs of the tables read here.
pub(crate) const PLCF_AND_REF: usize = 4;
pub(crate) const PLCF_AND_TXT: usize = 5;
pub(crate) const GRP_XST_ATN_OWNERS: usize = 36;
pub(crate) const STTBF_ATN_BKMK: usize = 37;
pub(crate) const PLCF_ATN_BKF: usize = 42;
pub(crate) const PLCF_ATN_BKL: usize = 43;
/// Written since Word 2002.
const ATRD_EXTRA: usize = 112;

/// Sizes of an `ATRDPre10`, an `ATRDPost10`, and an `SttbfAtnBkmk` entry (an empty string's
/// length and an `ATNBE`).
const ATRD: usize = 30;
const ATRD_POST: usize = 18;
const ATN_BKMK: usize = 12;
/// Cap on comments per document.
const MAX: usize = 10_000;

fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    b.get(at..)?.first_chunk().map(|v| u16::from_le_bytes(*v))
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    b.get(at..)?.first_chunk().map(|v| u32::from_le_bytes(*v))
}

fn blob<'a>(table: &'a [u8], fib: &Fib, pair: usize) -> &'a [u8] {
    fib.pair(pair).and_then(|(fc, lcb)| table.get(fc as usize..)?.get(..lcb as usize)).unwrap_or_default()
}

/// A PLC's character positions, and its data elements of `size` bytes each.
fn plc(b: &[u8], size: usize) -> (Vec<u32>, &[u8]) {
    let n = b.len().saturating_sub(4) / (4 + size);
    let (cps, data) = b.split_at_checked(4 * (n + 1)).unwrap_or_default();
    (cps.as_chunks::<4>().0.iter().map(|c| u32::from_le_bytes(*c)).collect(), data)
}

/// UTF-16 text of `cch` characters at `at`.
fn utf16(b: &[u8], at: usize, cch: usize) -> Option<String> {
    let units = b.get(at..at.checked_add(cch * 2)?)?.as_chunks::<2>().0;
    Some(char::decode_utf16(units.iter().map(|u| u16::from_le_bytes(*u))).map(|c| c.unwrap_or('\u{FFFD}')).collect())
}

/// The authors: strings one after the other, each with its length before it.
fn owners(b: &[u8]) -> Vec<String> {
    let mut out = Vec::new();
    let mut at = 0;
    while out.len() < MAX
        && let Some(cch) = u16_at(b, at).map(usize::from)
        && let Some(name) = utf16(b, at + 2, cch)
    {
        out.push(name);
        at += 2 + cch * 2;
    }
    out
}

/// The text each comment bookmark covers, by its tag.
fn ranges(table: &[u8], fib: &Fib) -> std::collections::HashMap<u32, (u32, u32)> {
    let (starts, fbkf) = plc(blob(table, fib, PLCF_ATN_BKF), 4);
    let (ends, _) = plc(blob(table, fib, PLCF_ATN_BKL), 0);
    // An STTB of empty strings: 0xFFFF, the count, the size of the extra data, then the entries.
    let entries = blob(table, fib, STTBF_ATN_BKMK).get(6..).unwrap_or_default();
    let mut out = std::collections::HashMap::new();
    for ((entry, &start), fbkf) in entries.as_chunks::<ATN_BKMK>().0.iter().zip(&starts).zip(fbkf.as_chunks::<4>().0).take(MAX) {
        // The bookmark's end is the one its `ibkl` names: ends are in their own order.
        if let (Some(tag), Some(ibkl)) = (u32_at(entry, 4), u16_at(fbkf, 0))
            && let Some(&end) = ends.get(usize::from(ibkl))
            && end >= start
        {
            out.insert(tag, (start, end));
        }
    }
    out
}

/// Read the comments into `doc`; the marks that place them in the main text are returned.
/// `base` is where the comment subdocument begins.
pub(crate) fn read(
    ctx: &WalkCtx<'_>,
    table: &[u8],
    fib: &Fib,
    base: u32,
    doc: &mut Document,
    pics: &mut media::Pictures,
) -> Result<Vec<(u32, Mark)>, DocbinError> {
    let (refs, atrds) = plc(blob(table, fib, PLCF_AND_REF), ATRD);
    let (stories, _) = plc(blob(table, fib, PLCF_AND_TXT), 0);
    let owners = owners(blob(table, fib, GRP_XST_ATN_OWNERS));
    let ranges = ranges(table, fib);
    let extra = blob(table, fib, ATRD_EXTRA).as_chunks::<ATRD_POST>().0;
    let mut marks = Vec::new();
    // The last comment read at each depth: replies follow the comment they answer.
    let mut thread: Vec<u32> = Vec::new();
    // Stories ascend; one that steps back would read the same text again.
    let mut read_to = 0;
    for (i, (atrd, &at)) in atrds.as_chunks::<ATRD>().0.iter().zip(&refs).enumerate().take(MAX) {
        let (Some(&a), Some(&b)) = (stories.get(i), stories.get(i + 1)) else { break };
        if a < read_to || at >= fib.ccp.text || doc.parts.len() >= MAX_PARTS {
            continue;
        }
        let Some((a, b)) = crate::story(base, fib.ccp.atn, (a, b)) else { continue };
        read_to = b - base;
        let blocks = crate::story_blocks(ctx, a, b, pics)?;
        let post = extra.get(i).map_or(&[][..], |e| e);
        let depth = u32_at(post, 6).map_or(0, |d| d as usize).min(thread.len());
        let id = doc.comments.len() as u32;
        let part = doc.add_part(PartKind::Comment, blocks);
        doc.comments.insert(
            id,
            Comment {
                author: u16_at(atrd, 20).and_then(|ibst| owners.get(usize::from(ibst)).cloned()).unwrap_or_default(),
                initials: u16_at(atrd, 0).and_then(|cch| utf16(atrd, 2, usize::from(cch).min(9))).unwrap_or_default(),
                date: crate::rmark::dttm_iso(u32_at(post, 0).unwrap_or(0)),
                parent: depth.checked_sub(1).and_then(|d| thread.get(d).copied()),
                part,
                ..Comment::default()
            },
        );
        thread.truncate(depth);
        thread.push(id);
        // Without a bookmark the comment is about the place where it stands. An end at the end of
        // the text goes before the last paragraph mark, the last place there is.
        let (start, end) = u32_at(atrd, 26).and_then(|tag| ranges.get(&tag).copied()).unwrap_or((at, at));
        let last = fib.ccp.text.saturating_sub(1);
        marks.push((start.min(last), Mark::CommentStart(id)));
        marks.push((end.min(last), Mark::CommentEnd(id)));
    }
    Ok(marks)
}
