//! Characters of a document's text that pdfLaTeX has no definition for. It stops at the first one,
//! so the exported preamble defines those the document uses, and the text keeps the characters.

use craft_math::latex_text::linear_to_latex;
use std::collections::BTreeSet;

const SUPERSCRIPTS: &str = "⁰0⁴4⁵5⁶6⁷7⁸8⁹9⁺+⁻-⁼=⁽(⁾)ⁿnⁱi";
const SUBSCRIPTS: &str = "₀0₁1₂2₃3₄4₅5₆6₇7₈8₉9₊+₋-₌=₍(₎)ₐaₑeₒoₓxₕhₖkₗlₘmₙnₚpₛsₜt";
const FRACTIONS: &str = "⅓13⅔23⅕15⅖25⅗35⅘45⅙16⅚56⅐17⅛18⅜38⅝58⅞78⅑19↉03";
/// Greek letters that look like Latin ones, for which LaTeX has no command.
const LOOKALIKES: &str = "ΑAΒBΕEΖZΗHΙIΚKΜMΝNΟOΡPΤTΧXοo";
const ROMAN: [&str; 16] = ["I", "II", "III", "IV", "V", "VI", "VII", "VIII", "IX", "X", "XI", "XII", "L", "C", "D", "M"];

/// Signs written with a math command of `amssymb` or LaTeX itself.
const SIGNS: &[(&str, &str)] = &[
    ("ℂ", "\\mathbb{C}"),
    ("ℕ", "\\mathbb{N}"),
    ("ℚ", "\\mathbb{Q}"),
    ("ℝ", "\\mathbb{R}"),
    ("ℤ", "\\mathbb{Z}"),
    ("−", "-"),
    ("′", "'"),
    ("″", "''"),
    ("‴", "'''"),
    ("‣►▶▸⮚", "\\blacktriangleright"),
    ("▷▹▻", "\\triangleright"),
    ("◄◀◂", "\\blacktriangleleft"),
    ("◁◃◅", "\\triangleleft"),
    ("▲▴", "\\blacktriangle"),
    ("△▵", "\\triangle"),
    ("▼▾", "\\blacktriangledown"),
    ("▽▿", "\\triangledown"),
    ("■▪◼◾", "\\blacksquare"),
    ("□▢▫◻◽☐❏❐❑❒", "\\square"),
    ("☒🗵🗷", "\\boxtimes"),
    ("✓✔🗸", "\\checkmark"),
    ("✕✖✗✘🗴🗶", "\\times"),
    ("●⚫", "\\bullet"),
    ("○⚪", "\\bigcirc"),
    ("◆❖⧫", "\\blacklozenge"),
    ("◇◊", "\\lozenge"),
    ("★", "\\bigstar"),
    ("☆", "\\star"),
    ("♠", "\\spadesuit"),
    ("♡♥", "\\heartsuit"),
    ("♢♦", "\\diamondsuit"),
    ("♣", "\\clubsuit"),
    ("♭", "\\flat"),
    ("♮", "\\natural"),
    ("♯", "\\sharp"),
    ("➔➙➛➜➝➞➟➠➡➢➣➤🡪", "\\rightarrow"),
    ("🡨", "\\leftarrow"),
    ("🡩", "\\uparrow"),
    ("🡫", "\\downarrow"),
    ("⇑", "\\Uparrow"),
    ("⇓", "\\Downarrow"),
    ("⊄", "\\not\\subset"),
    ("∴", "\\therefore"),
    ("℘", "\\wp"),
    ("☺", "\\ddot\\smile"),
    ("☹", "\\ddot\\frown"),
];

/// The LaTeX that shows `c`, for a character pdfLaTeX doesn't know.
fn definition(c: char) -> Option<String> {
    let after = |table: &str, n: usize| {
        let mut chars = table.chars();
        chars.by_ref().find(|k| *k == c)?;
        Some(chars.take(n).collect::<String>())
    };
    let nth = |first: char| (c as usize).saturating_sub(first as usize);
    let text = match c {
        // LaTeX knows these.
        '\0'..='\u{FF}' | '…' | '•' | '←'..='↓' | '⟨' | '⟩' => return None,
        '\u{2000}' | '\u{2002}' => "\\enskip",
        '\u{2001}' | '\u{2003}' => "\\quad",
        '\u{2004}' => "\\hspace{.333em}",
        '\u{2005}' => "\\hspace{.25em}",
        '\u{2006}' | '\u{2009}' | '\u{205F}' => "\\hspace{.167em}",
        '\u{2007}' => "\\hphantom{0}",
        '\u{2008}' => "\\hphantom{.}",
        '\u{200A}' => "\\hspace{.08em}",
        '\u{200B}' => "\\hspace{0pt}",
        '\u{202F}' => "\\,",
        // Joiners and marks of the text's direction show nothing.
        '\u{200D}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{2064}' | '\u{2066}'..='\u{2069}' => "",
        '․' => ".",
        '‥' => "..",
        '‧' => "\\textperiodcentered",
        '‼' => "!!",
        '⁇' => "??",
        '⁈' => "?!",
        '⁉' => "!?",
        '⁃' => "-",
        '∕' => "/",
        '∶' => ":",
        '\u{212A}' => "K",
        '\u{212B}' => "\\AA",
        '☑' | '🗹' => "\\ensuremath{\\rlap{$\\checkmark$}\\square}",
        'Ⅰ'..='Ⅿ' => ROMAN.get(nth('Ⅰ'))?,
        'ⅰ'..='ⅿ' => return Some(ROMAN.get(nth('ⅰ'))?.to_lowercase()),
        '①'..='⑳' => return Some(format!("\\textcircled{{\\tiny {}}}", nth('①') + 1)),
        'Ⓐ'..='Ⓩ' => return Some(format!("\\textcircled{{\\tiny {}}}", char::from(b'A' + nth('Ⓐ') as u8))),
        'ⓐ'..='ⓩ' => return Some(format!("\\textcircled{{\\tiny {}}}", char::from(b'a' + nth('ⓐ') as u8))),
        _ => {
            if let Some(s) = after(LOOKALIKES, 1) {
                return Some(s);
            }
            if let Some(s) = after(SUPERSCRIPTS, 1) {
                return Some(format!("\\textsuperscript{{{s}}}"));
            }
            if let Some(s) = after(SUBSCRIPTS, 1) {
                return Some(format!("\\textsubscript{{{s}}}"));
            }
            if let Some(f) = after(FRACTIONS, 2) {
                let (over, under) = f.split_at(1);
                return Some(format!("\\ensuremath{{\\frac{{{over}}}{{{under}}}}}"));
            }
            let sign = match SIGNS.iter().find(|(chars, _)| chars.contains(c)) {
                Some((_, sign)) => sign.to_string(),
                None => Some(linear_to_latex(&c.to_string())).filter(|s| s.starts_with('\\') && s.is_ascii())?,
            };
            return Some(format!("\\ensuremath{{{}}}", sign.trim()));
        }
    };
    Some(text.to_string())
}

/// Preamble lines that define the characters of `texts` pdfLaTeX doesn't know, for those that have
/// something to show them with. XeLaTeX and LuaLaTeX take a character from the font and have no
/// such command, so they skip the lines.
pub(super) fn declarations(texts: &[&str]) -> String {
    let used: BTreeSet<char> = texts.iter().flat_map(|t| t.chars()).filter(|c| !c.is_ascii()).collect();
    let lines: String =
        used.iter().filter_map(|c| Some(format!("\\DeclareUnicodeCharacter{{{:04X}}}{{{}}}\n", *c as u32, definition(*c)?))).collect();
    if lines.is_empty() { lines } else { format!("\\ifdefined\\DeclareUnicodeCharacter\n{lines}\\fi\n") }
}
