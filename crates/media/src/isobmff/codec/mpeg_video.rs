//! MPEG-1, MPEG-2 and MPEG-4 Part 2 video sample entries. They have no [`CodecConfig`] of their own
//! (the enum is exhaustive, so a new variant could break an app's `match`): an entry stays
//! [`CodecConfig::Unknown`], and this names its codec.
//!
//! [`CodecConfig`]: super::CodecConfig
//! [`CodecConfig::Unknown`]: super::CodecConfig::Unknown

use super::parse::decoder_config;
use crate::CodecId;
use crate::isobmff::bytes::{FourCc, boxes};

/// Bytes of a visual sample entry before its child boxes (ISO/IEC 14496-12 §12.1.3).
const VISUAL_ENTRY: usize = 78;

/// The codec of an entry in `fourcc` format and its configuration, if it is one of these. `raw` is
/// the entry's payload. MPEG-1 video is [`CodecId::Mpeg2Video`], as it is in a transport stream: an
/// MPEG-2 decoder decodes it.
pub(super) fn identify(fourcc: FourCc, raw: &[u8]) -> Option<(CodecId, Vec<u8>)> {
    if &fourcc.0 == b"mp4v" {
        let esds = boxes(raw.get(VISUAL_ENTRY..)?).map_while(|b| b.ok()).find(|b| b.kind == b"esds")?;
        let config = decoder_config(esds.payload).ok()?;
        return Some((object_type(config.object_type)?, config.specific));
    }
    is_mpeg2_fourcc(&fourcc.0).then(|| (CodecId::Mpeg2Video, Vec::new()))
}

/// The video codec of an `objectTypeIndication` (ISO/IEC 14496-1, table 5).
fn object_type(oti: u8) -> Option<CodecId> {
    match oti {
        0x20 => Some(CodecId::Mpeg4Video),
        // MPEG-2 Simple, Main, SNR, Spatial, High and 4:2:2 profile, then MPEG-1
        0x60..=0x65 | 0x6A => Some(CodecId::Mpeg2Video),
        0x6C => Some(CodecId::Mjpeg),
        _ => None,
    }
}

/// Whether a QuickTime sample entry in this format holds an MPEG-2 or MPEG-1 video stream. Its
/// samples carry the sequence headers, so there is no configuration.
fn is_mpeg2_fourcc(fourcc: &[u8; 4]) -> bool {
    match fourcc {
        b"m2v1" | b"mp2v" | b"mpg2" | b"m1v1" | b"mp1v" | b"mpg1" | b"m1v " | b"AVmp" => true,
        // HDV
        [b'h', b'd', b'v', b'1'..=b'9' | b'a'] => true,
        // XDCAM EX, XDCAM HD and XDCAM HD422
        [b'x', b'd', b'v', b'1'..=b'9' | b'a'..=b'f'] | b"xdhd" | b"xdh2" => true,
        [b'x', b'd', b'5', b'1' | b'4' | b'5' | b'9' | b'a'..=b'f'] => true,
        // IMX
        [b'm', b'x', b'3'..=b'5', b'n' | b'p'] => true,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::super::{CodecConfig, SampleEntry, parse_sample_entry};
    use super::*;
    use crate::isobmff::bytes::BoxBuf;

    /// The entry in `format` with these child boxes, read from a movie's sample description.
    fn entry(format: &[u8; 4], boxes: &[u8]) -> SampleEntry {
        let payload = [&[0; VISUAL_ENTRY], boxes].concat();
        parse_sample_entry(FourCc(*format), &payload, FourCc(*b"vide"), true).unwrap()
    }

    /// An `esds` box with this object type and `DecoderSpecificInfo`.
    fn esds(oti: u8, info: &[u8]) -> Vec<u8> {
        let mut config = vec![oti, 0x11, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        if !info.is_empty() {
            config.extend([&[5, info.len() as u8], info].concat());
        }
        let es = [&[0, 1, 0, 4, config.len() as u8], config.as_slice()].concat();
        let body = [&[0, 0, 0, 0, 3, es.len() as u8], es.as_slice()].concat();
        [&(body.len() as u32 + 8).to_be_bytes(), b"esds".as_slice(), &body].concat()
    }

    #[test]
    fn mpeg_video_entries_are_named_and_written_back_unchanged() {
        let info = [0, 0, 1, 0xB3, 9];
        for (format, boxes, codec, config) in [
            (b"xd5b", vec![], CodecId::Mpeg2Video, [].as_slice()),
            (b"hdv3", vec![], CodecId::Mpeg2Video, &[]),
            (b"mx5p", vec![], CodecId::Mpeg2Video, &[]),
            (b"m2v1", vec![], CodecId::Mpeg2Video, &[]),
            (b"mp4v", esds(0x61, &info), CodecId::Mpeg2Video, &info),
            (b"mp4v", esds(0x6A, &[]), CodecId::Mpeg2Video, &[]),
            (b"mp4v", esds(0x20, &info), CodecId::Mpeg4Video, &info),
            // Another object type, no `esds`, and a format that is none of these.
            (b"mp4v", esds(0xFF, &info), CodecId::Unknown, &[]),
            (b"mp4v", vec![], CodecId::Unknown, &[]),
            (b"xdvz", vec![], CodecId::Unknown, &[]),
        ] {
            let e = entry(format, &boxes);
            assert_eq!((e.codec.codec_id(), e.codec.extradata().as_slice()), (codec, config), "{format:?}");
            assert!(matches!(&e.codec, CodecConfig::Unknown { raw, .. } if raw.ends_with(&boxes)));
            let mut out = BoxBuf::new();
            e.write(&mut out, true).unwrap();
            assert_eq!(out.buf[8..], [&[0; VISUAL_ENTRY], boxes.as_slice()].concat(), "{format:?}");
        }
    }
}
