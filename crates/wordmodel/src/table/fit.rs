//! Fits a table whose grid has more columns than [`MAX_COLS`]. Programs without Word's limit
//! give a table a grid line wherever any cell of any row ends, so a form whose rows have a few
//! cells each can have a hundred of them.

use super::{MAX_COLS, Row, Table};

/// Most grid columns of a file a reader looks at: a table with more is cut off there.
pub const MAX_FILE_COLS: usize = 512;

/// The grid columns a row's cells take in the file, before they are fitted.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FileRow {
    before: usize,
    spans: Vec<usize>,
    after: usize,
}

impl FileRow {
    /// A row that leaves `before` columns empty before its first cell and `after` after its last.
    pub fn new(before: usize, after: usize) -> FileRow {
        FileRow { before, spans: Vec::new(), after }
    }

    /// Adds the row's next cell, `span` columns wide.
    pub fn push_cell(&mut self, span: usize) {
        self.spans.push(span);
    }

    /// Makes the last cell `span` columns wider.
    pub fn widen_last(&mut self, span: usize) {
        if let Some(last) = self.spans.last_mut() {
            *last = last.saturating_add(span);
        }
    }

    /// The grid lines each cell starts and ends at, in a grid of `cols` columns.
    fn cells(&self, cols: usize) -> impl Iterator<Item = (usize, usize)> + '_ {
        let mut at = self.before.min(cols);
        self.spans.iter().map(move |span| {
            let start = at;
            at = at.saturating_add(*span).min(cols);
            (start, at)
        })
    }
}

impl Table {
    /// Gives the table the grid of `widths` (points), which may have more than [`MAX_COLS`]
    /// columns, and its rows the cells `rows` says, in at most [`MAX_COLS`] columns: grid lines
    /// where no cell ends go first, then the closest are joined, so each cell keeps its place
    /// and its width as nearly as it can.
    pub fn fit_grid(&mut self, widths: &[f32], rows: &[FileRow]) {
        let cols = widths.len().min(MAX_FILE_COLS);
        let mut at = vec![0.0f32; cols + 1];
        for (i, w) in widths.iter().take(cols).enumerate() {
            at[i + 1] = at[i] + if w.is_finite() { w.max(0.0) } else { 0.0 };
        }
        let (kept, lines) = join_lines(&at, rows);
        self.grid = kept.windows(2).map(|k| at[k[1]] - at[k[0]]).collect();
        for (row, file) in self.rows.iter_mut().zip(rows) {
            fit_row(row, file, &lines);
        }
    }
}

/// Gives `row` its columns in the fitted grid, where line `i` of the file's grid is `lines[i]`.
fn fit_row(row: &mut Row, file: &FileRow, lines: &[usize]) {
    let cols = lines.len() - 1;
    let count = lines[cols];
    let mut left = row.cells.len();
    let mut end = file.before.min(cols);
    let mut at = lines[end].min(count.saturating_sub(left));
    row.props.grid_before = at as u32;
    for (cell, (_, cell_end)) in row.cells.iter_mut().zip(file.cells(cols)) {
        left -= 1;
        // A cell whose lines were joined keeps a column, taken from the next one.
        let to = lines[cell_end].min(count.saturating_sub(left)).max(at + 1);
        cell.props.span = (to - at) as u32;
        (at, end) = (to, cell_end);
    }
    let after = if file.after > 0 { lines[end.saturating_add(file.after).min(cols)] } else { at };
    row.props.grid_after = after.saturating_sub(at) as u32;
}

/// The lines to keep of a grid whose lines are at `at` (points), for [`MAX_COLS`] columns at
/// most, and for each line of the grid the number of the kept line it is joined to.
fn join_lines(at: &[f32], rows: &[FileRow]) -> (Vec<usize>, Vec<usize>) {
    let cols = at.len() - 1;
    let mut used = vec![false; cols + 1];
    // Where the narrowest cell that starts at each line ends.
    let mut narrowest: Vec<Option<usize>> = vec![None; cols + 1];
    (used[0], used[cols]) = (true, true);
    for (start, end) in rows.iter().flat_map(|r| r.cells(cols)).filter(|(start, end)| start < end) {
        (used[start], used[end]) = (true, true);
        narrowest[start] = Some(narrowest[start].map_or(end, |e| e.min(end)));
    }
    let mut kept: Vec<usize> = (0..=cols).filter(|line| used[*line]).collect();
    // A line no cell ends at counts as the kept one before it.
    let mut joined: Vec<usize> = (0..=cols).map(|line| kept[kept.partition_point(|k| *k <= line) - 1]).collect();
    // Where the last line joined to each line was, which moves the furthest when that line goes.
    let mut furthest = at.to_vec();
    while kept.len() > MAX_COLS + 1 {
        // Joining the two lines of a cell would take its width: only if nothing else is left.
        let closest = kept
            .windows(2)
            .enumerate()
            .map(|(i, k)| (narrowest[k[0]] == Some(k[1]), furthest[k[1]] - at[k[0]], i))
            .min_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        let Some((_, _, i)) = closest else { break };
        // The table's own edges stay; else the line after joins the one before.
        let (gone, stays) = if i + 2 == kept.len() { (kept[i], kept[i + 1]) } else { (kept[i + 1], kept[i]) };
        kept.retain(|line| *line != gone);
        for line in joined.iter_mut().filter(|line| **line == gone) {
            *line = stays;
        }
        furthest[stays] = furthest[stays].max(furthest[gone]);
        let starts_there = narrowest[gone].take();
        for end in narrowest.iter_mut().filter(|end| **end == Some(gone)) {
            *end = Some(stays);
        }
        if let Some(end) = starts_there.filter(|end| *end > stays) {
            narrowest[stays] = Some(narrowest[stays].filter(|e| *e > stays).map_or(end, |e| e.min(end)));
        }
    }
    let lines = joined.iter().map(|line| kept.partition_point(|k| k < line)).collect();
    (kept, lines)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::table::Cell;

    /// The table of `rows` in a grid of `cols` columns of 5 points, fitted.
    fn fitted(cols: usize, rows: &[FileRow]) -> Table {
        let row = |file: &FileRow| Row { cells: vec![Cell::empty(); file.spans.len()], ..Default::default() };
        let mut table = Table { rows: rows.iter().map(row).collect(), ..Default::default() };
        table.fit_grid(&vec![5.0; cols], rows);
        table
    }

    fn file_row(before: usize, spans: &[usize], after: usize) -> FileRow {
        let mut row = FileRow::new(before, after);
        spans.iter().for_each(|span| row.push_cell(*span));
        row
    }

    #[test]
    fn lines_no_cell_ends_at_go_first() {
        let table = fitted(200, &[file_row(0, &[100, 100], 0), file_row(10, &[90, 40], 60)]);
        assert_eq!(table.grid, [50.0, 450.0, 200.0, 300.0]);
        let columns = |r: &Row| (r.first_grid(), r.cells.iter().map(Cell::span).collect::<Vec<_>>(), r.grid_after());
        assert_eq!(table.rows.iter().map(columns).collect::<Vec<_>>(), [(0, vec![2, 2], 0), (1, vec![1, 1], 1)]);
    }

    /// Rows whose narrow cells all end elsewhere, and rows that run past the grid.
    #[test]
    fn every_cell_keeps_a_column() {
        let rows = [file_row(0, &[2; 63], 0), file_row(1, &[2; 63], 1), file_row(500, &[9; 63], 9), file_row(0, &[usize::MAX, 1, 0], usize::MAX)];
        let table = fitted(128, &rows);
        assert!(table.cols() <= MAX_COLS, "{} columns", table.cols());
        assert!(table.rows.iter().flat_map(|r| &r.cells).all(|c| c.props.span > 0));
    }
}
