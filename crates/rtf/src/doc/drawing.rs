//! Drawing objects of Word 6 and 95 (`\do`): text boxes, rectangles, ellipses and lines, before
//! Word 97 replaced them with `\shp`. Word 97 and later still write one in `\shprslt` as the copy
//! of a shape for older readers; other programs write them on their own.

use craft_wordmodel::fill::Fill;
use craft_wordmodel::para::{Anchor, Float, ShapeKind, Wrap};

use super::shape::{TWIPS, points};
use super::{Rgb, model};

/// Where a drawing goes: its kind, width and height (points), place and look.
pub(super) type Placed = (ShapeKind, f32, f32, Float, model::BoxLook);

/// A `\do` group being read. Lengths are in twips.
#[derive(Default)]
pub(super) struct Drawing {
    kind: Option<ShapeKind>,
    /// `\dpgroup` or `\dpcallout`: several drawings in one, which are not read.
    compound: bool,
    bx: Option<Anchor>,
    by: Option<Anchor>,
    /// `\dpx`, `\dpy`, `\dpxsize`, `\dpysize`.
    rect: [i64; 4],
    /// `\dodhgt`: its place in the stack of drawings.
    height: Option<i32>,
    /// `\dptxbxmar`: the space around a text box's text.
    margin: Option<i64>,
    /// The first two points of a line (`\dpptx`, `\dppty`).
    xs: Vec<i32>,
    ys: Vec<i32>,
    /// `\dpfillpat`: 0 is no fill, 1 the background colour alone.
    pattern: i32,
    fill: [Option<u8>; 3],
    line: [Option<u8>; 3],
    line_width: Option<i64>,
    no_line: bool,
}

/// A colour of which at least one part is given.
fn color([r, g, b]: [Option<u8>; 3]) -> Option<Rgb> {
    (r.is_some() || g.is_some() || b.is_some()).then(|| Rgb(r.unwrap_or(0), g.unwrap_or(0), b.unwrap_or(0)))
}

impl Drawing {
    /// Reads one word of the group.
    pub(super) fn word(&mut self, w: &str, p: Option<i32>) {
        let v = p.unwrap_or(0);
        let byte = Some(v.clamp(0, 255) as u8);
        let long = i64::from(v);
        match w {
            "dobxpage" => self.bx = Some(Anchor::Page),
            "dobxmargin" => self.bx = Some(Anchor::Margin),
            "dobxcolumn" => self.bx = Some(Anchor::Column),
            "dobypage" => self.by = Some(Anchor::Page),
            "dobymargin" => self.by = Some(Anchor::Margin),
            "dobypara" => self.by = Some(Anchor::Paragraph),
            "dodhgt" => self.height = Some(v),
            "dpgroup" | "dpcallout" => self.compound = true,
            "dptxbx" => self.set_kind(ShapeKind::TextBox),
            "dprect" => self.set_kind(ShapeKind::Rectangle),
            "dproundr" if self.kind == Some(ShapeKind::Rectangle) => self.kind = Some(ShapeKind::RoundedRectangle),
            "dpellipse" => self.set_kind(ShapeKind::Ellipse),
            "dpline" => self.set_kind(ShapeKind::Line),
            "dptxbxmar" => self.margin = Some(long),
            "dpptx" if self.xs.len() < 2 => self.xs.push(v),
            "dppty" if self.ys.len() < 2 => self.ys.push(v),
            "dpx" => self.rect[0] = long,
            "dpy" => self.rect[1] = long,
            "dpxsize" => self.rect[2] = long,
            "dpysize" => self.rect[3] = long,
            "dpfillpat" => self.pattern = v,
            "dpfillbgcr" => self.fill[0] = byte,
            "dpfillbgcg" => self.fill[1] = byte,
            "dpfillbgcb" => self.fill[2] = byte,
            "dplinecor" => self.line[0] = byte,
            "dplinecog" => self.line[1] = byte,
            "dplinecob" => self.line[2] = byte,
            "dplinew" => self.line_width = Some(long),
            "dplinehollow" => self.no_line = true,
            _ => {}
        }
    }

    /// The first drawing of the group counts.
    fn set_kind(&mut self, kind: ShapeKind) {
        self.kind.get_or_insert(kind);
    }

    /// The drawing read, unless it is of a kind not read here.
    pub(super) fn placed(&self) -> Option<Placed> {
        let kind = self.kind.filter(|_| !self.compound)?;
        let [x, y, w, h] = self.rect.map(|v| points(v, TWIPS));
        // Without a width Word's thin line; a width of 0 is the thinnest line, not none.
        let line_width = self.line_width.map_or(0.75, |v| points(v, TWIPS).max(0.25));
        let look = model::BoxLook {
            fill: (self.pattern > 0).then(|| Fill::Solid { color: color(self.fill).unwrap_or(Rgb::WHITE), transparency: 0.0 }),
            line: (!self.no_line).then(|| (color(self.line).unwrap_or(Rgb::BLACK), line_width)),
            inset: self.margin.map(|v| [points(v, TWIPS).max(0.0); 4]),
            ..model::BoxLook::default()
        };
        // A shape with no place in the stack is a background: the text it frames is the body's.
        let behind = self.height.is_none() && kind != ShapeKind::TextBox;
        let rises = |v: &[i32]| matches!(v, [a, b] if a > b);
        let float = Float {
            wrap: if behind { Wrap::BehindText } else { Wrap::InFrontOfText },
            h_rel: self.bx.unwrap_or(Anchor::Column),
            v_rel: self.by.unwrap_or(Anchor::Paragraph),
            x,
            y,
            z: self.height.map_or(0, |v| u32::try_from(v).unwrap_or(0).saturating_add(1)),
            flip_v: kind == ShapeKind::Line && rises(&self.xs) != rises(&self.ys),
            ..Float::default()
        };
        Some((kind, w.max(0.0), h.max(0.0), float, look))
    }
}
