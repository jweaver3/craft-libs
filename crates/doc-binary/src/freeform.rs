//! Freeform shapes (`msosptNotPrimitive`): their outline from the vertices and segments of the
//! Geometry property set ([MS-ODRAW] §2.3.6).

use craft_wordmodel::freeform::{FreePath, Freeform, MAX_PATHS, MAX_POINTS};

/// Points a Bézier segment is drawn through.
const CURVE_STEPS: usize = 16;

/// A freeform's outline, and whether the path itself says it has no fill or no line.
pub(crate) struct Outline {
    pub(crate) freeform: Freeform,
    pub(crate) no_fill: bool,
    pub(crate) no_line: bool,
}

/// The Geometry properties a freeform is drawn from.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Geometry {
    /// `geoLeft`, `geoTop`, `geoRight`, `geoBottom`: the box the vertices are in.
    pub(crate) bounds: [Option<i32>; 4],
    /// `shapePath`: how the vertices join when there are no segments.
    pub(crate) shape_path: Option<u32>,
    /// `pVertices`.
    vertices: Vec<[f32; 2]>,
    /// `pSegmentInfo`.
    segments: Vec<u16>,
}

/// An `IMsoArray` ([MS-ODRAW] §2.2.51): its element size and its elements.
fn array(data: &[u8]) -> Option<(usize, &[u8])> {
    let [n, _, size] = [0, 2, 4].map(|at| data.get(at..at + 2).map(|b| usize::from(u16::from_le_bytes([b[0], b[1]]))));
    // 0xFFF0 is an element of 8 bytes truncated to 4.
    let size = if size? == 0xFFF0 { 4 } else { size? };
    let elements = data.get(ARRAY_HEADER..)?;
    (size > 0).then_some(())?;
    Some((size, elements.get(..n?.saturating_mul(size).min(elements.len()))?))
}

/// Bytes before the elements of an `IMsoArray`.
const ARRAY_HEADER: usize = 6;

/// The length in the property table of an array starting `data`, `stated` in its entry. Office
/// leaves the array's header out of it in some files: then it is the elements' size.
pub(crate) fn array_len(data: &[u8], stated: usize) -> usize {
    match array(data) {
        Some((_, elements)) if stated > 0 && elements.len() == stated => stated.saturating_add(ARRAY_HEADER),
        _ => stated,
    }
}

impl Geometry {
    pub(crate) fn set_vertices(&mut self, data: &[u8]) {
        let half = |b: [u8; 2]| f32::from(i16::from_le_bytes(b));
        self.vertices = match array(data) {
            Some((4, v)) => v.as_chunks::<4>().0.iter().take(MAX_POINTS).map(|&[a, b, c, d]| [half([a, b]), half([c, d])]).collect(),
            Some((8, v)) => {
                let long = |b: [u8; 4]| i32::from_le_bytes(b) as f32;
                v.as_chunks::<8>().0.iter().take(MAX_POINTS).map(|&[a, b, c, d, e, f, g, h]| [long([a, b, c, d]), long([e, f, g, h])]).collect()
            }
            _ => Vec::new(),
        };
    }

    pub(crate) fn set_segments(&mut self, data: &[u8]) {
        self.segments = match array(data) {
            // At most a point, its editing hint and a pen lift for each vertex.
            Some((2, s)) => s.as_chunks::<2>().0.iter().take(4 * MAX_POINTS).map(|&b| u16::from_le_bytes(b)).collect(),
            _ => Vec::new(),
        };
    }

    /// The outline on a frame of `w` × `h` points. `None` for a shape without one, and for one
    /// with arcs, whose ends aren't among the vertices: such a shape isn't drawn rather than
    /// drawn wrong.
    pub(crate) fn outline(&self, w: f32, h: f32) -> Option<Outline> {
        let [l, t, r, b] = [0, 1, 2, 3].map(|i| self.bounds[i].unwrap_or(if i < 2 { 0 } else { 21_600 }) as f32);
        let mut pen = Pen::default();
        let mut pts = self.vertices.iter().copied();
        if self.segments.is_empty() {
            // `shapePath`: lines or curves, open (0, 2) or closed (1, 3; the default is 1).
            let path = self.shape_path.unwrap_or(1);
            pen.move_to(pts.next()?);
            if matches!(path, 2 | 3) {
                pen.curves(&mut pts, usize::MAX)
            } else {
                pts.for_each(|p| pen.line_to(p))
            }
            pen.end(matches!(path, 1 | 3));
        } else {
            self.follow_segments(&mut pen, &mut pts)?;
            pen.end(false);
        }
        let scale = |[x, y]: [f32; 2]| [(x - l) * w / (r - l).abs().max(1.0), (y - t) * h / (b - t).abs().max(1.0)];
        let paths = pen.done.into_iter().map(|(pts, closed)| FreePath { pts: pts.into_iter().map(scale).collect(), closed }).collect();
        let freeform = Freeform { w, h, paths, alpha: 1.0, ink: None, order: None }.sanitized();
        (!freeform.paths.is_empty()).then_some(Outline { freeform, no_fill: pen.no_fill, no_line: pen.no_line })
    }

    /// Draws the segments (`MSOPATHINFO`, [MS-ODRAW] §2.2.53): the kind in the upper three bits,
    /// the number of segments below. `None` at one that can't be drawn.
    fn follow_segments(&self, pen: &mut Pen, pts: &mut impl Iterator<Item = [f32; 2]>) -> Option<()> {
        for &segment in &self.segments {
            let count = usize::from(segment & 0x1FFF).max(1);
            match segment >> 13 {
                0 => pts.take(count).for_each(|p| pen.line_to(p)),
                1 => pen.curves(pts, count),
                2 => pen.move_to(pts.next()?),
                3 => pen.end(true),
                4 => pen.end(false),
                // An escape (`MSOPATHESCAPEINFO`, §2.2.54): its code, then its number of points.
                5 => match (segment >> 8 & 0x1F, segment & 0xFF) {
                    (0x0A, 0) => pen.no_fill = true,
                    (0x0B, 0) => pen.no_line = true,
                    // Hints for editing the points.
                    (0x0C..=0x14, 0) => {}
                    _ => return None,
                },
                _ => return None,
            }
        }
        Some(())
    }
}

/// The pen while an outline is drawn: the subpath being drawn, and those done (closed or not).
#[derive(Default)]
struct Pen {
    cur: Vec<[f32; 2]>,
    done: Vec<(Vec<[f32; 2]>, bool)>,
    no_fill: bool,
    no_line: bool,
}

impl Pen {
    fn move_to(&mut self, p: [f32; 2]) {
        self.end(false);
        self.cur.push(p);
    }

    fn line_to(&mut self, p: [f32; 2]) {
        if self.cur.len() < MAX_POINTS {
            self.cur.push(p);
        }
    }

    /// Up to `n` cubic Béziers, three points each.
    fn curves(&mut self, pts: &mut impl Iterator<Item = [f32; 2]>, n: usize) {
        for _ in 0..n {
            let (Some(a), Some(b), Some(c)) = (pts.next(), pts.next(), pts.next()) else { return };
            let start = self.cur.last().copied().unwrap_or(a);
            for i in 1..=CURVE_STEPS {
                let t = i as f32 / CURVE_STEPS as f32;
                let u = 1.0 - t;
                let at = |k: usize| u * u * u * start[k] + 3.0 * u * u * t * a[k] + 3.0 * u * t * t * b[k] + t * t * t * c[k];
                self.line_to([at(0), at(1)]);
            }
        }
    }

    /// Finish the subpath being drawn. A single point draws nothing.
    fn end(&mut self, closed: bool) {
        let pts = std::mem::take(&mut self.cur);
        if pts.len() > 1 && self.done.len() < MAX_PATHS {
            self.done.push((pts, closed));
        }
    }
}
