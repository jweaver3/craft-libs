//! Objects placed from the page in a table cell: laid out in the cell, or on the page (ODF 1.3
//! §20.267 `style:flow-with-text`, Word's "Layout in table cell").

use crate::text::import;
use crate::text::tests::{NS_T, content_of, export_model, package};
use craft_wordmodel::Document;

/// Whether each floating object, by its width in points, is laid out outside of its cell.
fn outside(d: &Document) -> Vec<(i32, bool)> {
    let mut out = Vec::new();
    let mut note = |p: &craft_wordmodel::Paragraph| {
        out.extend(p.objects.iter().filter_map(|o| o.frame()).map(|(w, _, f)| (w.round() as i32, f.outside_cell)));
    };
    for b in d.body.iter() {
        craft_wordmodel::walk::each_para(b, 0, &mut note);
    }
    out.sort_unstable();
    out
}

#[test]
fn an_object_placed_from_the_page_stays_in_its_table_cell() {
    let style = |name: &str, flow: &str| {
        format!(
            r#"<style:style style:name="{name}" style:family="graphic"><style:graphic-properties style:wrap="run-through" style:horizontal-pos="from-left" style:horizontal-rel="page" style:vertical-pos="from-top" style:vertical-rel="page" style:flow-with-text="{flow}"/></style:style>"#
        )
    };
    let shape = |style: &str, w: u32| {
        format!(
            r#"<text:p><draw:rect text:anchor-type="paragraph" draw:style-name="{style}" svg:x="10pt" svg:y="10pt" svg:width="{w}pt" svg:height="20pt"/>text</text:p>"#
        )
    };
    let content = format!(
        r#"<office:document-content {NS_T} xmlns:draw="urn:oasis:names:tc:opendocument:xmlns:drawing:1.0" xmlns:svg="urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0"><office:automatic-styles>{}{}</office:automatic-styles><office:body><office:text>{}<table:table><table:table-column table:number-columns-repeated="2"/><table:table-row><table:table-cell>{}</table:table-cell><table:table-cell>{}</table:table-cell></table:table-row></table:table><text:p/></office:text></office:body></office:document-content>"#,
        style("held", "true"),
        style("free", "false"),
        shape("free", 30),
        shape("held", 40),
        shape("free", 50),
    );
    let d = import(&package(&content, None)).unwrap();
    // The one in no cell isn't outside of one.
    let read = [(30, false), (40, false), (50, true)];
    assert_eq!(outside(&d), read);

    let saved = export_model(&d).unwrap();
    assert_eq!(outside(&import(&saved).unwrap()), read);
    // Anchored to the page, it would be placed from it whatever its style says.
    let content = content_of(&saved);
    let held = content.split("<draw:rect").find(|s| s.contains(r#"svg:width="40pt""#)).unwrap();
    assert!(held.contains(r#"text:anchor-type="paragraph""#), "{held}");
}
