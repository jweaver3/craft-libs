//! Find patterns, replacements and the matches across pages.
// Unwrapping, expecting and panicking on failure is fine in tests, unlike in shipped code.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use crate::find::{FindError, FindOptions, FindPattern, PARAGRAPH_MARK};
use craft_ui::testing::trial;

fn span(start: usize, end: usize) -> std::ops::Range<usize> {
    start..end
}

#[expect(clippy::unwrap_used, reason = "a test pattern that does not compile fails the test")]
fn compile(query: &str, options: FindOptions) -> FindPattern {
    let compiled = FindPattern::compile(query, &options);
    assert!(compiled.is_ok(), "{query:?} does not compile: {compiled:?}");
    compiled.ok().unwrap()
}

// ^p matches a paragraph mark and makes the pattern span paragraphs; <(c?t)> with wildcards finds "cat" and "cut" as whole words; an unclosed [ is a Wildcards error.
#[trial]
fn word_codes_and_wildcards_compile() {
    let paragraph = compile("a^pb", FindOptions::default());
    assert!(paragraph.spans_paragraphs());
    assert_eq!(paragraph.find_all(&format!("xa{PARAGRAPH_MARK}b"), 10), [span(1, 4)]);

    let wild = FindOptions { wildcards: true, ..Default::default() };
    let pattern = compile("<(c?t)>", wild);
    assert_eq!(pattern.find_all("cat cut cart concat", 10), [0..3, 4..7]);

    assert!(matches!(FindPattern::compile("a[b", &wild), Err(FindError::Wildcards(_))));
    assert!(matches!(FindPattern::compile("(", &FindOptions { regex: true, ..Default::default() }), Err(FindError::Regex(_))));
    assert_eq!(FindPattern::compile(&"a".repeat(2000), &FindOptions::default()).unwrap_err(), FindError::TooLong);
}

// An expression that can match a paragraph or section mark spans paragraphs, however it spells the mark (#6987).
#[trial]
fn an_expression_spans_paragraphs_when_it_can_match_a_mark() {
    let regex = FindOptions { regex: true, ..Default::default() };
    for query in [r"a\rb", r"\s", r"\x{1D}", "a\rb", r"\x0D", r"\u000D", r"[\x0D]", r"a[^b]c", r"\W", r"\D", r"\S", r"(?s).", r"\p{Cc}", "a.c"] {
        assert!(compile(query, regex).spans_paragraphs(), "{query:?}");
    }
    for query in ["abc", r"\w+", r"[a-z]", r"\d", r"\bword\b", r"\r{0}"] {
        assert!(!compile(query, regex).spans_paragraphs(), "{query:?}");
    }
    assert_eq!(compile(r"a[^b]c", regex).find_all(&format!("xa{PARAGRAPH_MARK}c"), 10), [span(1, 4)]);
}

// A page with more matches than the limit keeps `limit` of them and says so; setting the page again
// without the signal clears it.

// A pattern lists its named groups with their numbers; the lookup resolves `${name}` in a replacement.

/// Codes and a `\]` between a wildcard's brackets mean there what they mean outside: `[!^13]@`
/// (the rest of a paragraph) and `[ ^s^t]{1,}` (a run of spaces of any kind) looked for the
/// letters of the code.
#[trial]
fn codes_and_escaped_brackets_work_in_a_wildcard_class() {
    let wild = FindOptions { wildcards: true, ..Default::default() };
    let found = |query: &str, text: &str| -> Vec<String> {
        let chars: Vec<char> = text.chars().collect();
        compile(query, wild).find_all(text, 100).into_iter().map(|r| chars[r].iter().collect()).collect()
    };
    for (query, text, expected) in [
        ("[ ^s^t]{1,}", "a \u{A0}\tb st", &[" \u{A0}\t", " "][..]),
        ("[!^13]@^13", "Item 13\rTwo\r", &["Item 13\r", "Two\r"]),
        ("[!^1-^127]", "naïve 1-7\t—", &["ï", "—"]),
        ("[^0145-^0148]", "“a” 'b'", &["“", "”"]),
        (r"\[[!\]]@\]", "see [1] and [23]", &["[1]", "[23]"]),
        (r"[\[\]]", r"[a\]", &["[", "]"]),
        // As before: a backslash alone, a caret before no code, and a dash at the end.
        (r"[ab\]", r"a\]", &["a", r"\"]),
        ("[^,]", "^,t", &["^", ","]),
        ("[a-]", "b-a", &["-", "a"]),
    ] {
        assert_eq!(found(query, text), expected, "{query}");
    }
    // Only a class that can match a paragraph mark is searched for across paragraphs.
    for (query, spans) in [("[^13^l]", true), ("[^1-^31]", true), ("[^t^l]", false), ("[!^t]", false)] {
        assert_eq!(compile(query, wild).spans_paragraphs(), spans, "{query}");
    }
}
