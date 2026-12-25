//! Automatic space before and after a paragraph (`sprmPFDyaBeforeAuto`, `sprmPFDyaAfterAuto`).

use craft_wordmodel::props::ParaProps;
use craft_wordmodel::resolve::AUTO_SPACING;
use craft_wordmodel::{Document, Paragraph, para_block};

use super::grpprl;
use crate::{fmt, read, sprm, write};

/// Word states 5 pt next to the flag; the flag wins.
#[test]
fn automatic_spacing_is_wider_than_the_space_stated_with_it() {
    let read = |on: u8| {
        let mut p = ParaProps::default();
        let prls: [(u16, &[u8]); 4] = [(0xA413, &[100, 0]), (0xA414, &[100, 0]), (0x245B, &[on]), (0x245C, &[on])];
        for prl in sprm::iter(&grpprl(&prls)) {
            fmt::apply_para(&mut p, &prl);
        }
        let look = Document::new().styles.resolve_para(&p);
        (look.space_before, look.space_after)
    };
    assert_eq!(read(1), (AUTO_SPACING, AUTO_SPACING));
    assert_eq!(read(0), (5.0, 5.0));
}

#[test]
fn a_saved_doc_file_keeps_automatic_spacing() {
    let mut p = Paragraph { text: "Automatic above".into(), ..Paragraph::new() };
    p.props.space_before = Some(5.0);
    p.props.space_before_auto = Some(true);
    p.props.space_after_auto = Some(false);
    let mut d = Document::new();
    d.body = vec![para_block(p)];
    let back = read(&write(&d).expect("saves")).expect("opens");
    let q = &back.body[0].as_para().expect("the paragraph").props;
    assert_eq!((q.space_before, q.space_before_auto, q.space_after_auto), (Some(5.0), Some(true), Some(false)));
}
