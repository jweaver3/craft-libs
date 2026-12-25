//! Tables with more grid columns than Word's 63, as LibreOffice writes for forms.

use std::io::Write;

fn docx(body: &str) -> Vec<u8> {
    let root = r#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#;
    let doc = format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{body}</w:body></w:document>"#
    );
    let mut zw = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, bytes) in [("_rels/.rels", root.as_bytes()), ("word/document.xml", doc.as_bytes())] {
        zw.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
        zw.write_all(bytes).unwrap();
    }
    zw.finish().unwrap().into_inner()
}

#[test]
fn a_table_with_a_hundred_grid_columns_keeps_its_cells_widths() {
    // Each row's two cells meet at a grid line of its own; the columns are 4 or 6 points wide.
    let width = |col: usize| if col.is_multiple_of(3) { 6 } else { 4 };
    let grid: String = (0..100).map(|col| format!(r#"<w:gridCol w:w="{}"/>"#, width(col) * 20)).collect();
    let cell = |span| format!(r#"<w:tc><w:tcPr><w:gridSpan w:val="{span}"/></w:tcPr><w:p/></w:tc>"#);
    let rows: String = (1..100).map(|line| format!("<w:tr>{}{}</w:tr>", cell(line), cell(100 - line))).collect();
    let body = format!("<w:tbl><w:tblPr/><w:tblGrid>{grid}</w:tblGrid>{rows}</w:tbl><w:p/>");
    let first = craft_docx::read(&docx(&body)).unwrap();
    let again = craft_docx::read(&craft_docx::write(&first).unwrap()).unwrap();
    for doc in [first, again] {
        let table = doc.body.iter().find_map(|b| b.as_table()).unwrap();
        for (row, line) in table.rows.iter().zip(1..100) {
            let shown: f32 = table.grid[..row.cells[0].span()].iter().sum();
            let meant: usize = (0..line).map(width).sum();
            // Joining lines moves some by up to two narrow columns.
            assert!((shown - meant as f32).abs() < 10.0, "row {line}: {shown} points, not {meant}");
            assert_eq!(table.grid.len(), row.cells.iter().map(|c| c.span()).sum::<usize>());
        }
    }
}
