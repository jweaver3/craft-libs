//! The layer a drawing shape is written on: LibreOffice puts one without a layer behind the text,
//! where the background of a table cell or paragraph covers it.

use craft_wordmodel::para::{InlineObject, Wrap};

use crate::text::import;
use crate::text::tests::{NS_T, content_of, export_model, package};

const NS_D: &str =
    r#"xmlns:draw="urn:oasis:names:tc:opendocument:xmlns:drawing:1.0" xmlns:svg="urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0""#;

/// The layers of the drawing objects of a paragraph with a shape and a group of two, all with
/// `wrap`: the shape's, then the members'.
fn layers(wrap: Wrap) -> Vec<Option<String>> {
    let rect = r#"<draw:rect svg:width="1in" svg:height="1in" svg:x="0in" svg:y="0in"/>"#;
    let anchored = rect.replace("<draw:rect", r#"<draw:rect text:anchor-type="paragraph""#);
    let content = format!(
        r#"<office:document-content {NS_T} {NS_D}><office:body><office:text><text:p>{anchored}<draw:g text:anchor-type="paragraph">{rect}{rect}</draw:g>Text</text:p></office:text></office:body></office:document-content>"#
    );
    let mut d = import(&package(&content, None)).unwrap();
    d.objects_mut(&|o| matches!(o, InlineObject::Group { .. } | InlineObject::Shape { .. }), &mut |o| {
        if let Some(f) = o.float_mut() {
            f.wrap = wrap;
        }
    });
    let content = content_of(&export_model(&d).unwrap());
    let attr = |text: &str, name: &str| Some(text.split_once(&format!("{name}=\""))?.1.split('"').next()?.to_string());
    content
        .split("<draw:rect")
        .skip(1)
        .map(|shape| {
            let style = attr(shape, "draw:style-name")?;
            let def = content.split_once(&format!("style:name=\"{style}\""))?.1.split("</style:style>").next()?;
            attr(def, "style:run-through")
        })
        .collect()
}

#[test]
fn shapes_and_group_members_state_their_layer() {
    for wrap in [Wrap::Inline, Wrap::Square, Wrap::TopAndBottom, Wrap::InFrontOfText] {
        assert_eq!(layers(wrap), vec![Some("foreground".to_string()); 3], "{wrap:?}");
    }
    assert_eq!(layers(Wrap::BehindText), vec![Some("background".to_string()); 3]);
}
