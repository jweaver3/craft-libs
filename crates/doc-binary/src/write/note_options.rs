//! Where footnotes and endnotes stand and how they are numbered, as [`crate::note_options`] reads
//! it: the first section's options in the `Dop`, and in a section what differs from them.

use craft_wordmodel::Document;
use craft_wordmodel::section::{NoteOptions, NotePos, NoteRestart, SectionProps};

use super::grpprl::{Grpprl, nfc};
use crate::note_options as read;

/// The first section's footnote and endnote options.
fn of_document(doc: &Document) -> [NoteOptions; 2] {
    let sections = doc.sections();
    let first = sections.first().map_or(&doc.last_section, |(_, s)| *s);
    [doc.note_options(first, false), doc.note_options(first, true)]
}

fn rnc(r: NoteRestart) -> u8 {
    match r {
        NoteRestart::Continuous => 0,
        NoteRestart::EachSect => 1,
        NoteRestart::EachPage => 2,
    }
}

fn start(o: &NoteOptions) -> u16 {
    o.num_start.min(read::MAX_START) as u16
}

fn fpc(o: &NoteOptions) -> u8 {
    if o.pos == NotePos::BeneathText { 2 } else { 1 }
}

/// Fill the note fields of a `Dop`.
pub(crate) fn dop(dop: &mut [u8], doc: &Document) {
    let [footnotes, endnotes] = of_document(doc);
    if let Some(first) = dop.first_mut() {
        *first = *first & !(3 << 5) | fpc(&footnotes) << 5;
    }
    let numbering = |o: &NoteOptions| u16::from(rnc(o.num_restart)) | (start(o) << 2);
    let epc = if endnotes.pos == NotePos::SectEnd { 0 } else { 3 };
    for (at, value) in [
        (read::DOP_FTN, numbering(&footnotes)),
        (read::DOP_EDN, numbering(&endnotes)),
        (read::DOP_EPC, epc),
        (read::DOP_NFC_FTN, nfc(footnotes.num_fmt).into()),
        (read::DOP_NFC_EDN, nfc(endnotes.num_fmt).into()),
    ] {
        if let Some(field) = dop.get_mut(at..at + 2) {
            field.copy_from_slice(&value.to_le_bytes());
        }
    }
}

/// Add what section `s` states differently from the document.
pub(crate) fn sprms(g: &mut Grpprl, doc: &Document, s: &SectionProps) {
    let [footnotes, endnotes] = of_document(doc);
    let own = doc.note_options(s, false);
    if own.pos != footnotes.pos {
        g.u8(read::S_FPC, fpc(&own));
    }
    for (own, doc, op_rnc, op_start, op_nfc) in [
        (own, footnotes, read::S_RNC_FTN, read::S_N_FTN, read::S_NFC_FTN),
        (doc.note_options(s, true), endnotes, read::S_RNC_EDN, read::S_N_EDN, read::S_NFC_EDN),
    ] {
        if own.num_restart != doc.num_restart {
            g.u8(op_rnc, rnc(own.num_restart));
        }
        if own.num_start != doc.num_start {
            g.u16(op_start, start(&own));
        }
        if own.num_fmt != doc.num_fmt {
            g.u16(op_nfc, nfc(own.num_fmt).into());
        }
    }
}
