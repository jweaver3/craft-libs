//! AV1 in an MP4 whose `moov` was written before the encoder had its header, as ffmpeg's
//! `-movflags empty_moov` does: the `av1C` is empty.

use craft_media::CodecId;
use craft_media::isobmff::{Av1Config, Brand, CodecConfig, Mp4File, Mp4Writer, SampleEntry, TrackConfig, WriteSample, WriterOptions, open};
use std::io::Cursor;

/// A sequence header of 10-bit 4:2:0 (libaom, through ffmpeg).
const HEADER: [u8; 12] = [0x0A, 0x0A, 0, 0, 0, 3, 0xB4, 0xFF, 0x73, 0x6B, 0xE5, 1];

fn file_with(sample: &[u8]) -> Mp4File {
    let mut w = Mp4Writer::new(Cursor::new(Vec::new()), WriterOptions::new(Brand::Mp4)).expect("writer");
    let t = w.add_track(TrackConfig::new(SampleEntry::av1(Av1Config::default(), 160, 120), 1000)).expect("track");
    w.write_sample(t, WriteSample { data: sample, duration: 40, composition_offset: 0, is_sync: true }).expect("sample");
    let mut bytes = w.finish().expect("finish").into_inner();
    let kind = bytes.windows(4).position(|b| b == b"av1C").expect("av1C");
    bytes[kind - 1] = 8;
    open(bytes.as_slice()).expect("open")
}

#[test]
fn the_configuration_comes_from_the_stream() {
    let file = file_with(&HEADER);
    let Some(CodecConfig::Av1(config)) = file.tracks[0].codec() else { panic!("not AV1") };
    assert!(config.high_bitdepth && config.chroma_subsampling_y);
    assert_eq!(config.config_obus, HEADER);
}

#[test]
fn the_file_opens_without_a_sequence_header() {
    let file = file_with(&[0x32, 1, 0]);
    assert_eq!(file.tracks[0].codec_params().codec, CodecId::Av1);
}
