//! Pattern fills (`msofillPattern`, [MS-ODRAW] `MSOFILLTYPE`). The file has no number for a
//! pattern: it stores the 8×8 two-colour bitmap that is tiled (`fillBlip`) and its name
//! (`fillBlipName`). The model names a pattern by its DrawingML preset (`ST_PresetPatternVal`).

use crate::record::{u16_at, u32_at};

/// The rows of a pattern's bitmap, bottom row first, with a dot of the foreground colour as 0, and
/// the preset it is. Taken from files PowerPoint and Word wrote: a `.ppt` holding each pattern
/// under its name, and `.docx` drawings that give a preset with the bitmap for older programs.
const PRESETS: [(u64, &str); 41] = [
    (0xFFFF_FFF7_FFFF_FF7F, "pct5"),
    (0xFFF7_FF7F_FFF7_FF7F, "pct10"),
    (0xFFDD_FF77_FFDD_FF77, "pct20"),
    (0xDD77_DD77_DD77_DD77, "pct25"),
    (0xEE55_BB55_EE55_BB55, "pct30"),
    (0xEA55_AA55_AE55_AA55, "pct40"),
    (0xAA55_AA55_AA55_AA55, "pct50"),
    (0xAA44_AA11_AA44_AA11, "pct60"),
    (0x2288_2288_2288_2288, "pct70"),
    (0x0022_0088_0022_0088, "pct75"),
    (0x0001_0010_0001_0010, "pct80"),
    (0x8000_0000_0800_0000, "pct90"),
    (0xEEDD_BB77_EEDD_BB77, "ltDnDiag"),
    (0x77BB_DDEE_77BB_DDEE, "ltUpDiag"),
    (0x66CC_9933_66CC_9933, "dkDnDiag"),
    (0x6633_99CC_6633_99CC, "dkUpDiag"),
    (0x7CF8_F1E3_C78F_1F3E, "wdDnDiag"),
    (0x3E1F_8FC7_E3F1_F87C, "wdUpDiag"),
    (0x7777_7777_7777_7777, "ltVert"),
    (0xFFFF_FF00_FFFF_FF00, "ltHorz"),
    (0xAAAA_AAAA_AAAA_AAAA, "narVert"),
    (0xFF00_FF00_FF00_FF00, "narHorz"),
    (0x3333_3333_3333_3333, "dkVert"),
    (0xFFFF_0000_FFFF_0000, "dkHorz"),
    (0xFFFF_EEDD_BB77_FFFF, "dashDnDiag"),
    (0xFFFF_77BB_DDEE_FFFF, "dashUpDiag"),
    (0xFFFF_FFF0_FFFF_FF0F, "dashHorz"),
    (0xF7F7_F7F7_7F7F_7F7F, "dashVert"),
    (0xFBDF_FEEF_FDBF_F77F, "smConfetti"),
    (0x72F3_3F27_E4FC_CF4E, "lgConfetti"),
    (0xE7DB_BD7E_E7DB_BD7E, "zigZag"),
    (0x3FDA_E7FF_3FDA_E7FF, "wave"),
    (0x7EBD_DBE7_F7FB_FDFE, "diagBrick"),
    (0xF7F7_F700_7F7F_7F00, "horzBrick"),
    (0xAEDD_EB77_BADD_AB77, "weave"),
    (0x0F0F_0F0F_AA55_AA55, "plaid"),
    (0x7FFE_7FFF_EFF7_EFFF, "divot"),
    (0x7777_7700_7777_7700, "smGrid"),
    (0x7F7F_7F7F_7F7F_7F00, "lgGrid"),
    (0x6699_9966_6699_9966, "smCheck"),
    (0xFE7D_BBD7_EFD7_BB7D, "openDmnd"),
];

/// The patterns no file at hand has the bitmap of, by the name they are stored under.
const NAMED: [(&str, &str); 7] = [
    ("Dotted grid", "dotGrid"),
    ("Shingle", "shingle"),
    ("Trellis", "trellis"),
    ("Sphere", "sphere"),
    ("Large checker board", "lgCheck"),
    ("Dotted diamond", "dotDmnd"),
    ("Solid diamond", "solidDmnd"),
];

/// The preset a pattern fill shows, from its bitmap (a device-independent bitmap) or else its name.
pub fn preset(dib: Option<&[u8]>, name: Option<&str>) -> Option<&'static str> {
    let rows = dib.and_then(rows);
    let by_look = PRESETS.iter().find(|p| Some(p.0) == rows).map(|p| p.1);
    by_look.or_else(|| NAMED.iter().find(|n| name.is_some_and(|name| name.eq_ignore_ascii_case(n.0))).map(|n| n.1))
}

/// The rows of an 8×8 bitmap of one bit a pixel as [`PRESETS`] has them. The lighter of its two
/// colours stands for the foreground.
fn rows(dib: &[u8]) -> Option<u64> {
    let header = u32_at(dib, 0)?;
    let (width, height) = (u32_at(dib, 4)?, u32_at(dib, 8)? as i32);
    if header != 40 || width != 8 || height.unsigned_abs() != 8 || u16_at(dib, 14)? != 1 {
        return None;
    }
    let brightness = |at: usize| Some(dib.get(at..at + 3)?.iter().map(|&c| u32::from(c)).sum::<u32>());
    let foreground_is_1 = brightness(44)? > brightness(40)?;
    // Each row is one byte of pixels and three of padding.
    let mut rows = 0;
    for i in 0..8 {
        let i = if height < 0 { 7 - i } else { i };
        rows = rows << 8 | u64::from(*dib.get(48 + 4 * i)?);
    }
    Some(if foreground_is_1 { !rows } else { rows })
}
