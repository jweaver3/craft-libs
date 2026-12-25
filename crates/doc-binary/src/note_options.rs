//! Where footnotes and endnotes stand and how they are numbered. A file up to `nFib` 0x00D9
//! states it once, in its document properties ([MS-DOC] §2.7.2 `DopBase`, §2.7.4 `Dop97`); a later
//! one states it for each section (§2.6.4). Only the place of the endnotes is always the document's.

use craft_wordmodel::Document;
use craft_wordmodel::section::{NotePos, NoteProps, NoteRestart, NumFormat, SectionProps};

use crate::fib::Fib;
use crate::sections::Section;
use crate::sprm::Prl;

pub(crate) const S_FPC: u16 = 0x303B;
pub(crate) const S_RNC_FTN: u16 = 0x303C;
pub(crate) const S_RNC_EDN: u16 = 0x303E;
pub(crate) const S_N_FTN: u16 = 0x503F;
pub(crate) const S_NFC_FTN: u16 = 0x5040;
pub(crate) const S_N_EDN: u16 = 0x5041;
pub(crate) const S_NFC_EDN: u16 = 0x5042;

/// The pair of the `Dop` in the FIB.
const DOP: usize = 31;
/// Offsets in the `Dop`: `rncFtn` and `nFtn`, `rncEdn` and `nEdn`, `epc`, `nfcFtnRef`, `nfcEdnRef`.
pub(crate) const DOP_FTN: usize = 2;
pub(crate) const DOP_EDN: usize = 52;
pub(crate) const DOP_EPC: usize = 54;
pub(crate) const DOP_NFC_FTN: usize = 492;
pub(crate) const DOP_NFC_EDN: usize = 494;
/// The last `nFib` whose note options are the document's.
const LAST_DOCUMENT_WIDE: u16 = 0x00D9;
/// The highest first number of either kind.
pub(crate) const MAX_START: u32 = 16_383;

fn u16_at(bytes: &[u8], at: usize) -> Option<u16> {
    let rest = bytes.get(at..)?;
    rest.first_chunk().map(|b| u16::from_le_bytes(*b))
}

/// The file's version: `nFibNew` where the FIB has one, else `nFib`.
fn version(word: &[u8]) -> u16 {
    let new = u16_at(word, 0x98).and_then(|pairs| {
        let csw_new = 0x9A + usize::from(pairs) * 8;
        u16_at(word, csw_new).filter(|&n| n > 0).and_then(|_| u16_at(word, csw_new + 2))
    });
    new.or_else(|| u16_at(word, 2)).unwrap_or(0)
}

fn format(nfc: u16) -> NumFormat {
    u8::try_from(nfc).map_or(NumFormat::Decimal, crate::list::num_format)
}

/// An `Rnc` ([MS-DOC]); endnotes can't start again on each page.
fn restart(rnc: u16, endnotes: bool) -> NoteRestart {
    match rnc {
        1 => NoteRestart::EachSect,
        2 if !endnotes => NoteRestart::EachPage,
        _ => NoteRestart::Continuous,
    }
}

fn start(n: u16) -> Option<u32> {
    Some(u32::from(n)).filter(|n| (1..=MAX_START).contains(n))
}

/// Apply one of the sprms above to its section.
pub(crate) fn apply(s: &mut SectionProps, prl: &Prl) {
    let Some(&low) = prl.operand.first() else { return };
    let value = u16_at(prl.operand, 0).unwrap_or_else(|| u16::from(low));
    match prl.op {
        S_FPC => s.footnote_pr.pos = Some(if low == 2 { NotePos::BeneathText } else { NotePos::PageBottom }),
        S_RNC_FTN => s.footnote_pr.num_restart = Some(restart(low.into(), false)),
        S_RNC_EDN => s.endnote_pr.num_restart = Some(restart(low.into(), true)),
        S_N_FTN => s.footnote_pr.num_start = start(value),
        S_N_EDN => s.endnote_pr.num_start = start(value),
        S_NFC_FTN => s.footnote_pr.num_fmt = Some(format(value)),
        S_NFC_EDN => s.endnote_pr.num_fmt = Some(format(value)),
        _ => {}
    }
}

/// The options that differ from Word's defaults, which are the model's too.
fn without_defaults(p: NoteProps, default_format: NumFormat) -> NoteProps {
    NoteProps {
        pos: p.pos.filter(|p| !matches!(p, NotePos::PageBottom | NotePos::DocEnd)),
        num_fmt: p.num_fmt.filter(|f| *f != default_format),
        num_start: p.num_start.filter(|n| *n != 1),
        num_restart: p.num_restart.filter(|r| *r != NoteRestart::Continuous),
    }
}

/// Read the document's own options into `doc`, and move there what every section states alike.
pub(crate) fn settle(sects: &mut [Section], word: &[u8], table: &[u8], fib: &Fib, doc: &mut Document) {
    let settings = &mut doc.settings;
    let dop = fib.pair(DOP).and_then(|(fc, lcb)| table.get(fc as usize..)?.get(..lcb as usize)).unwrap_or_default();
    if u16_at(dop, DOP_EPC).is_some_and(|v| v & 3 == 0) {
        settings.endnote_pr.pos = Some(NotePos::SectEnd);
    }
    if version(word) <= LAST_DOCUMENT_WIDE {
        // `fpc` is bits 5 and 6; an `rnc` is the low 2 bits of its word and the first number the rest.
        let numbering = |at: usize, endnotes: bool| {
            let v = u16_at(dop, at).unwrap_or(1 << 2);
            NoteProps { num_restart: Some(restart(v & 3, endnotes)), num_start: start(v >> 2), ..NoteProps::default() }
        };
        let pos = dop.first().filter(|b| *b >> 5 & 3 == 2).map(|_| NotePos::BeneathText);
        settings.footnote_pr = without_defaults(NoteProps { pos, ..numbering(DOP_FTN, false) }, NumFormat::Decimal);
        settings.endnote_pr = NoteProps { pos: settings.endnote_pr.pos, ..without_defaults(numbering(DOP_EDN, true), NumFormat::LowerRoman) };
        settings.footnote_format = u16_at(dop, DOP_NFC_FTN).map_or(settings.footnote_format, format);
        settings.endnote_format = u16_at(dop, DOP_NFC_EDN).map_or(settings.endnote_format, format);
    } else {
        for s in sects.iter_mut() {
            s.props.footnote_pr = without_defaults(s.props.footnote_pr, NumFormat::Decimal);
            s.props.endnote_pr = without_defaults(s.props.endnote_pr, NumFormat::LowerRoman);
        }
    }
    let Some(first) = sects.first().map(|s| (s.props.footnote_pr, s.props.endnote_pr)) else { return };
    if sects.iter().all(|s| s.props.footnote_pr == first.0) {
        lift(first.0, &mut settings.footnote_pr, &mut settings.footnote_format);
        sects.iter_mut().for_each(|s| s.props.footnote_pr = NoteProps::default());
    }
    if sects.iter().all(|s| s.props.endnote_pr == first.1) {
        lift(first.1, &mut settings.endnote_pr, &mut settings.endnote_format);
        sects.iter_mut().for_each(|s| s.props.endnote_pr = NoteProps::default());
    }
}

/// State a section's options as the document's.
fn lift(own: NoteProps, doc: &mut NoteProps, doc_format: &mut NumFormat) {
    *doc_format = own.num_fmt.unwrap_or(*doc_format);
    *doc = NoteProps {
        pos: own.pos.or(doc.pos),
        num_fmt: None,
        num_start: own.num_start.or(doc.num_start),
        num_restart: own.num_restart.or(doc.num_restart),
    };
}
