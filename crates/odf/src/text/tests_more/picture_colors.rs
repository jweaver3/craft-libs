//! A picture's brightness, contrast and transparency (`draw:luminance`, `draw:contrast`,
//! `draw:image-opacity`, `draw:color-mode`), opened as WordCraft's and written back.

use crate::text::import;
use crate::text::tests::{NS_T, export_model, zip_of};
use craft_wordmodel::Document;
use craft_wordmodel::para::InlineObject;
use craft_wordmodel::picfx::PicFx;

const NS_D: &str = r#"xmlns:draw="urn:oasis:names:tc:opendocument:xmlns:drawing:1.0" xmlns:svg="urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0" xmlns:xlink="http://www.w3.org/1999/xlink""#;

/// The effects of a picture whose graphic style has `properties`, and its document.
fn open(properties: &str) -> (PicFx, Document) {
    let content = format!(
        r#"<office:document-content {NS_T} {NS_D}><office:automatic-styles><style:style style:name="p" style:family="graphic"><style:graphic-properties {properties}/></style:style></office:automatic-styles><office:body><office:text><text:p><draw:frame draw:style-name="p" text:anchor-type="as-char" svg:width="1in" svg:height="1in"><draw:image xlink:href="Pictures/a.png"/></draw:frame></text:p></office:text></office:body></office:document-content>"#
    );
    let mut png = std::io::Cursor::new(Vec::new());
    image::RgbImage::new(2, 2).write_to(&mut png, image::ImageFormat::Png).unwrap();
    let mime = b"application/vnd.oasis.opendocument.text";
    let d = import(&zip_of(&[("mimetype", mime), ("content.xml", content.as_bytes()), ("Pictures/a.png", png.get_ref())])).unwrap();
    (effects(&d), d)
}

fn effects(d: &Document) -> PicFx {
    let objects = || d.body.iter().filter_map(|b| b.as_para()).flat_map(|p| p.objects.iter());
    objects().find_map(|o| if let InlineObject::Image { fx, .. } = o { Some(*fx) } else { None }).expect("a picture")
}

/// What `fx` makes of grey level `x`.
fn grey(fx: PicFx, x: f64) -> f64 {
    let (gain, black) = fx.to_vml();
    gain * (x - 127.5) + 127.5 + 255.0 * black * (1.0 + gain)
}

#[test]
fn a_pictures_colours_look_as_in_libreoffice_and_are_written() {
    // Grey levels measured on LibreOffice's drawing of a grey ramp, where it isn't black or
    // white: its straight line's slope and its value at black.
    for (properties, slope, at_black) in [
        (r#"draw:luminance="20%""#, 1.0, 51.0),
        (r#"draw:luminance="40%" draw:contrast="-40%""#, 0.603, 152.8),
        (r#"draw:luminance="30%" draw:contrast="60%""#, 2.471, -111.8),
        (r#"draw:luminance="-40%" draw:contrast="40%""#, 1.658, -186.2),
        (r#"draw:color-mode="watermark""#, 0.305, 216.4),
    ] {
        let (fx, d) = open(properties);
        for x in [100.0, 128.0, 150.0] {
            let want = slope * x + at_black;
            assert!((grey(fx, x) - want).abs() < 4.0, "{properties}: {x} is {}, not {want}", grey(fx, x));
        }
        let back = effects(&import(&export_model(&d).unwrap()).unwrap());
        assert!((grey(back, 128.0) - grey(fx, 128.0)).abs() < 3.0, "{properties}: {fx:?} became {back:?}");
    }
    let (fx, d) = open(r#"draw:image-opacity="40%""#);
    assert!((fx.opacity() - 0.4).abs() < 0.001);
    assert_eq!(effects(&import(&export_model(&d).unwrap()).unwrap()), fx);
}

#[test]
fn odd_picture_colours_are_bounded() {
    for properties in [
        r#"draw:luminance="1e30%" draw:contrast="-1e30%" draw:image-opacity="-5%""#,
        r#"draw:luminance="NaN%" draw:contrast="100%" draw:image-opacity="900%""#,
        r#"draw:luminance="-100%" draw:contrast="-100%" draw:color-mode="watermark""#,
        r#"draw:luminance="" draw:contrast="%" draw:color-mode="x""#,
    ] {
        let (fx, d) = open(properties);
        assert_eq!(fx, fx.clamped(), "{properties}");
        let _ = export_model(&d).unwrap();
    }
}
