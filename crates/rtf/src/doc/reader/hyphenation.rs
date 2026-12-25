//! Automatic hyphenation, a setting of the whole document (`\hyphauto`, `\hyphhotz`, `\hyphcaps`,
//! `\hyphconsec`). A paragraph opts out of it with `\hyphpar0`.

use craft_wordmodel::Document;

/// The hyphenation words read from a file; what it leaves out stays as in a new document.
#[derive(Clone, Copy, Debug, Default)]
pub(in crate::doc) struct Hyphenation {
    auto: Option<bool>,
    /// Twips.
    zone: Option<i32>,
    caps: Option<bool>,
    limit: Option<i32>,
}

impl Hyphenation {
    /// Reads control word `w`: true for one of these.
    pub(in crate::doc) fn word(&mut self, w: &str, value: Option<i32>) -> bool {
        let on = Some(value != Some(0));
        match w {
            "hyphauto" => self.auto = on,
            "hyphcaps" => self.caps = on,
            "hyphhotz" => self.zone = value,
            "hyphconsec" => self.limit = value,
            _ => return false,
        }
        true
    }

    /// Sets what the file stated on `doc`.
    pub(in crate::doc) fn apply(self, doc: &mut Document) {
        let s = &mut doc.settings;
        s.auto_hyphenation = self.auto.unwrap_or(s.auto_hyphenation);
        s.hyphenate_caps = self.caps.unwrap_or(s.hyphenate_caps);
        // Word keeps the zone within its 22 inches of page, and the limit to 32767.
        s.hyphenation_zone = self.zone.filter(|z| *z > 0).map_or(s.hyphenation_zone, |z| z.min(31_680) as f32 / 20.0);
        s.consecutive_hyphen_limit = self.limit.map_or(s.consecutive_hyphen_limit, |n| n.clamp(0, 32_767) as u32);
    }
}

/// The document words for `doc`'s hyphenation; none for a document that isn't hyphenated.
pub(in crate::doc) fn words(doc: &Document) -> String {
    let s = &doc.settings;
    if !s.auto_hyphenation {
        return String::new();
    }
    let zone = if s.hyphenation_zone.is_finite() { (s.hyphenation_zone.clamp(0.0, 1584.0) * 20.0).round() as i32 } else { 0 };
    format!("\\hyphhotz{zone}\\hyphconsec{}\\hyphcaps{}\\hyphauto1\n", s.consecutive_hyphen_limit.min(32_767), u8::from(s.hyphenate_caps))
}
