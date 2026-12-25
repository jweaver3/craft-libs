//! Lines (`shapeType` 20, and 32, the straight connector), and how a shape's line is drawn: its
//! dashes and its arrowheads, by the OfficeArt properties of the same names ([MS-ODRAW] 2.3.8).

use craft_wordmodel::line_dash::LineDash;
use craft_wordmodel::para::ShapeKind;

use super::model::BoxLook;

/// The properties read, as the file gives them.
#[derive(Default)]
pub(super) struct Props {
    dashing: i64,
    start: i64,
    end: i64,
}

/// The kind of a line's `shapeType`.
pub(super) fn kind(shape_type: i64) -> Option<ShapeKind> {
    matches!(shape_type, 20 | 32).then_some(ShapeKind::Line)
}

/// A line's width in points: Word draws one of width 0 at the thinnest line.
pub(super) fn width(points: f32) -> f32 {
    if points > 0.0 { points } else { 0.25 }
}

impl Props {
    /// Keeps the property `name` when it is one of a line's.
    pub(super) fn set(&mut self, name: &str, value: Option<i64>) -> bool {
        let slot = match name {
            "lineDashing" => &mut self.dashing,
            "lineStartArrowhead" => &mut self.start,
            "lineEndArrowhead" => &mut self.end,
            _ => return false,
        };
        *slot = value.unwrap_or(0);
        true
    }

    /// Gives a shape of `kind` its dashes, and a line its arrowheads and no fill.
    pub(super) fn apply(&self, kind: ShapeKind, look: &mut BoxLook) {
        // MSOLINEDASHING.
        look.dash = match self.dashing {
            1 => LineDash::SystemDash,
            2 => LineDash::SystemDot,
            3 => LineDash::SystemDashDot,
            4 => LineDash::SystemDashDotDot,
            5 => LineDash::Dot,
            6 => LineDash::Dash,
            7 => LineDash::LongDash,
            8 => LineDash::DashDot,
            9 => LineDash::LongDashDot,
            10 => LineDash::LongDashDotDot,
            _ => LineDash::Solid,
        };
        if kind == ShapeKind::Line {
            look.fill = None;
            look.arrows = (self.start != 0, self.end != 0);
        }
    }
}

#[cfg(test)]
mod tests {
    use craft_wordmodel::para::InlineObject;
    use craft_wordmodel::{Document, connector::ShapeExtra};

    use super::*;
    use crate::doc::import;

    /// A shape from (1000, 2000) to `end`, in twips, with the properties `props`.
    fn shape(end: (i32, i32), props: &str) -> Document {
        let props: String =
            props.split_whitespace().map(|p| p.split_once('=').unwrap()).map(|(n, v)| format!(r"{{\sp{{\sn {n}}}{{\sv {v}}}}}")).collect();
        let at = format!(r"\shpleft1000\shptop2000\shpright{}\shpbottom{}\shpbxpage\shpbypage\shpwr3", end.0, end.1);
        // Word follows the shape with a copy for older readers.
        let copy = r"{\shprslt{\*\do\dobxpage\dobypage\dpline\dpptx0\dppty0\dpptx100\dppty0\dpx0\dpy0\dpxsize100\dpysize0}}";
        import(format!(r"{{\rtf1\pard {{\shp{{\*\shpinst{at}{props}}}{copy}}}Text\par}}").as_bytes()).unwrap()
    }

    fn objects(d: &Document) -> Vec<&InlineObject> {
        d.body.iter().filter_map(|b| b.as_para()).flat_map(|p| p.objects.iter()).collect()
    }

    fn extra(props: &str) -> ShapeExtra {
        let d = shape((3000, 2000), props);
        match objects(&d)[..] {
            [InlineObject::Shape { extra, .. }] => extra.clone(),
            ref other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_line_is_read_once_where_it_stands() {
        for shape_type in [20, 32] {
            let d = shape((3000, 2000), &format!("shapeType={shape_type} fFlipV=1 lineColor=255 lineWidth=25400"));
            let [InlineObject::Shape { kind: ShapeKind::Line, w, h, fill: None, stroke, stroke_width, float, .. }] = objects(&d)[..] else {
                panic!("{:?}", objects(&d));
            };
            assert_eq!((*w, *h, float.x, float.y, float.flip_v), (100.0, 0.0, 50.0, 100.0, true));
            assert_eq!((stroke.map(|c| (c.0, c.1, c.2)), *stroke_width), (Some((255, 0, 0)), 2.0));
        }
    }

    #[test]
    fn a_line_of_width_0_is_drawn_thin_and_one_turned_off_is_not() {
        let stroke = |props: &str| {
            let d = shape((3000, 2000), props);
            match objects(&d)[..] {
                [InlineObject::Shape { stroke, stroke_width, .. }] => stroke.map(|_| *stroke_width),
                ref other => panic!("{other:?}"),
            }
        };
        for kind in ["1", "20"] {
            assert!(stroke(&format!("shapeType={kind} lineWidth=0")).is_some_and(|w| w > 0.0 && w < 0.5));
            assert_eq!(stroke(&format!("shapeType={kind} lineWidth=0 fLine=0")), None);
        }
    }

    #[test]
    fn a_line_keeps_its_dashes_and_arrowheads() {
        let got = extra("shapeType=20 lineDashing=6 lineEndArrowhead=1");
        assert_eq!((got.dash, got.arrow_start, got.arrow_end), (LineDash::Dash, false, true));
        let got = extra("shapeType=20 lineDashing=2 lineStartArrowhead=5");
        assert_eq!((got.dash, got.arrow_start, got.arrow_end), (LineDash::SystemDot, true, false));
        // A closed shape has dashes but no ends.
        let got = extra("shapeType=1 lineDashing=10 lineEndArrowhead=1");
        assert_eq!((got.dash, got.arrow_start, got.arrow_end), (LineDash::LongDashDotDot, false, false));
    }
}
