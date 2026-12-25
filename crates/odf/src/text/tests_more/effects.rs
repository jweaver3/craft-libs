//! Shapes' shadows, glows and soft edges.

use crate::text::import;
use crate::text::tests::{NS_T, content_of, export_model, package};
use craft_wordmodel::effects::{Glow, Shadow, ShapeEffects};
use craft_wordmodel::para::{Float, InlineObject, OBJ, Run, ShapeKind, Wrap};
use craft_wordmodel::props::Rgb;
use craft_wordmodel::{Document, Paragraph, para_block};

const NS_D: &str = r#"xmlns:draw="urn:oasis:names:tc:opendocument:xmlns:drawing:1.0" xmlns:svg="urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0" xmlns:loext="urn:org:documentfoundation:names:experimental:office:xmlns:loext:1.0""#;

fn effects(d: &Document) -> Vec<(ShapeKind, ShapeEffects)> {
    let shape = |o: &InlineObject| match o {
        InlineObject::Shape { kind, effects, .. } => Some((*kind, *effects)),
        _ => None,
    };
    d.body.iter().filter_map(|b| b.as_para()).flat_map(|p| p.objects.iter().filter_map(shape)).collect()
}

fn saved(d: &Document) -> Vec<(ShapeKind, ShapeEffects)> {
    effects(&import(&export_model(d).unwrap()).unwrap())
}

/// Whether two sets of effects look the same, their lengths and angles rounded as the file's are.
fn alike(a: ShapeEffects, b: ShapeEffects) -> bool {
    let near = |x: f32, y: f32| (x - y).abs() < 0.6;
    let shadow = match (a.shadow, b.shadow) {
        (Some(s), Some(t)) => {
            let ((sx, sy), (tx, ty)) = (s.offset(), t.offset());
            near(sx, tx) && near(sy, ty) && near(s.blur, t.blur) && near(s.transparency, t.transparency) && s.color == t.color
        }
        (None, None) => true,
        _ => false,
    };
    let glow = match (a.glow, b.glow) {
        (Some(g), Some(h)) => near(g.size, h.size) && near(g.transparency, h.transparency) && g.color == h.color,
        (None, None) => true,
        _ => false,
    };
    shadow && glow && a.soft_edge.is_some() == b.soft_edge.is_some() && near(a.soft_edge.unwrap_or(0.0), b.soft_edge.unwrap_or(0.0))
}

#[test]
fn a_shapes_shadow_is_read_with_what_its_styles_state() {
    // The offset and colour come from the default style, as LibreOffice writes them; a hidden
    // shadow is none.
    let styles = format!(
        r##"<office:document-styles {NS_T} {NS_D}><office:styles><style:default-style style:family="graphic"><style:graphic-properties draw:shadow-offset-x="3pt" draw:shadow-offset-y="4pt" draw:shadow-color="#ff0000"/></style:default-style></office:styles></office:document-styles>"##
    );
    let content = format!(
        r#"<office:document-content {NS_T} {NS_D}><office:automatic-styles><style:style style:name="a" style:family="graphic"><style:graphic-properties draw:shadow="visible" draw:shadow-opacity="40%" loext:shadow-blur="5pt"/></style:style><style:style style:name="b" style:family="graphic"><style:graphic-properties draw:shadow="hidden"/></style:style></office:automatic-styles><office:body><office:text><text:p><draw:rect draw:style-name="a" text:anchor-type="as-char" svg:width="50pt" svg:height="40pt"/><draw:rect draw:style-name="b" text:anchor-type="as-char" svg:width="50pt" svg:height="40pt"/></text:p></office:text></office:body></office:document-content>"#
    );
    let got = effects(&import(&package(&content, Some(&styles))).unwrap());
    let s = got[0].1.shadow.unwrap();
    assert_eq!((s.color, s.distance, s.blur, s.transparency), (Rgb(255, 0, 0), 5.0, 5.0, 60.0));
    let (x, y) = s.offset();
    assert!((x - 3.0).abs() < 0.01 && (y - 4.0).abs() < 0.01, "{x} {y}");
    assert!(got[1].1.is_empty());
}

fn turned(rot: f32, flips: (bool, bool), effects: ShapeEffects, kind: ShapeKind) -> Document {
    let mut p = Paragraph::new();
    p.text.push(OBJ);
    p.objects.push(InlineObject::Shape {
        kind,
        w: 50.0,
        h: 40.0,
        fill: Some(craft_wordmodel::fill::Fill::solid(Rgb(1, 2, 3))),
        stroke: Some(Rgb(4, 5, 6)),
        stroke_width: 1.5,
        float: Float { wrap: Wrap::Square, rot, flip_h: flips.0, flip_v: flips.1, ..Default::default() },
        story: None,
        freeform: None,
        effects,
        extra: Default::default(),
    });
    p.runs = vec![Run { len: p.text.len(), props: Default::default() }];
    let mut d = Document::new();
    d.body = vec![para_block(p)];
    d
}

#[test]
fn effects_are_saved_with_the_shape() {
    let shadow = Shadow { color: Rgb(9, 8, 7), transparency: 30.0, blur: 6.0, distance: 10.0, angle: 200.0, rot_with_shape: false };
    let all = ShapeEffects { shadow: Some(shadow), glow: Some(Glow { color: Rgb(1, 200, 3), size: 8.0, transparency: 40.0 }), soft_edge: Some(3.0) };
    let only_shadow = ShapeEffects { shadow: Some(shadow), ..Default::default() };
    for kind in [ShapeKind::Rectangle, ShapeKind::Ellipse, ShapeKind::Triangle] {
        for want in [all, only_shadow, ShapeEffects::default()] {
            let got = saved(&turned(0.0, (false, false), want, kind));
            assert!(got.len() == 1 && got[0].0 == kind && alike(got[0].1, want), "{want:?} became {got:?}");
            // LibreOffice draws a glow and soft edges on nothing else.
            let custom = content_of(&export_model(&turned(0.0, (false, false), want, kind)).unwrap()).contains("<draw:custom-shape");
            assert!(custom || want.glow.is_none(), "{kind:?}");
        }
    }
}

#[test]
fn a_shadow_that_turns_with_its_shape_is_cast_where_it_was() {
    // `rotWithShape` has no ODF form: the file's offset is the page's.
    for (rot, flips, angle) in [(90.0, (false, false), 120.0), (0.0, (true, false), 150.0), (0.0, (false, true), 330.0), (90.0, (true, false), 240.0)]
    {
        let own = Shadow { distance: 10.0, angle: 30.0, rot_with_shape: true, ..Default::default() };
        let page = Shadow { angle, rot_with_shape: false, ..own };
        let [own, page] = [own, page].map(|s| ShapeEffects { shadow: Some(s), ..Default::default() });
        let got = saved(&turned(rot, flips, own, ShapeKind::Triangle));
        assert!(alike(got[0].1, page), "{rot} {flips:?}: {got:?}");
        let fixed = saved(&turned(rot, flips, page, ShapeKind::Triangle));
        assert!(alike(fixed[0].1, page), "{rot} {flips:?}: {fixed:?}");
    }
}
