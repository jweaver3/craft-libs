//! Automatic paragraph spacing (Word's HTML-style space before and after, as its Normal (Web)
//! style has): ODF only has lengths, so a document is saved with the lengths it amounts to.

use std::borrow::Cow;
use std::sync::Arc;

use craft_wordmodel::props::ParaProps;
use craft_wordmodel::resolve::ResolvedPara;
use craft_wordmodel::styles::{StyleKind, StyleSheet};
use craft_wordmodel::table::Table;
use craft_wordmodel::walk::each_para;
use craft_wordmodel::{Block, Blocks, Document, Paragraph};

/// `doc` with the space its automatic spacing amounts to stated in points, in its styles and in
/// its paragraphs: none at the top of the document, a header, a note or a text box, at either end
/// of a table cell and between the items of a list.
pub(super) fn stated(doc: &Document) -> Cow<'_, Document> {
    let auto = |p: &ParaProps| p.space_before_auto.is_some() || p.space_after_auto.is_some();
    let styled = auto(&doc.styles.default_para) || doc.styles.styles.iter().any(|s| auto(&s.para));
    let mut found = styled;
    let stories = || std::iter::once(&doc.body).chain(doc.parts.values().map(|p| &p.blocks));
    if !found {
        stories().flatten().for_each(|b| each_para(b, 0, &mut |p| found |= auto(&p.props)));
    }
    if !found {
        return Cow::Borrowed(doc);
    }
    let sheet = &doc.styles;
    let mut out = doc.clone();
    for blocks in std::iter::once(&mut out.body).chain(out.parts.values_mut().map(|p| &mut p.blocks)) {
        state_in(blocks, sheet, Place { top: true, bottom: false });
    }
    if styled {
        let styles = Arc::make_mut(&mut out.styles);
        let props = sheet.resolve_para(&ParaProps { style: None, ..sheet.default_para.clone() });
        state(&mut styles.default_para, &props, Place { top: false, bottom: false });
        for s in &mut styles.styles {
            let props = sheet.resolve_para(&match s.kind {
                StyleKind::Paragraph => ParaProps { style: Some(s.id.clone()), ..Default::default() },
                // A table style's formatting is not in a paragraph style's chain.
                _ => ParaProps { style: None, ..s.para.clone() },
            });
            state(&mut s.para, &props, Place { top: false, bottom: false });
        }
    }
    Cow::Owned(out)
}

/// The sides on which a paragraph has no automatic space, because of what is there.
#[derive(Clone, Copy)]
struct Place {
    top: bool,
    bottom: bool,
}

/// States the spacing that `own`, resolved as `all`, sets itself or has none of at `place`.
fn state(own: &mut ParaProps, all: &ResolvedPara, place: Place) {
    if all.before_auto && place.top {
        own.space_before = Some(0.0);
    } else if own.space_before.is_some() || own.space_before_auto.is_some() {
        own.space_before = Some(all.space_before);
    }
    if all.after_auto && place.bottom {
        own.space_after = Some(0.0);
    } else if own.space_after.is_some() || own.space_after_auto.is_some() {
        own.space_after = Some(all.space_after);
    }
    (own.space_before_auto, own.space_after_auto) = (None, None);
}

/// [`state`] for the paragraphs in `blocks`, whose first and last ones are at `ends`, however
/// deep its tables nest. Blocks without automatic spacing stay shared with the document.
fn state_in(blocks: &mut Blocks, sheet: &StyleSheet, ends: Place) {
    let concerned = |p: &Paragraph| {
        let all = sheet.resolve_para(&p.props);
        all.before_auto || all.after_auto || p.props.space_before_auto.is_some() || p.props.space_after_auto.is_some()
    };
    let mut todo = vec![(blocks, ends)];
    let list = |b: &Block| b.as_para().and_then(|p| sheet.resolve_para(&p.props).numbering).map(|n| n.num);
    while let Some((blocks, ends)) = todo.pop() {
        let lists: Vec<Option<u32>> = blocks.iter().map(|b| list(b)).collect();
        let last = lists.len().saturating_sub(1);
        // Whether the blocks `i` and `j` are items of one list.
        let one_list = |i: usize, j: Option<usize>| lists[i].is_some() && j.and_then(|j| *lists.get(j)?) == lists[i];
        for (i, b) in blocks.iter_mut().enumerate() {
            let place =
                Place { top: (ends.top && i == 0) || one_list(i, i.checked_sub(1)), bottom: (ends.bottom && i == last) || one_list(i, Some(i + 1)) };
            let mut any = false;
            each_para(b, 0, &mut |p| any |= concerned(p));
            if !any {
                continue;
            }
            match Arc::make_mut(b) {
                Block::Para(p) => {
                    let all = sheet.resolve_para(&p.props);
                    state(&mut p.props, &all, place);
                }
                Block::Table(t) => todo.extend(cells(t).map(|c| (c, Place { top: true, bottom: true }))),
            }
        }
    }
}

fn cells(t: &mut Table) -> impl Iterator<Item = &mut Blocks> {
    t.rows.iter_mut().flat_map(|r| r.cells.iter_mut()).map(|c| &mut c.blocks)
}
