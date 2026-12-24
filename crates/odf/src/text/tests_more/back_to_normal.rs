//! Text that sets back to normal what its paragraph's style gives it.

use std::sync::Arc;

use craft_wordmodel::Document;
use craft_wordmodel::props::CharProps;
use craft_wordmodel::styles::{Style, StyleKind};

use crate::text::import;
use crate::text::tests::export_model;

/// A paragraph whose style has every effect, its first character without one of them.
fn styled(style: CharProps, own: CharProps) -> Document {
    let mut d = Document::from_text("ab");
    let st = Style {
        id: "Loud".into(),
        name: "Loud".into(),
        kind: StyleKind::Paragraph,
        based_on: Some("Normal".into()),
        chr: style,
        ..Default::default()
    };
    Arc::make_mut(&mut d.styles).styles.push(st);
    let craft_wordmodel::Block::Para(p) = Arc::make_mut(&mut d.body[0]) else { panic!("a paragraph") };
    p.props.style = Some("Loud".into());
    *p = {
        let mut q = craft_wordmodel::Paragraph { props: p.props.clone(), ..Default::default() };
        q.insert_text(0, "b", &CharProps::default()).unwrap();
        q.insert_text(0, "a", &own).unwrap();
        q
    };
    d
}

/// The look of the text's two characters.
fn looks(d: &Document) -> Vec<(f32, f32, bool, [bool; 5])> {
    let p = d.body[0].as_para().unwrap();
    (0..2)
        .map(|at| {
            let c = d.styles.resolve_char(p.props.style.as_deref(), p.props_of_char(at));
            (c.spacing, c.scale, c.position > 0.0, [c.outline, c.shadow, c.emboss, c.engrave, c.hidden])
        })
        .collect()
}

#[test]
fn text_back_to_normal_over_its_style_stays_so() {
    let on = Some(true);
    let off = Some(false);
    let cases = [
        (CharProps { spacing: Some(2.0), ..Default::default() }, CharProps { spacing: Some(0.0), ..Default::default() }),
        (CharProps { scale: Some(150.0), ..Default::default() }, CharProps { scale: Some(100.0), ..Default::default() }),
        (CharProps { position: Some(6.0), ..Default::default() }, CharProps { position: Some(0.0), ..Default::default() }),
        (CharProps { outline: on, ..Default::default() }, CharProps { outline: off, ..Default::default() }),
        (CharProps { shadow: on, ..Default::default() }, CharProps { shadow: off, ..Default::default() }),
        (CharProps { emboss: on, ..Default::default() }, CharProps { emboss: off, ..Default::default() }),
        (CharProps { engrave: on, ..Default::default() }, CharProps { engrave: off, ..Default::default() }),
        (CharProps { hidden: on, ..Default::default() }, CharProps { hidden: off, ..Default::default() }),
    ];
    for (style, own) in cases {
        let d = styled(style, own.clone());
        let was = looks(&d);
        assert_ne!(was[0], was[1], "{own:?}");
        assert_eq!(looks(&import(&export_model(&d).unwrap()).unwrap()), was, "{own:?}");
    }
}
