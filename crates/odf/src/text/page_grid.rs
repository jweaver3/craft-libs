//! The grid that text of East Asian documents is set on: Word's document grid (`w:docGrid`),
//! ODF's layout grid (ODF 1.3, the `style:layout-grid-*` attributes of a page layout).

use craft_wordmodel::SectionProps;
use craft_wordmodel::section::{DocGrid, DocGridType, MAX_GRID_PITCH, MIN_GRID_PITCH};

use super::writer::pt;
use super::xml::{Attrs, get, length};

/// The default page layout of a document with a grid: its cells take their width from
/// `style:layout-grid-base-width`. Only the default page layout can say so; without it they are
/// as wide as they are high.
pub(super) const STANDARD_MODE: &str =
    "<style:default-page-layout><style:page-layout-properties style:layout-grid-standard-mode=\"true\"/></style:default-page-layout>";

/// The grid of `sec` as attributes of its page layout, nothing when it has none; `font_size` is
/// that of the Normal style.
pub(super) fn attrs(sec: &SectionProps, font_size: f32) -> String {
    let Some(line) = sec.grid_line_pitch() else { return String::new() };
    let mode = match sec.grid_char_pitch(font_size) {
        Some(char) => {
            let snap = sec.doc_grid.is_some_and(|g| g.kind == DocGridType::SnapToChars);
            format!("both\" style:layout-grid-base-width=\"{}\" style:layout-grid-snap-to=\"{snap}", pt(char))
        }
        None => "line".into(),
    };
    // LibreOffice centres the grid's lines on the page, so it needs their number.
    format!(
        " style:layout-grid-mode=\"{mode}\" style:layout-grid-base-height=\"{}\" style:layout-grid-ruby-height=\"0pt\" style:layout-grid-lines=\"{}\"",
        pt(line),
        sec.grid_lines_per_page()
    )
}

/// The grid a page layout's properties `a` state, if any. `standard`: the default page layout
/// states the standard mode (see [`STANDARD_MODE`]).
pub(super) fn read(a: &Attrs, standard: bool, font_size: f32) -> Option<DocGrid> {
    let len = |k: &str| get(a, k).and_then(length).filter(|v| v.is_finite() && *v >= 0.0);
    let chars = match get(a, "style:layout-grid-mode").map(str::trim) {
        Some("line") => false,
        Some("both") => true,
        _ => return None,
    };
    let height = len("style:layout-grid-base-height").filter(|h| *h >= MIN_GRID_PITCH)?;
    let line_pitch = (height + len("style:layout-grid-ruby-height").unwrap_or(0.0)).min(MAX_GRID_PITCH);
    if !chars {
        return Some(DocGrid { kind: DocGridType::Lines, line_pitch, ..Default::default() });
    }
    let width = len("style:layout-grid-base-width").filter(|w| standard && *w >= MIN_GRID_PITCH).unwrap_or(height);
    let snap = get(a, "style:layout-grid-snap-to").is_none_or(|s| s.trim() != "false");
    let kind = if snap { DocGridType::SnapToChars } else { DocGridType::LinesAndChars };
    Some(DocGrid { kind, line_pitch, char_space: DocGrid::char_space_for(width, font_size) })
}

/// Whether the default page layout's properties `a` state the standard mode.
pub(super) fn is_standard(a: &Attrs) -> bool {
    get(a, "style:layout-grid-standard-mode").is_some_and(|v| v.trim() == "true")
}

/// Whether lines are set on the page's grid (`style:snap-to-layout-grid`), if `a` says.
pub(super) fn snap(a: &Attrs) -> Option<bool> {
    get(a, "style:snap-to-layout-grid").map(|v| v.trim() == "true")
}
