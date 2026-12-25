//! The effects on a shape: its shadow (`draw:shadow`, `draw:shadow-offset-x`,
//! `draw:shadow-offset-y`, `draw:shadow-color`, `draw:shadow-opacity`) and, as LibreOffice writes
//! them in its own namespace, the shadow's blur, a glow and soft edges.
//!
//! A shadow's offset is the page's: it stays where it is as the shape turns.

use craft_flow::parse_color;
use craft_wordmodel::effects::{Glow, Shadow, ShapeEffects};
use craft_wordmodel::props::Rgb;

use super::writer::pt;
use super::xml::{Attrs, get, length};

/// The offset each way of a shadow that states none, points (LibreOffice's 3 mm).
const SHADOW_OFFSET: f32 = 8.5;

/// The effects a graphic style states.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Effects {
    /// `draw:shadow` is `visible`.
    shadow: Option<bool>,
    offset: [Option<f32>; 2],
    color: Option<Rgb>,
    opacity: Option<f32>,
    blur: Option<f32>,
    glow: Option<f32>,
    glow_color: Option<Rgb>,
    glow_transparency: Option<f32>,
    soft_edge: Option<f32>,
}

impl Effects {
    /// Those of a `style:graphic-properties` element.
    pub(super) fn read(a: &Attrs) -> Effects {
        let len = |k: &str| get(a, k).and_then(length).filter(|v| v.is_finite());
        let color = |k: &str| get(a, k).and_then(parse_color);
        let percent = |k: &str| get(a, k).and_then(|v| v.trim().strip_suffix('%')?.trim().parse::<f32>().ok()).filter(|v| v.is_finite());
        Effects {
            shadow: get(a, "draw:shadow").map(|v| v.trim() == "visible"),
            offset: [len("draw:shadow-offset-x"), len("draw:shadow-offset-y")],
            color: color("draw:shadow-color"),
            opacity: percent("draw:shadow-opacity"),
            blur: len("loext:shadow-blur"),
            glow: len("loext:glow-radius"),
            glow_color: color("loext:glow-color"),
            glow_transparency: percent("loext:glow-transparency"),
            soft_edge: len("loext:softedge-radius"),
        }
    }

    /// These, with `parent`'s for what they leave unsaid.
    pub(super) fn or(self, parent: &Effects) -> Effects {
        Effects {
            shadow: self.shadow.or(parent.shadow),
            offset: [self.offset[0].or(parent.offset[0]), self.offset[1].or(parent.offset[1])],
            color: self.color.or(parent.color),
            opacity: self.opacity.or(parent.opacity),
            blur: self.blur.or(parent.blur),
            glow: self.glow.or(parent.glow),
            glow_color: self.glow_color.or(parent.glow_color),
            glow_transparency: self.glow_transparency.or(parent.glow_transparency),
            soft_edge: self.soft_edge.or(parent.soft_edge),
        }
    }

    /// The effects of a shape in this style.
    pub(super) fn of_shape(&self) -> ShapeEffects {
        let shadow = self.shadow.unwrap_or(false).then(|| {
            let [x, y] = self.offset.map(|v| v.unwrap_or(SHADOW_OFFSET));
            Shadow {
                color: self.color.unwrap_or(Rgb::BLACK),
                transparency: 100.0 - self.opacity.unwrap_or(100.0),
                blur: self.blur.unwrap_or(0.0),
                distance: x.hypot(y),
                angle: y.atan2(x).to_degrees(),
                rot_with_shape: false,
            }
            .sanitized()
        });
        let glow = self
            .glow
            .filter(|r| *r > 0.0)
            .map(|size| Glow { color: self.glow_color.unwrap_or(Rgb::BLACK), size, transparency: self.glow_transparency.unwrap_or(0.0) }.sanitized());
        ShapeEffects { shadow, glow, soft_edge: self.soft_edge.filter(|r| *r > 0.0) }.sanitized()
    }
}

/// The graphic properties of a shape's `effects`, its shadow cast in the page's direction.
pub(super) fn effect_attrs(effects: &ShapeEffects) -> String {
    let effects = effects.sanitized();
    let hex = |c: Rgb| format!("#{}", c.hex().to_ascii_lowercase());
    let mut a = String::new();
    if let Some(s) = effects.shadow {
        let (x, y) = s.offset();
        a.push_str(&format!(
            " draw:shadow=\"visible\" draw:shadow-offset-x=\"{}\" draw:shadow-offset-y=\"{}\" draw:shadow-color=\"{}\" draw:shadow-opacity=\"{:.0}%\"",
            pt(x),
            pt(y),
            hex(s.color),
            100.0 - s.transparency
        ));
        if s.blur > 0.0 {
            a.push_str(&format!(" loext:shadow-blur=\"{}\"", pt(s.blur)));
        }
    }
    if let Some(g) = effects.glow {
        a.push_str(&format!(
            " loext:glow-radius=\"{}\" loext:glow-color=\"{}\" loext:glow-transparency=\"{:.0}%\"",
            pt(g.size),
            hex(g.color),
            g.transparency
        ));
    }
    if let Some(r) = effects.soft_edge {
        a.push_str(&format!(" loext:softedge-radius=\"{}\"", pt(r)));
    }
    a
}
