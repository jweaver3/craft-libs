//! The LaTeX for characters whose name in the linear format isn't a LaTeX command (`\Alpha`,
//! `\degree`, `\thinsp`), and the relations LaTeX negates with `\not`.

/// Characters, and how LaTeX with amsmath and amssymb writes them.
const SPELLINGS: &[(char, &str)] = &[
    // LaTeX has no commands for the Greek letters that look like Latin ones.
    ('ο', "o"),
    ('Α', "\\mathrm{A}"),
    ('Β', "\\mathrm{B}"),
    ('Ε', "\\mathrm{E}"),
    ('Ζ', "\\mathrm{Z}"),
    ('Η', "\\mathrm{H}"),
    ('Ι', "\\mathrm{I}"),
    ('Κ', "\\mathrm{K}"),
    ('Μ', "\\mathrm{M}"),
    ('Ν', "\\mathrm{N}"),
    ('Ο', "\\mathrm{O}"),
    ('Ρ', "\\mathrm{P}"),
    ('Τ', "\\mathrm{T}"),
    ('Χ', "\\mathrm{X}"),
    ('ⅅ', "D"),
    ('ⅆ', "d"),
    ('ⅇ', "e"),
    ('ⅈ', "i"),
    ('ⅉ', "j"),
    // (The angstrom sign and the letter.)
    ('\u{212B}', "\\mathring{A}"),
    ('\u{C5}', "\\mathring{A}"),
    ('∆', "\\Delta "),
    ('°', "{}^{\\circ }"),
    ('″', "\\prime \\prime "),
    ('‴', "\\prime \\prime \\prime "),
    ('≔', ":="),
    ('≝', "\\overset{\\mathrm{def}}{=}"),
    ('∕', "/"),
    ('⁄', "/"),
    ('∎', "\\blacksquare "),
    // Spaces, the narrowest ones as the narrowest that LaTeX has.
    ('\u{2002}', "\\enspace "),
    ('\u{2005}', "\\;"),
    ('\u{205F}', "\\:"),
    ('\u{2006}', "\\,"),
    ('\u{2009}', "\\,"),
    ('\u{200A}', "\\,"),
    ('\u{200B}', ""),
];

/// Relations, and what they are when negated.
const NEGATED: &[(char, char)] = &[
    ('=', '≠'),
    ('≡', '≢'),
    ('≈', '≉'),
    ('≃', '≄'),
    ('≅', '≇'),
    ('∼', '≁'),
    ('<', '≮'),
    ('>', '≯'),
    ('≤', '≰'),
    ('≥', '≱'),
    ('∈', '∉'),
    ('∋', '∌'),
    ('⊂', '⊄'),
    ('⊃', '⊅'),
    ('⊆', '⊈'),
    ('⊇', '⊉'),
    ('∣', '∤'),
    ('∥', '∦'),
    ('∃', '∄'),
];

/// A function's name as LaTeX has it: the command of that name, if there is one.
pub(super) fn function(name: &str) -> String {
    if matches!(name, "arccot" | "arccsc" | "arcsec" | "csch" | "sech" | "mod") { format!("\\operatorname{{{name}}}") } else { format!("\\{name} ") }
}

/// What LaTeX has for `c`, where that isn't its name in the linear format.
pub(crate) fn spelling(c: char) -> Option<&'static str> {
    SPELLINGS.iter().find(|(s, _)| *s == c).map(|(_, tex)| *tex)
}

/// The relation that `c` negates, for those LaTeX has no command of their own for.
pub(super) fn not_of(c: char) -> Option<char> {
    if !matches!(c, '≢' | '≉' | '≄' | '∌' | '⊄' | '⊅') {
        return None;
    }
    NEGATED.iter().find(|(_, not)| *not == c).map(|(relation, _)| *relation)
}

/// `relation` negated, as `\not` before it does.
pub(super) fn negated(relation: char) -> Option<char> {
    NEGATED.iter().find(|(r, _)| *r == relation).map(|(_, not)| *not)
}

#[cfg(test)]
mod tests {
    use crate::latex_text::linear_to_latex;
    use crate::math_latex::{parse_latex, parse_latex_checked, to_latex};
    use crate::math_linear::FUNCTION_NAMES;
    use crate::math_symbols::SYMBOLS;

    /// What is read from LaTeX is written with the same commands.
    #[test]
    fn latex_comes_back_as_it_was() {
        for tex in [r"a\,b\:c\;d\enspace e", r"\mathring{A}", r"a\not\equiv b", r"a\not\subset b", r"\operatorname{sech}{x}"] {
            assert_eq!(to_latex(&parse_latex(tex)), tex);
        }
        // `\not` with a relation is the relation LaTeX has a name for, with anything else it isn't known.
        assert_eq!(parse_latex(r"a\not=b"), parse_latex(r"a\ne b"));
        assert_eq!(parse_latex(r"a\not\in b"), parse_latex(r"a\notin b"));
        assert!(parse_latex_checked(r"\not x").is_err());
    }

    /// A character is not written as a command of the linear format that LaTeX has no such command for.
    #[test]
    fn characters_are_written_with_commands_of_latex() {
        // Through the equation tree, and as text.
        let written = |text: &str| [to_latex(&crate::math_linear::parse(text)), linear_to_latex(text)];
        for (_, c) in SYMBOLS.iter().filter(|(_, c)| c.is_alphabetic()) {
            for tex in written(&c.to_string()) {
                for name in ["Alpha", "Beta", "Chi", "Omicron", "omicron", "dd", "ee", "Angstrom"] {
                    assert!(!tex.contains(&format!("\\{name} ")), "{c}: {tex}");
                }
            }
        }
        for text in ["90°", "x^°", "x_Α", "x″", "a≝b", "a\u{2009}b", "a−b", "∆x", "1∕2"] {
            for tex in written(text) {
                assert!(tex.is_ascii(), "{text}: {tex}");
                assert!(parse_latex_checked(&tex).is_ok(), "{text}: {tex}");
            }
        }
        for name in FUNCTION_NAMES {
            let tree = crate::math_linear::parse(&format!("{name}\u{2061}x"));
            assert_eq!(parse_latex(&to_latex(&tree)), tree, "{name}");
        }
    }
}
