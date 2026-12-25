//! A shape's gradient fill ([MS-ODRAW] §2.3.7): between the fill's colour and its back colour.

use std::sync::Arc;

use craft_wordmodel::Rgb;
use craft_wordmodel::fill::{Fill, Gradient, GradientFlip, GradientKind};
use craft_wordmodel::wordart::GradStop;

/// The properties of a gradient fill, as the file gives them.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Shade {
    /// `fillType`.
    kind: u32,
    /// `fillBackColor`, an `OfficeArtCOLORREF`.
    back: Option<u32>,
    /// `fillBackOpacity`, in 65536ths.
    back_opacity: Option<u32>,
    /// `fillAngle`, 16.16 degrees.
    angle: i32,
    /// `fillFocus`, percent.
    focus: i32,
}

impl Shade {
    /// Keeps property `id`, one of a gradient's.
    pub(crate) fn set(&mut self, id: u16, value: u32) {
        match id {
            0x0180 => self.kind = value,
            0x0183 => self.back = Some(value),
            0x0184 => self.back_opacity = Some(value),
            0x018B => self.angle = value as i32,
            0x018C => self.focus = value as i32,
            _ => {}
        }
    }

    /// The back colour of a shape filled with `fore`: a colour of its own, or a darker or lighter
    /// `fore` (a gradient of one colour).
    fn back_color(&self, fore: Rgb) -> Rgb {
        let Some(v) = self.back else { return Rgb::WHITE };
        match v.to_le_bytes() {
            // The fill's colour (0xF0): as it is, darkened (1) or lightened (2). 255 changes nothing,
            // and 0 makes it black or white.
            [0xF0, 0, _, 0x10] => fore,
            [0xF0, how @ (1 | 2), amount, 0x10] => {
                let part = |c: u8| (u32::from(c) * u32::from(amount) / 255) as u8;
                let Rgb(r, g, b) = fore;
                if how == 1 { Rgb(part(r), part(g), part(b)) } else { Rgb(255 - part(255 - r), 255 - part(255 - g), 255 - part(255 - b)) }
            }
            _ => crate::officeart::color(v).unwrap_or(Rgb::WHITE),
        }
    }

    /// `fill`, a shape's fill colour, as the gradient it is part of; as it is when the file states
    /// no gradient along a line (`msofillShade`, `msofillShadeScale`).
    pub(super) fn fill(&self, fill: Option<Fill>) -> Option<Fill> {
        let Some(Fill::Solid { color, transparency }) = fill else { return fill };
        if !matches!(self.kind, 4 | 7) {
            return fill;
        }
        let fore = |pos| GradStop { pos, color, transparency };
        let back_color = self.back_color(color);
        let back_transparency = self.back_opacity.map_or(0.0, |o| 100.0 - o.min(65_536) as f32 / 655.36);
        let back = |pos| GradStop { pos, color: back_color, transparency: back_transparency };
        // Without a focus the gradient starts at the back colour, and at ±100 % at the shape's own.
        // In between, the back colour is at the focus and the shape's at both ends; a negative
        // focus swaps them.
        let at = self.focus.unsigned_abs().min(100) as f32;
        let stops = match self.focus {
            0 => vec![back(0.0), fore(100.0)],
            _ if at >= 100.0 => vec![fore(0.0), back(100.0)],
            f if f > 0 => vec![fore(0.0), back(at), fore(100.0)],
            _ => vec![back(0.0), fore(at), back(100.0)],
        };
        // The file's angle turns counterclockwise from a gradient that runs down the shape; the
        // model's turns clockwise from one that runs to the right.
        let angle = (90.0 - f64::from(self.angle) / 65_536.0).rem_euclid(360.0) as f32;
        let kind = GradientKind::Linear { angle, scaled: false };
        Fill::Gradient(Arc::new(Gradient { stops, kind, tile: None, rot_with_shape: true, flip: GradientFlip::None })).sanitized().or(fill)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: Rgb = Rgb(200, 0, 0);
    const BLUE: Rgb = Rgb(0, 0, 255);

    fn shade(props: &[(u16, u32)]) -> Shade {
        let mut s = Shade::default();
        for (id, v) in [(0x0180, 7), (0x0183, 0x00FF_0000)].iter().chain(props) {
            s.set(*id, *v);
        }
        s
    }

    fn gradient(props: &[(u16, u32)]) -> Arc<Gradient> {
        match shade(props).fill(Some(Fill::solid(RED))) {
            Some(Fill::Gradient(g)) => g,
            other => panic!("{props:?}: {other:?}"),
        }
    }

    #[test]
    fn a_gradients_colors_stand_around_its_focus() {
        let stops = |focus: i32| -> Vec<(f32, Rgb)> { gradient(&[(0x018C, focus as u32)]).stops.iter().map(|s| (s.pos, s.color)).collect() };
        assert_eq!(stops(0), [(0.0, BLUE), (100.0, RED)]);
        assert_eq!(stops(50), [(0.0, RED), (50.0, BLUE), (100.0, RED)]);
        assert_eq!(stops(-20), [(0.0, BLUE), (20.0, RED), (100.0, BLUE)]);
        assert_eq!(stops(100), [(0.0, RED), (100.0, BLUE)]);
        // Outside the range it is held to it.
        assert_eq!(stops(i32::MIN), stops(100));
    }

    #[test]
    fn a_gradients_angle_turns_counterclockwise_from_downwards() {
        let angle = |degrees: i32| match gradient(&[(0x018B, (degrees * 65_536) as u32)]).kind {
            GradientKind::Linear { angle, .. } => angle,
            other => panic!("{other:?}"),
        };
        assert_eq!([0, 90, -45, -90, 180].map(angle), [90.0, 0.0, 135.0, 180.0, 270.0]);
    }

    #[test]
    fn a_gradient_of_one_color_ends_in_a_darker_or_lighter_one() {
        let back = |v: u32| shade(&[(0x0183, v)]).back_color(RED);
        assert_eq!(back(0x1000_00F0), RED);
        assert_eq!((back(0x10FF_01F0), back(0x1000_01F0)), (RED, Rgb::BLACK));
        assert_eq!((back(0x10FF_02F0), back(0x1000_02F0)), (RED, Rgb::WHITE));
        let (dark, light) = (back(0x1080_01F0), back(0x1080_02F0));
        assert!(dark.0 < RED.0 && dark.1 == 0, "{dark:?}");
        assert!(light.0 > RED.0 && light.1 > 0, "{light:?}");
    }

    #[test]
    fn each_color_of_a_gradient_has_its_own_opacity() {
        let g = gradient(&[(0x0184, 16_384), (0x018C, 100)]);
        assert_eq!(g.stops.iter().map(|s| s.transparency).collect::<Vec<_>>(), [0.0, 75.0]);
    }

    #[test]
    fn a_shape_without_a_gradient_keeps_its_fill() {
        assert_eq!(shade(&[]).fill(None), None);
        let solid = Some(Fill::solid(RED));
        assert_eq!(shade(&[(0x0180, 0)]).fill(solid.clone()), solid);
    }
}
