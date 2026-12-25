//! Where footnotes and endnotes stand and how they are numbered: `DopBase` and `Dop97`
//! ([MS-DOC] §2.7.2, §2.7.4) in a file up to `nFib` 0x00D9, section sprms (§2.6.4) in a later one.

use craft_wordmodel::Document;
use craft_wordmodel::section::{NoteOptions, NotePos, NoteProps, NoteRestart, NumFormat, SectionProps};

use super::{grpprl, one_section, struct_doc};
use crate::{read, write};

const FOOTNOTES: NoteOptions =
    NoteOptions { pos: NotePos::PageBottom, num_fmt: NumFormat::Decimal, num_start: 1, num_restart: NoteRestart::Continuous };
const ENDNOTES: NoteOptions = NoteOptions { pos: NotePos::DocEnd, num_fmt: NumFormat::LowerRoman, ..FOOTNOTES };

/// The footnote and endnote options of each section.
fn options(d: &Document) -> Vec<[NoteOptions; 2]> {
    d.sections().iter().map(|(_, s)| [d.note_options(s, false), d.note_options(s, true)]).collect()
}

/// A document whose `Dop` puts footnotes beneath the text as A, B, C from 5, anew in each section,
/// and endnotes at the end of the section as 1, 2, 3 from 7; its two sections have the sprms given.
fn two_sections(version: u16, first: &[(u16, &[u8])], last: &[(u16, &[u8])]) -> Document {
    let mut dop = vec![0u8; 500];
    dop[0] = 2 << 5;
    dop[2..4].copy_from_slice(&(5u16 << 2 | 1).to_le_bytes());
    dop[52..54].copy_from_slice(&(7u16 << 2).to_le_bytes());
    dop[492..494].copy_from_slice(&3u16.to_le_bytes());
    let mut spec = one_section("Lead\u{C}Body\r", grpprl(last), vec![(0, 0, Vec::new()), (5, 0, Vec::new())]);
    spec.sections.insert(0, (5, grpprl(first)));
    spec.extra_pairs.push((31, dop));
    // cswNew and nFibNew, right after the FIB's 0x5D pairs.
    let at = 0x9A + 0x5D * 8;
    let file = super::drawing::patch_word(&struct_doc(&spec), &[(at, 2 | u32::from(version) << 16)]);
    read(&file).expect("opens")
}

#[test]
fn a_file_up_to_word_2002_states_its_note_options_once() {
    let d = two_sections(0x00D9, &[], &[]);
    let footnotes = NoteOptions { pos: NotePos::BeneathText, num_fmt: NumFormat::UpperLetter, num_start: 5, num_restart: NoteRestart::EachSect };
    let endnotes = NoteOptions { pos: NotePos::SectEnd, num_fmt: NumFormat::Decimal, num_start: 7, num_restart: NoteRestart::Continuous };
    assert_eq!(options(&d), [[footnotes, endnotes]; 2]);
}

#[test]
fn a_later_file_states_them_for_each_section() {
    // Without the sprms, Word's defaults count, but the endnotes' place is always the document's.
    let endnotes = NoteOptions { pos: NotePos::SectEnd, ..ENDNOTES };
    assert_eq!(options(&two_sections(0x0112, &[], &[])), [[FOOTNOTES, endnotes]; 2]);
    let own: [(u16, &[u8]); 7] =
        [(0x303B, &[2]), (0x303C, &[2]), (0x503F, &[5, 0]), (0x5040, &[3, 0]), (0x303E, &[1]), (0x5041, &[7, 0]), (0x5042, &[0, 0])];
    let footnotes = NoteOptions { pos: NotePos::BeneathText, num_fmt: NumFormat::UpperLetter, num_start: 5, num_restart: NoteRestart::EachPage };
    let changed = NoteOptions { num_fmt: NumFormat::Decimal, num_start: 7, num_restart: NoteRestart::EachSect, ..endnotes };
    let one = two_sections(0x0112, &[], &own);
    assert_eq!(options(&one), [[FOOTNOTES, endnotes], [footnotes, changed]]);
    // What all sections share is the document's.
    let both = two_sections(0x0112, &own, &own);
    assert_eq!(options(&both), [[footnotes, changed]; 2]);
    assert!(both.sections().iter().all(|(_, s)| s.footnote_pr.is_empty() && s.endnote_pr.is_empty()));
}

#[test]
fn a_saved_doc_file_keeps_its_note_options() {
    let mut d = two_sections(0x0112, &[], &[]);
    let own = NoteProps { pos: None, num_fmt: Some(NumFormat::LowerLetter), num_start: Some(9), num_restart: Some(NoteRestart::EachSect) };
    let last = SectionProps { footnote_pr: NoteProps { pos: Some(NotePos::PageBottom), ..own }, endnote_pr: own, ..d.last_section.clone() };
    for change in [
        // Word's defaults, among them endnotes numbered i, ii, iii.
        |_: &mut Document, _: &SectionProps| {},
        |d: &mut Document, _: &SectionProps| {
            d.settings.footnote_format = NumFormat::UpperRoman;
            d.settings.footnote_pr = NoteProps { num_restart: Some(NoteRestart::EachPage), pos: Some(NotePos::BeneathText), ..NoteProps::default() };
            d.settings.endnote_pr = NoteProps { num_start: Some(4), ..NoteProps::default() };
        },
        // The last section has its own.
        |d: &mut Document, last: &SectionProps| d.last_section = last.clone(),
    ] {
        change(&mut d, &last);
        let back = read(&write(&d).expect("saves")).expect("opens");
        assert_eq!(options(&back), options(&d));
    }
}
