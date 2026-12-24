//! The space above and below paragraphs.

use std::sync::Arc;

use craft_wordmodel::Document;
use craft_wordmodel::props::ParaProps;
use craft_wordmodel::styles::{Style, StyleKind};

use crate::text::import;
use crate::text::tests::{content_of, export_model};

/// LibreOffice takes a paragraph's two margins and its contextual spacing as one: with one of
/// them stated, the others are none, whatever the style says.
#[test]
fn a_paragraph_with_a_margin_of_its_own_states_all_of_them() {
    let mut d = Document::from_text("Above\nBelow\nApart\nIndented\nIn a heading");
    let para = ParaProps { space_before: Some(24.0), space_after: Some(18.0), contextual_spacing: Some(true), ..Default::default() };
    let sheet = Arc::make_mut(&mut d.styles);
    sheet.get_mut("Heading1").unwrap().para = ParaProps { outline_level: Some(0), ..para.clone() };
    sheet.styles.push(Style {
        id: "Spaced".into(),
        name: "Spaced".into(),
        kind: StyleKind::Paragraph,
        based_on: Some("Normal".into()),
        para,
        ..Default::default()
    });
    let own = [
        ParaProps { space_before: Some(3.0), ..Default::default() },
        ParaProps { space_after: Some(3.0), ..Default::default() },
        ParaProps { contextual_spacing: Some(false), ..Default::default() },
        ParaProps { indent_left: Some(40.0), ..Default::default() },
        ParaProps { space_after: Some(5.0), ..Default::default() },
    ];
    for (i, props) in own.into_iter().enumerate() {
        let craft_wordmodel::Block::Para(p) = Arc::make_mut(&mut d.body[i]) else { panic!("a paragraph") };
        p.props = ParaProps { style: Some(if i == 4 { "Heading1" } else { "Spaced" }.into()), ..props };
    }
    let file = export_model(&d).unwrap();
    let content = content_of(&file);
    let has = |props: &str, name: &str| props.contains(name);
    let stated: Vec<[bool; 3]> = content
        .split("<style:paragraph-properties")
        .skip(1)
        .map(|s| s.split('>').next().unwrap())
        .map(|s| [has(s, "fo:margin-top="), has(s, "fo:margin-bottom="), has(s, "style:contextual-spacing=")])
        .collect();
    // An indent of its own is no reason to state them.
    assert_eq!(stated, [[true; 3], [true; 3], [true; 3], [false; 3], [true; 3]], "{content}");
    let looks = |d: &Document| {
        d.body
            .iter()
            .map(|b| d.styles.resolve_para(&b.as_para().unwrap().props))
            .map(|p| (p.space_before, p.space_after, p.contextual_spacing))
            .collect::<Vec<_>>()
    };
    assert_eq!(looks(&import(&file).unwrap()), looks(&d));
}
