//! Matrices, cases and aligned rows between LaTeX and the linear format: `■(a&b@c&d)` is a matrix,
//! `█(a&=b@c&=d)` an array of equations, and `├X … Y┤` a bracket of any kind, either side of which
//! may be missing (`├{█(…)┤` is a `cases`).

use super::{MTok, math_seq, math_symbol};

/// The most columns amsmath's `matrix` takes unless told otherwise (`MaxMatrixCols`).
const MATRIX_COLS: usize = 10;

/// The two sides of a bracket pair.
const BRACKETS: &[(char, char)] = &[('(', ')'), ('[', ']'), ('{', '}'), ('⟨', '⟩'), ('⌊', '⌋'), ('⌈', '⌉'), ('〖', '〗')];

fn closer(open: char) -> Option<char> {
    BRACKETS.iter().find(|(o, _)| *o == open).map(|(_, c)| *c)
}

fn opener(close: char) -> Option<char> {
    BRACKETS.iter().find(|(_, c)| *c == close).map(|(o, _)| *o)
}

/// The environment `\begin` starts, whose name is next: its rows in the linear format. `None`,
/// with nothing read, when it isn't one with rows. A cell with text the format can't tell from its
/// own signs for a new cell and row leaves only the cells' text.
pub(super) fn environment(t: &[MTok], pos: &mut usize, depth: usize) -> Option<String> {
    let mut at = *pos;
    let name = group(t, &mut at)?.iter().map(|t| if let MTok::Char(c) = t { *c } else { ' ' }).collect::<String>();
    let name = name.trim_end_matches('*');
    let (open, sign, close) = match name {
        "matrix" | "smallmatrix" | "array" => ("", '■', ""),
        "pmatrix" => ("(", '■', ")"),
        "bmatrix" => ("[", '■', "]"),
        "Bmatrix" => ("{", '■', "}"),
        "vmatrix" => ("|", '■', "|"),
        "Vmatrix" => ("‖", '■', "‖"),
        "cases" | "dcases" => ("├{", '█', "┤"),
        "rcases" | "drcases" => ("├", '█', "}┤"),
        "aligned" | "alignedat" | "gathered" | "split" | "align" | "gather" | "eqnarray" => ("", '█', ""),
        _ => return None,
    };
    if matches!(name, "array" | "aligned" | "alignedat" | "gathered") {
        option(t, &mut at);
    }
    if matches!(name, "array" | "alignedat") {
        let _ = group(t, &mut at);
    }
    let (body, end) = body(t, at);
    let rows = rows(body, depth);
    *pos = end;
    // (One aligned row needs no array.)
    let one = sign == '█' && open.is_empty() && rows.len() < 2;
    Some(match joined(&rows, sign == '█').filter(|_| !one) {
        Some(text) => format!("{open}{sign}({text}){close}"),
        None => rows.concat().join(" "),
    })
}

/// `\left` and `\right` around one environment, with `\left` read: `├{■(…)┤` for a brace on one side
/// only, and the bracket right beside the array for a pair. `None`, with nothing read, for any other.
pub(super) fn fenced(t: &[MTok], pos: &mut usize, depth: usize) -> Option<String> {
    let mut at = *pos;
    let beg = side(t, &mut at)?;
    spaces(t, &mut at);
    if !matches!(t.get(at), Some(MTok::Cmd(name)) if name == "begin") {
        return None;
    }
    at += 1;
    let mut end = body(t, at).1;
    spaces(t, &mut end);
    if !matches!(t.get(end), Some(MTok::Cmd(name)) if name == "right") {
        return None;
    }
    end += 1;
    let close = side(t, &mut end)?;
    let array = environment(t, &mut at, depth)?;
    *pos = end;
    let sides =
        |a: &str, b: &str| format!("{a}{}{array}{}{b}", beg.map(String::from).unwrap_or_default(), close.map(String::from).unwrap_or_default());
    let pair = beg.is_some_and(|b| Some(closer(b).unwrap_or(b)) == close);
    Some(if pair { sides("", "") } else { sides("├", "┤") })
}

/// The bracket after `\left` or `\right`: `None` in it for `.`, which shows nothing.
fn side(t: &[MTok], pos: &mut usize) -> Option<Option<char>> {
    spaces(t, pos);
    let c = match t.get(*pos)? {
        MTok::OptOpen => '[',
        MTok::OptClose => ']',
        MTok::Char(c) => *c,
        MTok::Cmd(name) => match name.as_str() {
            "{" => '{',
            "}" => '}',
            "|" => '‖',
            name => math_symbol(name)?,
        },
        MTok::Open | MTok::Close => return None,
    };
    *pos += 1;
    match c {
        '.' => Some(None),
        c if matches!(c, '|' | '‖') || closer(c).is_some() || opener(c).is_some() => Some(Some(c)),
        _ => None,
    }
}

fn spaces(t: &[MTok], pos: &mut usize) {
    while t.get(*pos) == Some(&MTok::Char(' ')) {
        *pos += 1;
    }
}

/// A whole equation of several rows, as `align` and `gather` hold.
pub(super) fn equation(t: &[MTok]) -> Option<String> {
    if !t.iter().any(is_row_end) {
        return None;
    }
    let rows = rows(t, 0);
    if rows.len() < 2 { None } else { Some(format!("█({})", joined(&rows, true)?)) }
}

fn is_row_end(t: &MTok) -> bool {
    matches!(t, MTok::Cmd(name) if name == "\\" || name == "cr")
}

/// The tokens of the `{…}` group at `pos`, which moves past it.
fn group<'a>(t: &'a [MTok], pos: &mut usize) -> Option<&'a [MTok]> {
    if t.get(*pos) != Some(&MTok::Open) {
        return None;
    }
    let mut level = 0usize;
    let len = t.get(*pos..)?.iter().position(|t| {
        match t {
            MTok::Open => level += 1,
            MTok::Close => level -= 1,
            _ => {}
        }
        level == 0
    })?;
    let inner = t.get(*pos + 1..*pos + len);
    *pos += len + 1;
    inner
}

/// Moves `pos` past a `[…]` at it.
fn option(t: &[MTok], pos: &mut usize) {
    if t.get(*pos) == Some(&MTok::OptOpen)
        && let Some(len) = t.get(*pos..).and_then(|t| t.iter().position(|t| *t == MTok::OptClose))
    {
        *pos += len + 1;
    }
}

/// What is between `\begin{…}`, which ended before `start`, and its `\end{…}`; and the index after that.
fn body(t: &[MTok], start: usize) -> (&[MTok], usize) {
    let rest = t.get(start..).unwrap_or_default();
    let mut level = 0usize;
    for (i, tok) in rest.iter().enumerate() {
        match tok {
            MTok::Cmd(name) if name == "begin" => level += 1,
            MTok::Cmd(name) if name == "end" && level > 0 => level -= 1,
            MTok::Cmd(name) if name == "end" => {
                let mut end = start + i + 1;
                let _ = group(t, &mut end);
                return (rest.get(..i).unwrap_or_default(), end);
            }
            _ => {}
        }
    }
    (rest, t.len())
}

/// The rows of an environment's `body` as their cells' text. A last row with nothing in it, which
/// a `\\` at the end leaves, is no row.
fn rows(body: &[MTok], depth: usize) -> Vec<Vec<String>> {
    let mut rows = vec![Vec::new()];
    let mut add = |cell: &[MTok], ends_row: bool| {
        if let Some(row) = rows.last_mut() {
            row.push(cell_text(cell, depth));
        }
        if ends_row {
            rows.push(Vec::new());
        }
    };
    let (mut start, mut i) = (0, 0);
    let (mut braces, mut envs) = (0usize, 0usize);
    while let Some(tok) = body.get(i) {
        let at = i;
        i += 1;
        match tok {
            MTok::Open => braces += 1,
            MTok::Close => braces = braces.saturating_sub(1),
            MTok::Cmd(name) if name == "begin" => envs += 1,
            MTok::Cmd(name) if name == "end" => envs = envs.saturating_sub(1),
            _ if braces > 0 || envs > 0 => {}
            MTok::Char('&') => {
                add(body.get(start..at).unwrap_or_default(), false);
                start = i;
            }
            tok if is_row_end(tok) => {
                add(body.get(start..at).unwrap_or_default(), true);
                // `\\*` and `\\[2pt]`.
                if body.get(i) == Some(&MTok::Char('*')) {
                    i += 1;
                }
                option(body, &mut i);
                start = i;
            }
            _ => {}
        }
    }
    add(body.get(start..).unwrap_or_default(), false);
    if rows.len() > 1 && rows.last().is_some_and(|row| row.iter().all(String::is_empty)) {
        rows.pop();
    }
    rows
}

/// A cell's text, without the rules (`\hline`) before its row.
fn cell_text(mut cell: &[MTok], depth: usize) -> String {
    loop {
        match cell {
            [MTok::Char(' '), rest @ ..] => cell = rest,
            [MTok::Cmd(name), rest @ ..] if name == "hline" => cell = rest,
            [MTok::Cmd(name), rest @ ..] if name == "cline" => {
                let mut pos = 0;
                let _ = group(rest, &mut pos);
                cell = rest.get(pos..).unwrap_or_default();
            }
            _ => break,
        }
    }
    math_seq(cell, &mut 0, depth + 1, false).split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `rows` with the linear format's signs between them, `&` and `@`. `None` when a cell has one of
/// these as text.
fn joined(rows: &[Vec<String>], aligned: bool) -> Option<String> {
    let mut o = String::new();
    for (i, row) in rows.iter().enumerate() {
        if i > 0 {
            o.push('@');
        }
        for (k, cell) in row.iter().enumerate() {
            // `a &=& b`, as in `eqnarray`, is aligned at the sign: `a &= b`.
            let after_sign = aligned && k > 0 && k % 2 == 0 && row.get(k - 1).is_some_and(|c| c.chars().count() == 1 && starts_with_relation(c));
            if k > 0 && !after_sign {
                o.push('&');
            }
            let cell = closed(cell);
            let chars: Vec<char> = cell.chars().collect();
            if split(&chars, &pairs(&chars)).concat().len() > 1 {
                return None;
            }
            o.push_str(&cell);
        }
    }
    Some(o)
}

fn starts_with_relation(cell: &str) -> bool {
    let first = cell.trim_start().chars().next();
    first.is_some_and(|c| {
        matches!(
            c,
            '=' | '<'
                | '>'
                | ':'
                | '≤'
                | '≥'
                | '≠'
                | '≈'
                | '≡'
                | '∼'
                | '≃'
                | '≅'
                | '∝'
                | '≪'
                | '≫'
                | '∈'
                | '⊂'
                | '⊆'
                | '→'
                | '⇒'
                | '⇔'
        )
    })
}

/// `cell` with its brackets made whole, for the linear format reads one that isn't closed on into
/// the next cell: `├(a┤` for `(a`, `├b)┤` for `b)` and `├[a,b)┤` for `[a,b)`.
fn closed(cell: &str) -> String {
    let mut before = std::collections::BTreeMap::<usize, usize>::new();
    let mut after = before.clone();
    let mut mark = |from: usize, to: usize| {
        *before.entry(from).or_default() += 1;
        *after.entry(to).or_default() += 1;
    };
    let mut open: Vec<(usize, char)> = Vec::new();
    let mut explicit = 0usize;
    let (mut bars, mut last) = ([0usize; 2], 0);
    for (i, c) in cell.chars().enumerate() {
        last = i;
        match c {
            '├' => explicit += 1,
            '┤' => explicit = explicit.saturating_sub(1),
            _ if explicit > 0 => {}
            '|' => bars[0] += 1,
            '‖' => bars[1] += 1,
            c if closer(c).is_some() => open.push((i, c)),
            c => match (opener(c), open.last().copied()) {
                (None, _) => {}
                (Some(_), None) => mark(0, i),
                (Some(o), Some((at, was))) => {
                    open.pop();
                    if o != was {
                        mark(at, i);
                    }
                }
            },
        }
    }
    for (at, _) in open {
        mark(at, last);
    }
    // A single bar would be the first of a pair with one in another cell.
    if bars.iter().any(|n| n % 2 == 1) {
        mark(0, last);
    }
    let mut o = String::new();
    for (i, c) in cell.chars().enumerate() {
        o.extend(std::iter::repeat_n('├', before.get(&i).copied().unwrap_or_default()));
        o.push(c);
        o.extend(std::iter::repeat_n('┤', after.get(&i).copied().unwrap_or_default()));
    }
    o
}

/// Whether linear text has an array or a `├…┤` bracket.
pub(super) fn any(chars: &[char]) -> bool {
    chars.iter().any(|c| matches!(c, '■' | '█' | '├'))
}

/// Those of `pairs` that open with `open`.
pub(super) fn only(chars: &[char], pairs: &[Option<usize>], open: char) -> Vec<Option<usize>> {
    chars.iter().zip(pairs).map(|(c, end)| end.filter(|_| *c == open)).collect()
}

/// Where the bracket opening at each index closes. A `├…┤` hides the brackets in it from those outside.
pub(super) fn pairs(chars: &[char]) -> Vec<Option<usize>> {
    let mut out = vec![None; chars.len()];
    let mut open: Vec<(usize, char)> = Vec::new();
    for (i, c) in chars.iter().enumerate() {
        if *c == '├' || closer(*c).is_some() {
            open.push((i, *c));
            continue;
        }
        let found = if *c == '┤' {
            open.iter().rposition(|(_, o)| *o == '├')
        } else if let Some(o) = opener(*c) {
            open.last().filter(|(_, last)| *last == o).map(|_| open.len() - 1)
        } else {
            None
        };
        if let Some(k) = found
            && let Some((at, _)) = open.drain(k..).next()
            && let Some(slot) = out.get_mut(at)
        {
            *slot = Some(i);
        }
    }
    out
}

/// The rows and cells of an array's inside.
fn split(chars: &[char], pairs: &[Option<usize>]) -> Vec<Vec<String>> {
    let mut rows = vec![vec![String::new()]];
    let mut i = 0;
    while let Some(c) = chars.get(i) {
        let end = pairs.get(i).copied().flatten().unwrap_or(i);
        match (c, rows.last_mut()) {
            ('@', _) => rows.push(vec![String::new()]),
            ('&', Some(row)) => row.push(String::new()),
            (_, Some(row)) => {
                if let Some(cell) = row.last_mut() {
                    cell.extend(chars.get(i..=end).unwrap_or_default());
                }
            }
            (_, None) => {}
        }
        i = end + 1;
    }
    rows
}

/// Where the array whose sign is at `i` ends: the index of its closing parenthesis.
fn array_end(chars: &[char], pairs: &[Option<usize>], i: usize) -> Option<usize> {
    if matches!(chars.get(i), Some('■' | '█')) && chars.get(i + 1) == Some(&'(') { *pairs.get(i + 1)? } else { None }
}

/// The array or `├…┤` bracket at `i`, with the brackets around an array: as LaTeX, and the index
/// after it. `sub` converts what is in it.
pub(super) fn write(chars: &[char], pairs: &[Option<usize>], i: usize, sub: &dyn Fn(&str) -> String) -> Option<(String, usize)> {
    let c = *chars.get(i)?;
    if c == '├' {
        let end = (*pairs.get(i)?)?;
        return Some((explicit(chars.get(i + 1..end)?, sub), end + 1));
    }
    if let Some(end) = array_end(chars, pairs, i) {
        return Some((array(chars.get(i..=end)?, None, sub), end + 1));
    }
    let close = if matches!(c, '|' | '‖') { c } else { closer(c)? };
    let end = array_end(chars, pairs, i + 1)?;
    // (Parentheses beside a `/` only hold a fraction's parts together.)
    let part = c == '(' && (chars.get(end + 2) == Some(&'/') || i.checked_sub(1).and_then(|k| chars.get(k)) == Some(&'/'));
    if chars.get(end + 1) != Some(&close) || part || c == '〖' {
        return None;
    }
    Some((array(chars.get(i + 1..=end)?, Some((Some(c), Some(close))), sub), end + 2))
}

/// `├…┤` by its `inner`: a bracket character at its start and at its end are the bracket, unless
/// the one at the end closes one in the text.
fn explicit(inner: &[char], sub: &dyn Fn(&str) -> String) -> String {
    let bar = |c: char| matches!(c, '|' | '‖');
    let bracket = |c: &char| bar(*c) || (*c != '〖' && closer(*c).is_some()) || (*c != '〗' && opener(*c).is_some());
    let (mut beg, mut end, mut inner) = (None, None, inner);
    if let [c, rest @ ..] = inner
        && bracket(c)
    {
        (beg, inner) = (Some(*c), rest);
    }
    if let [rest @ .., c] = inner
        && bracket(c)
        && opener(*c).is_none_or(|o| rest.iter().filter(|r| **r == o).count() <= rest.iter().filter(|r| *r == c).count())
    {
        (end, inner) = (Some(*c), rest);
    }
    if array_end(inner, &pairs(inner), 0).is_some_and(|e| e + 1 == inner.len()) {
        return array(inner, Some((beg, end)), sub);
    }
    let text = sub(&inner.iter().collect::<String>());
    if beg.is_none() && end.is_none() { format!("{{{text}}}") } else { format!("\\left{}{text}\\right{}", delimiter(beg), delimiter(end)) }
}

/// The array `chars`, sign and parentheses included, between the sides of a bracket, if any.
fn array(chars: &[char], bracket: Option<(Option<char>, Option<char>)>, sub: &dyn Fn(&str) -> String) -> String {
    let inside = chars.get(2..chars.len().saturating_sub(1)).unwrap_or_default();
    let rows = split(inside, &pairs(inside));
    let columns = rows.iter().map(Vec::len).max().unwrap_or_default();
    let matrix = chars.first() == Some(&'■');
    let env = match bracket {
        _ if matrix && columns > MATRIX_COLS => "array",
        Some((Some('('), Some(')'))) if matrix => "pmatrix",
        Some((Some('['), Some(']'))) if matrix => "bmatrix",
        Some((Some('{'), Some('}'))) if matrix => "Bmatrix",
        Some((Some('|'), Some('|'))) if matrix => "vmatrix",
        Some((Some('‖'), Some('‖'))) if matrix => "Vmatrix",
        _ if matrix => "matrix",
        // Aligned at a sign, the second column goes right after the first; a case has room before it.
        Some((Some('{'), None)) if columns < 3 && !rows.iter().any(|r| r.get(1).is_some_and(|c| starts_with_relation(c))) => "cases",
        _ if columns < 2 => "gathered",
        _ => "aligned",
    };
    let mut o = String::new();
    let sides = bracket.filter(|_| matches!(env, "matrix" | "array" | "gathered" | "aligned"));
    if let Some((beg, _)) = sides {
        o.push_str("\\left");
        o.push_str(&delimiter(beg));
    }
    o.push_str(&format!("\\begin{{{env}}}"));
    if env == "array" {
        o.push_str(&format!("{{{}}}", "c".repeat(columns)));
    }
    for (i, row) in rows.iter().enumerate() {
        if i > 0 {
            o.push_str(" \\\\ ");
        }
        for (k, cell) in row.iter().enumerate() {
            if k > 0 {
                o.push_str(" & ");
            }
            let cell = sub(cell);
            // `\\[` and `\\*` would be options of the row's end.
            if i > 0 && k == 0 && cell.starts_with(['[', '*']) {
                o.push_str("{}");
            }
            o.push_str(&cell);
        }
    }
    o.push_str(&format!("\\end{{{env}}}"));
    if let Some((_, end)) = sides {
        o.push_str("\\right");
        o.push_str(&delimiter(end));
    }
    o
}

/// A bracket's side after `\left` or `\right`.
fn delimiter(side: Option<char>) -> String {
    match side {
        None => ".".to_string(),
        Some('{') => "\\{".to_string(),
        Some('}') => "\\}".to_string(),
        Some('‖') => "\\|".to_string(),
        Some(c) => match super::MATH_SYMBOLS.iter().find(|(s, _)| *s == c) {
            Some((_, name)) => format!("\\{name} "),
            None => c.to_string(),
        },
    }
}

#[cfg(test)]
mod tests {
    use crate::latex_text::{latex_to_linear, linear_to_latex};
    use crate::{MNode, math_linear};

    /// The rows and columns of the first array in `linear`, as the equation's tree has it.
    fn size(linear: &str) -> Option<(usize, usize)> {
        fn find(nodes: &[MNode]) -> Option<(usize, usize)> {
            nodes.iter().find_map(|n| match n {
                MNode::Matrix { rows, .. } => Some((rows.len(), rows.iter().map(Vec::len).max()?)),
                MNode::EqArr { rows } => Some((rows.len(), 1)),
                MNode::Delim { elems, .. } => elems.iter().find_map(|e| find(e)),
                _ => None,
            })
        }
        find(&math_linear::parse(linear))
    }

    /// `tex` read, written and read again: the same equation, with an array of `rows` and `columns`.
    fn kept(tex: &str, rows: usize, columns: usize) -> String {
        let linear = latex_to_linear(tex);
        assert_eq!(size(&linear), Some((rows, columns)), "{tex}: {linear}");
        let out = linear_to_latex(&linear);
        assert_eq!(latex_to_linear(&out), linear, "{tex}: {out}");
        out
    }

    #[test]
    fn a_matrix_keeps_its_rows_and_cells() {
        for env in ["matrix", "pmatrix", "bmatrix", "Bmatrix", "vmatrix", "Vmatrix"] {
            let out = kept(&format!(r"A=\begin{{{env}}} 1 & \frac{{a}}{{b}} & 3 \\ 4 & x^{{n+1}} & 6 \\ \end{{{env}}}"), 2, 3);
            assert!(out.contains(&format!("\\begin{{{env}}}")), "{env}: {out}");
        }
        // The rules and options of an `array` go; a matrix in a cell stays one cell.
        assert_eq!(latex_to_linear(r"\begin{array}[t]{c|c}\hline a & b \\[2pt] \hline c & d\end{array}"), "■(a&b@c&d)");
        kept(r"\begin{pmatrix} \begin{matrix} a & b \\ c & d \end{matrix} & 0 \\ 0 & 1 \end{pmatrix}", 2, 2);
        // More columns than amsmath's environments take.
        kept(&format!(r"\begin{{matrix}}{}\end{{matrix}}", ["x"; 14].join("&")), 1, 14);
    }

    #[test]
    fn cases_keep_the_brace_on_one_side() {
        assert_eq!(latex_to_linear(r"|x| = \begin{cases} x & x \geq 0 \\ -x & x < 0 \end{cases}"), "|x| = ├{█(x&x ≥ 0@-x&x < 0)┤");
        assert!(kept(r"\begin{cases} x & x \geq 0 \\ -x & x < 0 \end{cases}", 2, 1).starts_with(r"\begin{cases}"));
        for (tex, open, close) in [
            (r"\left\{ \begin{array}{ll} 0 & x \\ 1 & y \end{array} \right. + 1", r"\left\{", r"\right."),
            (r"\left. \begin{matrix} 0 & x \\ 1 & y \end{matrix} \right] + 1", r"\left.", r"\right]"),
        ] {
            let out = kept(tex, 2, 2);
            assert!(out.contains(open) && out.contains(close), "{tex}: {out}");
        }
    }

    #[test]
    fn aligned_rows_stay_rows() {
        for tex in [
            r"a &= b + c \\ d &= e",
            r"\begin{aligned} a &= b + c \\ d &= e \end{aligned}",
            r"\begin{split} a &= b + c \\ d &= e \end{split}",
            r"a &=& b + c \\ d &=& e \\",
        ] {
            let out = kept(tex, 2, 1);
            assert!(out.contains(r"\\") && out.contains('&'), "{tex}: {out}");
        }
        // One row needs no array.
        assert_eq!(latex_to_linear(r"a &= b \\"), "a = b");
        assert_eq!(latex_to_linear(r"\begin{aligned} a &= b \end{aligned}"), "a = b");
    }

    #[test]
    fn a_cell_does_not_run_into_the_next() {
        // Intervals and brackets closed in another cell.
        kept(r"\begin{matrix} [0,1) & x \\ (0,1] & |y \end{matrix}", 2, 2);
        kept(r"\begin{matrix} (a & b) \\ c & d \end{matrix}", 2, 2);
        // `\\` followed by a bracket or a star is a row with that in it.
        for start in ["[b]", "*b"] {
            let out = linear_to_latex(&format!("■(a@{start})"));
            assert_eq!(latex_to_linear(&out), format!("■(a@{start})"), "{out}");
        }
        // The format has no way to write its own signs as text: then only the text is kept.
        assert_eq!(latex_to_linear(r"\begin{matrix} a @ b & c \end{matrix}"), "a @ b c");
    }

    #[test]
    fn hostile_arrays_end_and_carry_no_commands() {
        let deep = |open: &str, inner: &str, close: &str| format!("{}{inner}{}", open.repeat(400), close.repeat(400));
        for tex in [
            deep(r"\begin{matrix}a&", "@", r"\\b\end{matrix}"),
            deep(r"\left(\begin{matrix}", "x", r"\end{matrix}\right."),
            deep(r"\left(\begin{matrix}", "x", ""),
            r"\begin{matrix}(&".repeat(2000),
            r"\end{matrix}&\\".repeat(2000),
            r"\begin".repeat(2000),
        ] {
            let _ = linear_to_latex(&latex_to_linear(&tex));
        }
        for linear in [
            r"■(\input&\write@a)".to_string(),
            "├{█(■(in&put├\\input┤".to_string(),
            deep("■(a&\\input ", "x", ")"),
            deep("├{", "\\input", "┤"),
            deep("■(", "", ""),
            "├(┤".repeat(2000),
            "■(a^├^^5cinput┤)".to_string(),
        ] {
            let out = linear_to_latex(&linear);
            assert!(!out.contains("\\input") && !out.contains("\\write") && !out.contains("^^"), "{}", out.chars().take(200).collect::<String>());
        }
    }
}
