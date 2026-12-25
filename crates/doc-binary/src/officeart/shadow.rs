//! A shape's shadow ([MS-ODRAW] §2.3.13, Shadow Style).

use craft_wordmodel::Rgb;
use craft_wordmodel::effects::{Shadow, ShapeEffects};

/// The properties of a shadow, as the file gives them.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct ShadowProps {
    /// `fShadow`: the shape has one. A file keeps the settings of a shadow that is off.
    on: bool,
    /// `shadowColor`, an `OfficeArtCOLORREF`.
    color: Option<u32>,
    /// `shadowOpacity`, 65536ths.
    opacity: Option<u32>,
    /// `shadowOffsetX` and `shadowOffsetY`, EMUs.
    x: Option<i32>,
    y: Option<i32>,
}

impl ShadowProps {
    /// Keeps property `id`, one of a shadow's.
    pub(super) fn set(&mut self, id: u16, value: u32) {
        match id {
            0x0201 => self.color = Some(value),
            0x0204 => self.opacity = Some(value),
            0x0205 => self.x = Some(value as i32),
            0x0206 => self.y = Some(value as i32),
            // fShadow (bit 1) is valid when fUsefShadow (bit 17) is set.
            0x023F if value & (1 << 17) != 0 => self.on = value & (1 << 1) != 0,
            _ => {}
        }
    }

    /// The shape's effects: its shadow, what the file leaves out being gray, opaque and 2 points
    /// off each way. The second shadow of a double or embossed one is left out, and a shadow in
    /// perspective is drawn straight.
    pub(crate) fn effects(&self) -> ShapeEffects {
        if !self.on {
            return ShapeEffects::default();
        }
        let len = |v: Option<i32>| v.map_or(2.0, |e| (f64::from(e) / 12_700.0) as f32);
        let (x, y) = (len(self.x), len(self.y));
        let shadow = Shadow {
            color: self.color.and_then(super::color).unwrap_or(Rgb(0x80, 0x80, 0x80)),
            transparency: self.opacity.map_or(0.0, |o| 100.0 - o.min(65_536) as f32 / 655.36),
            blur: 0.0,
            distance: x.hypot(y),
            angle: y.atan2(x).to_degrees(),
            rot_with_shape: false,
        };
        ShapeEffects { shadow: Some(shadow.sanitized()), ..ShapeEffects::default() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// fUsefShadow and fShadow.
    const ON: (u16, u32) = (0x023F, 0x0002_0002);

    fn shadow(props: &[(u16, u32)]) -> Option<Shadow> {
        let mut s = ShadowProps::default();
        for (id, v) in props {
            s.set(*id, *v);
        }
        s.effects().shadow
    }

    #[test]
    fn a_shadow_falls_where_its_offsets_say() {
        // 3.75 points to the right and 2.5 down, and left and up as far.
        let near = |s: Option<Shadow>, (x, y): (f32, f32)| {
            let (sx, sy) = s.expect("a shadow").offset();
            assert!((sx - x).abs() < 0.01 && (sy - y).abs() < 0.01, "{sx} {sy}");
        };
        near(shadow(&[ON, (0x0205, 47_625), (0x0206, 31_750)]), (3.75, 2.5));
        near(shadow(&[ON, (0x0205, -47_625_i32 as u32), (0x0206, -31_750_i32 as u32)]), (-3.75, -2.5));
        near(shadow(&[ON]), (2.0, 2.0));
    }

    #[test]
    fn a_shadow_has_its_colour_and_opacity() {
        let s = shadow(&[ON, (0x0201, 0x0000_00FF), (0x0204, 16_384)]).expect("a shadow");
        assert_eq!((s.color, s.opacity()), (Rgb(255, 0, 0), 0.25));
        assert_eq!(shadow(&[ON]).map(|s| s.opacity()), Some(1.0));
    }

    #[test]
    fn a_shadow_that_is_off_is_not_shown() {
        assert_eq!(shadow(&[(0x0201, 0), (0x0205, 47_625)]), None);
        assert_eq!(shadow(&[(0x023F, 0x0002_0000)]), None);
        // Without its use bit the flag says nothing.
        assert_eq!(shadow(&[(0x023F, 2)]), None);
    }
}
