//! The levels of a list no item of it is at.

use craft_wordmodel::numbering::Numbering;
use craft_wordmodel::section::NumFormat;

use super::{ListOut, Writer, model};

impl Writer {
    /// `levels`, as the items of a stretch of list `id` give them, with the document's own
    /// definition where no item is at a level. An item below shows that level's number too
    /// ("A.1"), and the list may go on there later.
    pub(super) fn all_levels(&self, id: u32, mut levels: [ListOut; 9]) -> [ListOut; 9] {
        for (at, level) in (0..).zip(&mut levels).filter(|(_, l)| l.label.is_none()) {
            *level = defined(&self.numbering, id, at).unwrap_or(*level);
        }
        levels
    }
}

/// Level `at` of list `id` as the document defines it.
fn defined(numbering: &Numbering, id: u32, at: u8) -> Option<ListOut> {
    let level = numbering.level(id, at)?;
    let own_start = numbering.num(id)?.start_overrides.iter().find(|(l, _)| *l == at);
    Some(ListOut {
        ordered: !matches!(level.format, NumFormat::Bullet | NumFormat::None),
        label: Some(model::Label::of_level(level.format, &level.text).placed(level.indent, level.hanging, level.align)),
        start: own_start.map_or(level.start, |(_, start)| *start),
    })
}
