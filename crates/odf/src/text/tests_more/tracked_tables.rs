//! Tables inside a tracked deletion (ODF 1.3 §5.5.4: a deletion holds any text content).

use craft_wordmodel::{Block, Document};

use crate::text::import;
use crate::text::tests::{export_model, package};

/// The body with a deletion of `deleted` and `body`, `@` its change point.
fn doc(deleted: &str, body: &str) -> Document {
    let table = r#"<table:table table:name="T"><table:table-column table:number-columns-repeated="2"/><table:table-row><table:table-cell><text:p>one</text:p></table:table-cell><table:table-cell><text:p>two</text:p></table:table-cell></table:table-row></table:table>"#;
    let deleted = deleted.replace("<T/>", table);
    let body = body.replace('@', r#"<text:change text:change-id="d"/>"#);
    let content = format!(
        r#"<office:document-content xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0" xmlns:table="urn:oasis:names:tc:opendocument:xmlns:table:1.0" xmlns:dc="http://purl.org/dc/elements/1.1/"><office:body><office:text><text:tracked-changes><text:changed-region text:id="d"><text:deletion><office:change-info><dc:creator>Ann</dc:creator><dc:date>2024-03-02T11:30:00</dc:date></office:change-info>{deleted}</text:deletion></text:changed-region></text:tracked-changes>{body}</office:text></office:body></office:document-content>"#
    );
    import(&package(&content, None)).unwrap()
}

/// The blocks as text: `-` before what is deleted (a run, a paragraph's mark, a table's rows).
fn outline(blocks: &craft_wordmodel::Blocks) -> Vec<String> {
    let mark = |del: Option<u32>| if del.is_some() { "-" } else { "" };
    blocks
        .iter()
        .map(|b| match &**b {
            Block::Para(p) => {
                let runs: String = p.run_ranges().map(|(r, props)| format!("{}{}|", mark(props.del), &p.text[r])).collect();
                format!("{runs}{}¶", mark(p.mark.del))
            }
            Block::Table(t) => t
                .rows
                .iter()
                .map(|r| format!("{}[{}]", mark(r.props.del), r.cells.iter().map(|c| outline(&c.blocks).concat()).collect::<String>()))
                .collect(),
        })
        .collect()
}

#[test]
fn a_table_in_a_tracked_deletion_is_read_and_written_as_a_deleted_table() {
    let table = "-[-one|¶-two|¶]";
    let cases = [
        // As LibreOffice writes one: from inside a paragraph to inside another.
        ("<text:p>tail</text:p><T/><text:p>head</text:p>", "<text:p>A @B</text:p>", vec!["A |-tail|-¶", table, "-head|B|¶"]),
        // A table and the paragraphs around it whole; one table right after another.
        (
            "<text:p>x</text:p><T/><T/><text:p>y</text:p><text:p/>",
            "<text:p>A</text:p><text:p>@B</text:p>",
            vec!["A|¶", "-x|-¶", table, table, "-y|-¶", "B|¶"],
        ),
        // The table alone; a bookmark before it is the paragraph's after it.
        ("<T/><text:p/>", r#"<text:p>A</text:p><text:p><text:bookmark text:name="b"/>@B</text:p>"#, vec!["A|¶", table, "\u{FFFC}\u{FFFC}B|¶"]),
        ("<T/><text:p/>", "<text:p>A</text:p><text:p>@B</text:p>", vec!["A|¶", table, "B|¶"]),
        ("<T/>", "<text:p>A</text:p>@<text:p>B</text:p>", vec!["A|¶", table, "B|¶"]),
    ];
    for (deleted, body, expected) in cases {
        let d = doc(deleted, body);
        assert_eq!(outline(&d.body), expected, "{deleted}");
        let again = import(&export_model(&d).unwrap()).unwrap();
        assert_eq!(outline(&again.body), expected, "{deleted}, written and read again");
        assert_eq!(again.revisions.iter().map(|r| r.author.as_str()).collect::<Vec<_>>(), ["Ann"]);
    }
}

#[test]
fn a_deleted_table_that_no_paragraph_follows_keeps_its_text() {
    // Not joined to a paragraph, which is where ODF puts a deletion: written in place.
    let mut d = doc("<T/>", "<text:p>A</text:p>@<text:p>B</text:p>");
    d.body.pop();
    let again = import(&export_model(&d).unwrap()).unwrap();
    assert!(outline(&again.body).concat().contains("-one|¶-two|"), "{:?}", outline(&again.body));
}
