//! The space above and below a paragraph.

use craft_wordmodel::props::ParaProps;

use super::{Kind, Para, Writer, model};

impl Writer {
    /// The spacing `p` states itself, and whether it leaves out the space between paragraphs of
    /// its style. LibreOffice takes a paragraph's `fo:margin-top`, `fo:margin-bottom` and
    /// `style:contextual-spacing` as one: when only some are there, the others are none, whatever
    /// the paragraph's style says (observed). So a paragraph with one of them has all of them,
    /// those it doesn't set itself as its style does.
    pub(super) fn margins(&self, p: &Para) -> (model::Spacing, Option<bool>) {
        let mut spacing = p.spacing;
        let contextual = p.extra.as_ref().and_then(|x| x.contextual_spacing);
        if spacing.before.is_none() && spacing.after.is_none() && contextual.is_none() {
            return (spacing, contextual);
        }
        let named = p.extra.as_ref().and_then(|x| x.style.clone());
        let style = named.unwrap_or_else(|| match (p.kind, self.note_parent) {
            (Kind::Normal, Some(note)) => format!("{note}Text"),
            (Kind::Heading(n), _) => format!("Heading{}", n.clamp(1, 6)),
            (Kind::Title, _) => "Title".into(),
            (Kind::Quote, _) => "Quote".into(),
            (Kind::Code, _) => model::CODE_STYLE.into(),
            (Kind::Normal | Kind::Rule, _) => "Normal".into(),
        });
        let under = self.sheet.resolve_para(&ParaProps { style: Some(style), ..Default::default() });
        spacing.before.get_or_insert(under.space_before);
        spacing.after.get_or_insert(under.space_after);
        (spacing, contextual.or(under.contextual_spacing.then_some(true)))
    }
}
