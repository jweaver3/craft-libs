//! The levels of a list no item of a stretch of it is at.

use std::sync::Arc;

use craft_wordmodel::Document;
use craft_wordmodel::numbering::ListKind;
use craft_wordmodel::props::NumRef;
use craft_wordmodel::section::NumFormat;

use crate::text::tests::{content_of, export_model};

/// Text between two items ends the list written; the item after it still shows the number of the
/// level above ("A.1", not "1.1").
#[test]
fn a_list_going_on_below_its_first_level_keeps_that_levels_format() {
    let mut d = Document::from_text("Annex\nText between\nSection");
    let numbering = Arc::make_mut(&mut d.numbering);
    let num = numbering.add_list(ListKind::Numbered);
    let list = numbering.num(num).unwrap().abstract_id;
    let levels = &mut numbering.abstracts.iter_mut().find(|a| a.id == list).unwrap().levels;
    (levels[0].format, levels[0].text) = (NumFormat::UpperLetter, "%1".into());
    (levels[1].format, levels[1].text) = (NumFormat::Decimal, "%1.%2".into());
    for (i, level) in [(0, 0), (2, 1)] {
        let craft_wordmodel::Block::Para(p) = Arc::make_mut(&mut d.body[i]) else { panic!("a paragraph") };
        p.props.numbering = Some(NumRef { num, level });
    }
    let content = content_of(&export_model(&d).unwrap());
    let stretches: Vec<&str> = content.split("<text:list-style ").skip(1).collect();
    assert_eq!(stretches.len(), 2, "{content}");
    // Both write the first level as the document has it.
    assert!(stretches.iter().all(|s| s.contains("text:level=\"1\" style:num-format=\"A\"")), "{content}");
}
