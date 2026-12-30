//! Groups of shapes (`\shpgrp`). The group is described as a shape is, by a `\shpinst` with its
//! place on the page, which also holds the `\shp` and `\shpgrp` of its members. These are placed
//! (`relLeft`…) in coordinates of the group's own (`groupLeft`…), which its frame stretches over.
//!
//! A group with a member that isn't read (a line, a freeform) keeps its `\shprslt` copy instead,
//! where the copy holds anything; one in line keeps the picture Word writes after it.

use craft_wordmodel::para::{Float, Wrap};

use super::{Inline, Reader, ShapeSt, TWIPS, model};

/// Most groups read one in another (`craft-flow` keeps no more).
const MAX_NESTED: usize = model::MAX_GROUP_DEPTH;

/// Most members read of one group.
const MAX_MEMBERS: usize = craft_wordmodel::para::MAX_GROUP_CHILDREN;

/// What a group has besides what any shape has.
#[derive(Default)]
pub(super) struct GroupSt {
    /// `groupLeft`, `groupTop`, `groupRight`, `groupBottom`.
    coords: [i64; 4],
    members: Vec<Member>,
    /// A member could not be read, or placed: the group's `\shprslt` copy, when it has one, shows
    /// it.
    partial: bool,
    /// The frame of a group in a group.
    float: Option<Box<Float>>,
    /// Whether the paragraph had anything in it before the group.
    after_text: bool,
    /// The group read, while its copy may still replace it, and where the text was before the
    /// copy.
    waiting: Option<(Inline, [usize; 3])>,
}

/// A member: its place in the group's coordinates (left, top, right, bottom).
struct Member {
    rect: [i64; 4],
    what: What,
}

enum What {
    One(Box<Inline>),
    Group(Box<GroupSt>),
}

/// How a member is turned and mirrored, which is all its own frame says.
fn turn_only(f: &Float) -> Option<Box<Float>> {
    let f = Float { rot: f.rot, flip_h: f.flip_h, flip_v: f.flip_v, ..Float::default() };
    (f != Float::default()).then(|| Box::new(f))
}

impl GroupSt {
    /// The size of the group's coordinates; `None` when it gives none.
    fn extent(&self) -> Option<(f64, f64)> {
        let [l, t, r, b] = self.coords;
        let (w, h) = (r.saturating_sub(l), b.saturating_sub(t));
        (w > 0 && h > 0).then_some((w as f64, h as f64))
    }

    /// The members, placed in a group `w` × `h` points large.
    fn placed(self, w: f64, h: f64) -> Vec<model::Member> {
        // Without coordinates of its own, the members are in twips.
        let (sx, sy) = self.extent().map_or((1.0 / f64::from(TWIPS), 1.0 / f64::from(TWIPS)), |(cw, ch)| (w / cw, h / ch));
        let [left, top, ..] = self.coords;
        let place = |m: Member| {
            let [l, t, r, b] = m.rect;
            let (w, h) = (r.saturating_sub(l).max(0) as f64 * sx, b.saturating_sub(t).max(0) as f64 * sy);
            let inline = match m.what {
                What::One(mut one) => {
                    match &mut *one {
                        Inline::Shape { w: own_w, h: own_h, float, .. } => {
                            (*own_w, *own_h) = (w as f32, h as f32);
                            *float = float.as_deref().and_then(turn_only);
                        }
                        Inline::Image(img) => {
                            (img.w, img.h) = (w as f32, h as f32);
                            img.float = img.float.as_deref().and_then(turn_only);
                        }
                        _ => {}
                    }
                    *one
                }
                What::Group(g) => {
                    let float = g.float.as_deref().and_then(turn_only);
                    Inline::Group { w: w as f32, h: h as f32, float, members: g.placed(w, h), link: None }
                }
            };
            let (x, y) = (l.saturating_sub(left) as f64 * sx, t.saturating_sub(top) as f64 * sy);
            model::Member { x: x as f32, y: y as f32, inline, link: None }
        };
        self.members.into_iter().map(place).collect()
    }
}

impl ShapeSt {
    /// A property that only a group (`groupLeft`…) or a member of one (`relLeft`…) has.
    pub(super) fn group_prop(&mut self, v: Option<i64>) {
        let name = self.sn.trim();
        let sides = |of: &str| ["Left", "Top", "Right", "Bottom"].iter().position(|s| name.strip_prefix(of) == Some(s));
        if let Some(i) = sides("rel") {
            self.rect[i] = v.unwrap_or(0);
        } else if let Some((i, g)) = sides("group").zip(self.group.as_deref_mut()) {
            g.coords[i] = v.unwrap_or(0);
        }
    }
}

impl Reader {
    /// `\shpgrp`: a group starts, on its own or in the one being read.
    pub(super) fn start_group(&mut self) {
        let shp_depth = self.depth();
        let group = GroupSt { after_text: self.para_has, ..Default::default() };
        self.shape = Some(Box::new(ShapeSt { shp_depth, group: Some(Box::new(group)), ..Default::default() }));
    }

    /// A word that starts a group in the description of a shape or group: true when it starts a
    /// member (`\shp`, `\shpgrp`) of the group being read, or the member's own description.
    pub(super) fn member_word(&mut self, w: &str) -> bool {
        let depth = self.depth();
        let Some(s) = self.shape.as_deref_mut() else { return false };
        if w == "shpinst" && s.inst_depth.is_none() && depth == s.shp_depth + 1 {
            s.inst_depth = Some(depth);
            return true;
        }
        let Some(g) = s.group.as_deref_mut().filter(|_| matches!(w, "shp" | "shpgrp")) else { return false };
        if self.groups.len() >= MAX_NESTED || g.members.len() >= MAX_MEMBERS {
            g.partial = true;
            return false;
        }
        let group = (w == "shpgrp").then(Box::default);
        let member = Box::new(ShapeSt { shp_depth: depth, group, ..Default::default() });
        self.groups.extend(self.shape.replace(member).map(|s| *s));
        true
    }

    /// The `\shpinst` of a group closed.
    pub(super) fn finish_group(&mut self, mut g: Box<GroupSt>) {
        // A group says where it is and how text goes round it as a rectangle does.
        if let Some(s) = self.shape.as_deref_mut() {
            s.props.shape_type = Some(1);
        }
        self.finish_shape();
        let Some(Inline::Shape { w, h, float, .. }) = self.para.inlines.pop() else { return };
        let Some(s) = self.shape.as_deref_mut() else { return };
        g.partial |= g.extent().is_none();
        if !self.groups.is_empty() {
            // Placed with the group it is in.
            g.float = float;
            s.group = Some(g);
            return;
        }
        self.para_has = g.after_text;
        let partial = g.partial;
        let in_line = float.as_deref().is_none_or(|f| f.wrap == Wrap::Inline);
        let empty = g.members.is_empty();
        let members = g.placed(f64::from(w), f64::from(h));
        let group = Inline::Group { w, h, float, members, link: None };
        if !partial {
            self.para.inlines.push(group);
            self.para_has = true;
            return;
        }
        s.read = false;
        // Word writes a picture of the whole after a group in line.
        if !in_line && !empty {
            let waiting = Some((group, [self.body.len(), self.cell.len(), self.para.inlines.len()]));
            s.group = Some(Box::new(GroupSt { waiting, ..Default::default() }));
        }
    }

    /// The outermost group closed: when it waited for a copy and there is none, it goes in the
    /// paragraph.
    pub(super) fn end_waiting_group(&mut self) {
        let waiting = self.shape.as_deref_mut().and_then(|s| s.group.as_deref_mut()).and_then(|g| g.waiting.take());
        if let Some((group, before)) = waiting
            && before == [self.body.len(), self.cell.len(), self.para.inlines.len()]
        {
            self.para.inlines.push(group);
            self.para_has = true;
        }
    }

    /// A shape or group closed: true when it was a member, which goes to the group it is in.
    /// That one is read on.
    pub(super) fn end_member(&mut self) -> bool {
        let Some(mut parent) = self.groups.pop() else { return false };
        if let Some((mut s, g)) = self.shape.take().zip(parent.group.as_deref_mut()) {
            let what = match s.group.take() {
                Some(own) => {
                    g.partial |= own.partial;
                    Some(What::Group(own))
                }
                None if s.read => self.para.inlines.pop().map(|i| What::One(Box::new(i))),
                None => None,
            };
            match what {
                Some(what) => g.members.push(Member { rect: s.rect, what }),
                None => g.partial = true,
            }
        }
        self.shape = Some(Box::new(parent));
        true
    }
}
