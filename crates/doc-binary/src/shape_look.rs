//! How a drawn shape's fill and line look beyond their colours: how see-through the fill is
//! ([MS-ODRAW] Fill Style), and the line's dashes, ends and arrowheads (Line Style).

use craft_wordmodel::connector::{ArrowKind, ArrowSize, ArrowStyle, LineCap, ShapeExtra};
use craft_wordmodel::fill::Fill;
use craft_wordmodel::line_dash::LineDash;

/// A line's end: its arrowhead (`MSOLINEEND`), and that one's width and length.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct End {
    kind: u32,
    width: Option<u32>,
    length: Option<u32>,
}

impl End {
    fn style(&self) -> Option<ArrowStyle> {
        let kind = match self.kind {
            0 => return None,
            2 => ArrowKind::Stealth,
            3 => ArrowKind::Diamond,
            4 => ArrowKind::Oval,
            5 => ArrowKind::Arrow,
            _ => ArrowKind::Triangle,
        };
        let size = |v: Option<u32>| match v {
            Some(0) => ArrowSize::Small,
            Some(2) => ArrowSize::Large,
            _ => ArrowSize::Medium,
        };
        Some(ArrowStyle { kind, width: size(self.width), length: size(self.length) })
    }
}

/// The properties a shape states of its fill's and line's look.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Look {
    /// `fillOpacity`, 65536ths.
    opacity: Option<u32>,
    /// `lineDashing` (§2.4.15 `MSOLINEDASHING`).
    dash: u32,
    /// `lineEndCapStyle` (`MSOLINECAP`).
    cap: Option<u32>,
    start: End,
    end: End,
}

impl Look {
    /// Take property `pid` when it is one of these.
    pub(crate) fn apply(&mut self, pid: u16, op: u32) {
        match pid {
            0x0182 => self.opacity = Some(op),
            0x01CE => self.dash = op,
            0x01D0 => self.start.kind = op,
            0x01D1 => self.end.kind = op,
            0x01D2 => self.start.width = Some(op),
            0x01D3 => self.start.length = Some(op),
            0x01D4 => self.end.width = Some(op),
            0x01D5 => self.end.length = Some(op),
            0x01D7 => self.cap = Some(op),
            _ => {}
        }
    }

    /// `fill` as see-through as the shape says.
    pub(crate) fn fill(&self, fill: Option<Fill>) -> Option<Fill> {
        match (fill, self.opacity) {
            (Some(Fill::Solid { color, .. }), Some(op)) => {
                Some(Fill::Solid { color, transparency: (1.0 - op.min(0x1_0000) as f32 / 65_536.0) * 100.0 })
            }
            (fill, _) => fill,
        }
    }

    /// The line's dashes, ends and, for an `open` shape such as a line, its arrowheads.
    pub(crate) fn line(&self, open: bool) -> ShapeExtra {
        let dash = match self.dash {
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
        let cap = match self.cap {
            Some(0) => LineCap::Round,
            Some(1) => LineCap::Square,
            _ => LineCap::Flat,
        };
        let [start, end] = [self.start, self.end].map(|e| e.style().filter(|_| open));
        ShapeExtra {
            dash,
            cap,
            arrow_start: start.is_some(),
            arrow_end: end.is_some(),
            start_style: start.unwrap_or_default(),
            end_style: end.unwrap_or_default(),
            ..Default::default()
        }
    }
}
