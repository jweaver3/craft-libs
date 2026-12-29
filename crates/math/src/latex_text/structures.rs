//! Linear-format structures that the text conversion has no LaTeX for: a function's argument, limits,
//! braces, boxes, bars. Equations from Word and ODT documents have them. They are written through
//! the equation tree, and read back here.

use super::{MATH_FUNCTIONS, MTok, math_arg};

/// `linear` as LaTeX by its equation tree, when it has one of these structures.
pub(super) fn write(linear: &str) -> Option<String> {
    // (LaTeX-style commands in the text are what the text conversion is for.)
    if linear.contains('\\') || !has_structure(linear) {
        return None;
    }
    let plain: String = linear.chars().filter(|c| !c.is_control()).collect();
    let mut o = String::new();
    for c in crate::math_latex::to_latex(&crate::math_linear::parse(&plain)).trim().chars() {
        // Never `^^` (see `linear_to_latex_at`).
        if c == '^' && o.ends_with('^') {
            o.push_str("{}");
        }
        o.push(c);
    }
    Some(o)
}

fn has_structure(linear: &str) -> bool {
    let mut chars = linear.chars().peekable();
    while let Some(c) = chars.next() {
        let found = match c {
            // `sin⁡x`, limits, a binomial, `(a│b)`.
            '\u{2061}' | '┬' | '┴' | '¦' | '│' => true,
            // Braces and brackets over and under, a frame, a phantom, bars over and under.
            '⏞' | '⏟' | '⏜' | '⏝' | '⎴' | '⎵' | '▭' | '⟡' | '¯' | '▁' | '∛' | '∜' => true,
            '√' => chars.peek().is_some_and(|c| c.is_alphanumeric()),
            '□' => chars.peek() == Some(&'('),
            _ => false,
        };
        if found {
            return true;
        }
    }
    false
}

/// The structure that `\\name`, just read, starts, in the linear format; `None`, with nothing more
/// read, when it is none of them.
pub(super) fn read(name: &str, t: &[MTok], pos: &mut usize, depth: usize) -> Option<String> {
    let group = |pos: &mut usize| math_arg(t, pos, depth).trim().to_string();
    Some(match name {
        "underline" => format!("▁({})", group(pos)),
        "boxed" => format!("▭({})", group(pos)),
        "phantom" => format!("⟡({})", group(pos)),
        "overset" | "underset" => {
            let (label, base) = (group(pos), group(pos));
            format!("({base}){}({label})", if name == "overset" { '┴' } else { '┬' })
        }
        "overbrace" | "underbrace" => {
            let (brace, script, limit) = if name == "overbrace" { ('⏞', '^', '┴') } else { ('⏟', '_', '┬') };
            let base = format!("{brace}({})", group(pos));
            match after_spaces(t, *pos) {
                Some((at, MTok::Char(c))) if *c == script => {
                    *pos = at + 1;
                    format!("({base}){limit}({})", group(pos))
                }
                _ => base,
            }
        }
        "middle" => {
            let (at, _) = after_spaces(t, *pos).filter(|(_, tok)| **tok == MTok::Char('|'))?;
            *pos = at + 1;
            "│".to_string()
        }
        // The linear format takes `lim_(x→0)` for the function with its limit, and `lim _(x→0)` not.
        name if MATH_FUNCTIONS.contains(&name) => {
            let mut o = name.to_string();
            while let Some((at, MTok::Char(c @ ('_' | '^')))) = after_spaces(t, *pos) {
                *pos = at + 1;
                o.push_str(&format!("{c}({})", group(pos)));
            }
            if o == name {
                return None;
            }
            o
        }
        _ => return None,
    })
}

/// The first token from `pos` on that isn't a space, and its index.
fn after_spaces(t: &[MTok], pos: usize) -> Option<(usize, &MTok)> {
    let at = pos + t.get(pos..)?.iter().position(|tok| *tok != MTok::Char(' '))?;
    Some((at, t.get(at)?))
}

#[cfg(test)]
mod tests {
    use crate::latex_text::{latex_to_linear, linear_to_latex};
    use crate::math::to_linear;
    use crate::{math_latex, math_linear};

    /// Equations as a Word document has them are written with LaTeX commands, and read back the same.
    #[test]
    fn structures_of_word_equations_survive() {
        for tex in [
            r"\sin x",
            r"\lim_{x\to 0} f",
            r"\max_{i} a",
            r"\sqrt{2}",
            r"\binom{n}{k}",
            r"\overline{AB}+c",
            r"\underline{x+y}z",
            r"\overbrace{a+b}^{n}+1",
            r"\underbrace{a+b}_{n+1}",
            r"\underbrace{ab}+1",
            r"\boxed{E=mc}",
            r"\phantom{xy}+z",
            r"\overset{!}{=}",
            r"\underset{i<j}{X}",
            r"\left(a\middle|b\right)",
        ] {
            let word = to_linear(&math_latex::parse_latex(tex));
            let out = linear_to_latex(&word);
            // The linear format's signs stop pdfLaTeX.
            assert!(out.is_ascii(), "{word}: {out}");
            let back = latex_to_linear(&out);
            assert_eq!(math_linear::parse(&back), math_linear::parse(&word), "{word}: {out}: {back}");
            assert!(linear_to_latex(&back).is_ascii(), "{word}: {back}, saved again");
        }
        // Text around these is text: no commands, no `^^`, and no character that ends the equation.
        for linear in ["▭(a^^5cinput)", "⏞(^^^^5c)┴(^^x)", "sin⁡^^5cinput", "▭({$x$}%#&_)", "▭(\\input x)", "▭(a\n\nb)"] {
            let out = linear_to_latex(linear);
            assert!(!out.contains("^^") && !out.contains("\\input") && !out.contains('\n') && !out.contains(" $"), "{linear:?}: {out}");
        }
    }

    #[test]
    fn a_bar_is_over_what_it_is_over_in_the_source() {
        let tree = |tex: &str| math_linear::parse(&latex_to_linear(tex));
        assert_eq!(tree(r"\overline{AB}+c"), math_latex::parse_latex(r"\overline{AB}+c"));
        assert_eq!(tree(r"a+\overline{b}c"), math_latex::parse_latex(r"a+\overline{b}c"));
    }
}
