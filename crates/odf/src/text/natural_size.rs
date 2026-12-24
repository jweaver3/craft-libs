//! A picture's own size, which ODF measures its crop (§20.179 `fo:clip`) and its wrap outline
//! (§10.4.11 `draw:contour-polygon`) in, whatever size the picture is shown at.

use craft_image_codecs::jpeg_probe::{JpegVisit, jfif_dpi, walk_jpeg_segments};
use craft_image_codecs::resolution_probe::{file_resolution, png_pixels_per_meter, usable};

/// Points per pixel of a picture that states no resolution (96 pixels per inch).
const PT_PER_PX: f32 = 0.75;

/// A picture's own size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct NaturalSize {
    /// Width and height, points: by the resolution the picture states, else at 96 pixels per inch.
    pub pt: (f32, f32),
    /// Its pixels, when it states no resolution: its wrap outline is then measured in pixels.
    pub px: Option<(u32, u32)>,
}

/// The own size of the picture in `data`; `None` when it can't be read or is empty.
pub(super) fn natural_size(data: &[u8]) -> Option<NaturalSize> {
    let (w, h) = craft_flow::image_px(data).filter(|(w, h)| *w > 0 && *h > 0)?;
    let (pw, ph) = (w as f32, h as f32);
    Some(match resolution(data) {
        Some((x, y)) => NaturalSize { pt: (pw / x * 72.0, ph / y * 72.0), px: None },
        None => NaturalSize { pt: (pw * PT_PER_PX, ph * PT_PER_PX), px: Some((w, h)) },
    })
}

/// The pixels per inch (across, down) `data` states in its format's own header: a JPEG's JFIF
/// density, a PNG's `pHYs` or a BMP's pixels per metre. One stated only in metadata (EXIF, XMP)
/// doesn't count: LibreOffice, which measures crops by this size, doesn't use it.
fn resolution(data: &[u8]) -> Option<(f32, f32)> {
    let ppi = match craft_flow::sniff_image(data)? {
        "jpeg" => {
            let mut dpi = None;
            // A header broken further on still states the density read before that.
            let _ = walk_jpeg_segments(data, |marker, _, segment| {
                if marker == 0xE0 && dpi.is_none() {
                    dpi = jfif_dpi(segment);
                }
                Ok(if dpi.is_some() { JpegVisit::Stop } else { JpegVisit::Continue })
            });
            dpi.map(|(x, y)| (x as f32, y as f32))
        }
        "png" => png_pixels_per_meter(data).map(|(x, y)| (x as f32 * 0.0254, y as f32 * 0.0254)),
        "bmp" => file_resolution(data),
        _ => None,
    };
    ppi.filter(|p| usable(*p))
}
