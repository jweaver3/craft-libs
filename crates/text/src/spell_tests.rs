//! The spelling engine on small word lists and the bundled dictionary.

use crate::spell::Dictionary;
use craft_ui::testing::trial;

// "teh" suggests "the" first (a transposition), and nearer words come before more common ones.
#[trial]
fn suggestions_rank_by_distance_then_frequency() {
    let d = Dictionary::english();
    assert_eq!(d.suggest("teh", 3)[0], "the");
    assert!(d.suggest("recieve", 5).contains(&"receive".to_string()));
    assert_eq!(d.suggest("Wrold", 1), vec!["World".to_string()]);
    assert_eq!(d.suggest("brwon", 1), vec!["brown".to_string()]);
    assert!(d.suggest("HELO", 5)[0].chars().all(char::is_uppercase));
    // Among equal distances the lowest SCOWL level wins; a nearer word beats a more common one.
    let d = Dictionary::from_list("#10\ncart\n#50\ncare\ncarp\n");
    assert_eq!(d.suggest("carx", 3), vec!["cart", "care", "carp"]);
    let d = Dictionary::from_list("#10\nabcdef\n#50\nabcxyz\n");
    assert_eq!(d.suggest("abcxyf", 2), vec!["abcxyz", "abcdef"]);
}

/// A misspelled possessive is corrected as one: "goverment's" was offered only "governments".
#[trial]
fn suggestions_keep_a_possessive() {
    let d = Dictionary::english();
    for (word, first) in
        [("goverment's", "government's"), ("freind’s", "friend's"), ("Freind's", "Friend's"), ("FREIND'S", "FRIEND'S"), ("teh's", "the's")]
    {
        let suggestions = d.suggest(word, 5);
        assert_eq!(suggestions.first().map(String::as_str), Some(first), "{word}: {suggestions:?}");
        assert!(suggestions.iter().all(|s| s.matches('\'').count() == 1), "one possessive each, {word}: {suggestions:?}");
    }
    let plurals = d.suggest("freind's", 5);
    assert!(plurals.contains(&"friends'".to_owned()), "a plural takes only the apostrophe: {plurals:?}");
    // No word near "xq": the whole of it is tried.
    assert_eq!(Dictionary::from_list("xqxs").suggest("xq's", 5), ["xqxs"]);
}

// A word added with a curly apostrophe is accepted when the text uses either apostrophe, is stored
// straight, and is found again by the curly spelling for removal.
