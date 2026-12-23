//! CAF: the audio between the encoder's priming and the remainder, on the speakers the file names.

use craft_audio::alac;
use craft_audio::craft_media::isobmff;
use craft_audio::{AudioBuffer, ChannelLayout, CodecId, DecodeOptions, Decoder, EncodeFormat, EncodeOptions, Speaker, decode, encode, probe};

fn chunk(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
    [&kind[..], &(body.len() as i64).to_be_bytes(), body].concat()
}

/// A CAF file of 48 kHz audio: `desc` with the given format, flags, bytes and frames a packet, channels and bits, then
/// `chunks`.
fn caf(format: &[u8; 4], fields: [u32; 5], chunks: &[Vec<u8>]) -> Vec<u8> {
    let mut desc = [&48_000f64.to_be_bytes()[..], format].concat();
    desc.extend(fields.iter().flat_map(|v| v.to_be_bytes()));
    [b"caff\0\x01\0\0".to_vec(), chunk(b"desc", &desc), chunks.concat()].concat()
}

/// An integer in a packet table: seven bits a byte, the highest first, and the top bit set on all but the last.
fn varint(n: usize) -> Vec<u8> {
    let mut out = vec![(n & 0x7F) as u8];
    let mut rest = n >> 7;
    while rest > 0 {
        out.insert(0, (rest & 0x7F) as u8 | 0x80);
        rest >>= 7;
    }
    out
}

/// A tone in each channel.
fn tones(channels: usize, frames: usize) -> AudioBuffer {
    let tone = |c: usize| (0..frames).map(|i| (i as f32 * (0.03 + 0.02 * c as f32)).sin() * 0.4).collect();
    AudioBuffer { sample_rate: 48_000, channels: (0..channels).map(tone).collect() }
}

/// The packets of the M4A file `m4a` in a CAF file, with what its edit list trims in the packet table.
fn caf_of(m4a: &[u8]) -> Vec<u8> {
    let file = isobmff::open(m4a).unwrap();
    let track = &file.tracks[0];
    let params = track.codec_params();
    let packets: Vec<Vec<u8>> = (0..track.samples.len()).map(|i| file.read_sample(m4a, 0, i).unwrap()).collect();
    let (format, per_packet, cookie) = if params.codec == CodecId::Aac {
        let asc = [&[5, params.extradata.len() as u8][..], &params.extradata].concat();
        let config = [&[4, 13 + asc.len() as u8, 0x40, 0x15][..], &[0; 11], &asc].concat();
        (b"aac ", 1024, [&[3, 6 + config.len() as u8, 0, 0, 0][..], &config, &[6, 1, 2]].concat())
    } else {
        (b"alac", 4096, params.extradata)
    };
    let valid = probe(m4a, None).unwrap().frames;
    let priming = track.edits.first().map_or(0, |e| e.media_time.max(0));
    let remainder = packets.len() as i64 * per_packet - valid as i64 - priming;
    let mut table = [(packets.len() as i64).to_be_bytes(), (valid as i64).to_be_bytes()].concat();
    table.extend([priming as i32, remainder as i32].iter().flat_map(|v| v.to_be_bytes()));
    table.extend(packets.iter().flat_map(|p| varint(p.len())));
    let data = [vec![0; 4], packets.concat()].concat();
    // An app finishes a file by adding the table after the audio.
    caf(
        format,
        [0, 0, per_packet as u32, u32::from(params.channels.unwrap()), 0],
        &[chunk(b"kuki", &cookie), chunk(b"data", &data), chunk(b"pakt", &table)],
    )
}

/// M4A has the same packets and trimming, read by the MP4 reader.
#[test]
fn aac_and_alac_in_caf_decode_as_they_do_in_m4a() {
    for (format, channels) in
        [(EncodeFormat::Aac, 2), (EncodeFormat::Alac, 2), (EncodeFormat::Alac, 4), (EncodeFormat::Alac, 7), (EncodeFormat::Alac, 8)]
    {
        let name = format!("{format:?} with {channels} channels");
        // ALAC's own layout for the channel count: four are L R C Cs.
        let layout = ChannelLayout::from_mask(alac::channel_mask(channels as u8));
        let m4a = encode(&tones(channels, 20_000), &EncodeOptions::new(format).with_layout(layout)).unwrap();
        let caf = caf_of(&m4a);
        let ((want_info, want), (info, got)) = (decode(&m4a, None).unwrap(), decode(&caf, None).unwrap());
        assert!(got.channels == want.channels, "{name}: {} frames, not the {} of the M4A", got.frames(), want.frames());
        assert_eq!((info.layout, info.frames), (want_info.layout, want_info.frames), "{name}");
        assert_eq!(probe(&caf, None).unwrap().frames, want.frames() as u64, "{name}");
        let mut d = Decoder::from_bytes(&caf, None, &DecodeOptions::default()).unwrap();
        for target in [12_345, 0, 700, want.frames() - 1] {
            assert_eq!(d.seek(target as u64).unwrap(), target as u64, "{name}");
            let block = d.next_block().unwrap().unwrap();
            for (c, (got, want)) in block.channels.iter().zip(&want.channels).enumerate() {
                let close = got.iter().zip(&want[target..]).all(|(a, b)| (a - b).abs() < 1e-3);
                assert!(!got.is_empty() && close, "{name}: channel {c} after a seek to {target}");
            }
        }
    }
}

/// 16-bit little-endian PCM of one frame, channel `c` at `c + 1`, with the `chan` chunk `layout`.
fn pcm(channels: u32, layout: Option<Vec<u8>>) -> Vec<u8> {
    let samples = [vec![0; 4], (1..=channels as i16).flat_map(i16::to_le_bytes).collect()].concat();
    let layout = layout.map(|l| chunk(b"chan", &l)).unwrap_or_default();
    caf(b"lpcm", [2, channels * 2, 1, channels, 16], &[layout, chunk(b"data", &samples)])
}

#[test]
fn a_caf_file_names_the_speakers_of_its_channels() {
    use Speaker::{BackCenter, BackLeft, BackRight, FrontCenter, FrontLeft, FrontRight, SideLeft, SideRight};
    let layout = |tag: u32, bitmap: u32, labels: &[u32]| {
        let mut out: Vec<u8> = [tag, bitmap, labels.len() as u32].iter().flat_map(|v| v.to_be_bytes()).collect();
        for label in labels {
            out.extend([&label.to_be_bytes()[..], &[0; 16]].concat());
        }
        Some(out)
    };
    let named = |file: &[u8]| probe(file, None).unwrap().layout.speakers();
    // L R C Cs, L R Ls Rs and L R C Ls Rs by their tags.
    assert_eq!(named(&pcm(4, layout(115 << 16 | 4, 0, &[]))), [FrontLeft, FrontRight, FrontCenter, BackCenter]);
    assert_eq!(named(&pcm(4, layout(132 << 16 | 4, 0, &[]))), [FrontLeft, FrontRight, BackLeft, BackRight]);
    assert_eq!(named(&pcm(5, layout(117 << 16 | 5, 0, &[]))), [FrontLeft, FrontRight, FrontCenter, BackLeft, BackRight]);
    // A bitmap, and a list of labels.
    assert_eq!(named(&pcm(4, layout(1 << 16, 0x603, &[]))), [FrontLeft, FrontRight, SideLeft, SideRight]);
    assert_eq!(named(&pcm(3, layout(0, 0, &[1, 2, 9]))), [FrontLeft, FrontRight, BackCenter]);
    // C L R is not WAV order, and four channels without a layout have none: no speaker is better than a wrong one.
    for file in [pcm(3, layout(114 << 16 | 3, 0, &[])), pcm(3, layout(0, 0, &[3, 1, 2])), pcm(4, None)] {
        assert_eq!(named(&file), []);
    }
    assert_eq!(probe(&pcm(2, None), None).unwrap().layout, ChannelLayout::STEREO);
}

/// A recording cut off before its size was written says -1, and one cut off in the middle holds less than it says.
#[test]
fn a_caf_file_without_an_end_decodes_to_its_last_frame() {
    let whole = pcm(2, None);
    let size_at = whole.windows(4).position(|w| w == b"data").unwrap() + 4;
    for size in [-1i64, 1 << 40] {
        let mut file = whole.clone();
        file[size_at..size_at + 8].copy_from_slice(&size.to_be_bytes());
        assert_eq!(decode(&file, None).unwrap().1.channels, decode(&whole, None).unwrap().1.channels);
    }
    let m4a = encode(&tones(2, 20_000), &EncodeOptions::new(EncodeFormat::Alac)).unwrap();
    let caf = caf_of(&m4a);
    for end in (0..caf.len()).step_by(97) {
        if let Ok((info, buf)) = decode(&caf[..end], None) {
            assert!(buf.frames() as u64 == info.frames && buf.frames() < 20_000, "cut at {end}");
        }
    }
}
