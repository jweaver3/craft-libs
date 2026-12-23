use craft_audio::{DecodeOptions, Decoder, adpcm::ms, decode};

/// A Microsoft ADPCM WAV of `samples` (interleaved).
fn ms_adpcm_wav(samples: &[i16], channels: u16, block: u16) -> Vec<u8> {
    const COEFFICIENTS: [(i16, i16); 7] = [(256, 0), (512, -256), (0, 0), (192, 64), (240, 0), (460, -208), (392, -232)];
    let data = ms::encode(samples, channels.into(), block.into()).unwrap();
    let per_block = ms::samples_per_block(block.into(), channels.into()).unwrap() as u16;
    let mut out = b"RIFF\0\0\0\0WAVEfmt \x32\0\0\0\x02\0".to_vec();
    out.extend(channels.to_le_bytes());
    out.extend([44_100u32, 44_100 * u32::from(block) / u32::from(per_block)].map(u32::to_le_bytes).concat());
    out.extend([block, 4, 32, per_block, 7].map(u16::to_le_bytes).concat());
    out.extend(COEFFICIENTS.iter().flat_map(|c| [c.0.to_le_bytes(), c.1.to_le_bytes()].concat()));
    out.extend(b"data");
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(data);
    let size = out.len() as u32 - 8;
    out[4..8].copy_from_slice(&size.to_le_bytes());
    out
}

#[test]
fn a_seek_in_an_adpcm_wav_continues_at_its_frame() {
    let samples: Vec<i16> = (0..20_000).map(|i| ((f64::from(i) * 0.07).sin() * 9000.0) as i16).collect();
    let file = ms_adpcm_wav(&samples, 2, 1024);
    let (info, whole) = decode(&file, Some("wav")).unwrap();
    let mut dec = Decoder::from_bytes(&file, Some("wav"), &DecodeOptions::default()).unwrap();
    // Forward, back into an earlier block, to the start, and into the last block.
    for frame in [5_000, 1_500, 0, info.frames - 3] {
        assert_eq!(dec.seek(frame).unwrap(), frame);
        let mut rest = vec![Vec::new(); whole.channels.len()];
        while let Some(block) = dec.next_block().unwrap() {
            for (all, new) in rest.iter_mut().zip(block.channels) {
                all.extend(new);
            }
        }
        for (got, want) in rest.iter().zip(&whole.channels) {
            assert!(got[..] == want[frame as usize..], "after a seek to {frame}: {} frames of {}", got.len(), want.len() - frame as usize);
        }
    }
}
