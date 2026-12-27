/// An ICC v2 sRGB display profile built from the IEC 61966-2-1 primaries and transfer curve.
pub fn srgb_icc() -> Vec<u8> {
    fn tag(sig: &[u8; 4], body: &[u8]) -> Vec<u8> {
        let mut t = sig.to_vec();
        t.extend([0; 4]);
        t.extend(body);
        while !t.len().is_multiple_of(4) {
            t.push(0);
        }
        t
    }
    let fixed = |v: f64| ((v * 65536.0).round() as i32).to_be_bytes();
    let xyz = |x, y, z| tag(b"XYZ ", &[fixed(x), fixed(y), fixed(z)].concat());
    let text = |s: &str| [s.as_bytes(), &[0]].concat();
    let mut desc = (text("sRGB IEC61966-2.1").len() as u32)
        .to_be_bytes()
        .to_vec();
    desc.extend(text("sRGB IEC61966-2.1"));
    desc.extend([0; 8 + 2 + 1 + 67]);
    let mut curve = 1024u32.to_be_bytes().to_vec();
    for i in 0..1024 {
        let x = i as f64 / 1023.0;
        let y = if x <= 0.04045 {
            x / 12.92
        } else {
            ((x + 0.055) / 1.055).powf(2.4)
        };
        curve.extend(((y * 65535.0).round() as u16).to_be_bytes());
    }
    let tags: [(&[u8; 4], Vec<u8>); 7] = [
        (b"desc", tag(b"desc", &desc)),
        (b"cprt", tag(b"text", &text("No copyright, use freely"))),
        (b"wtpt", xyz(0.9642, 1.0, 0.8249)),
        (b"rXYZ", xyz(0.4360747, 0.2225045, 0.0139322)),
        (b"gXYZ", xyz(0.3850649, 0.7168786, 0.0971045)),
        (b"bXYZ", xyz(0.1430804, 0.0606169, 0.7141733)),
        (b"rTRC", tag(b"curv", &curve)),
    ];
    let mut table = 9u32.to_be_bytes().to_vec();
    let mut data: Vec<u8> = Vec::new();
    let start = 128 + 4 + 9 * 12;
    let mut entry = |sig: &[u8], at: usize, len: usize| {
        table.extend(sig);
        table.extend((at as u32).to_be_bytes());
        table.extend((len as u32).to_be_bytes());
    };
    for (sig, body) in &tags {
        let at = start + data.len();
        entry(*sig, at, body.len());
        if *sig == b"rTRC" {
            entry(b"gTRC", at, body.len());
            entry(b"bTRC", at, body.len());
        }
        data.extend(body);
    }
    let size = start + data.len();
    let mut out = Vec::with_capacity(size);
    out.extend((size as u32).to_be_bytes());
    out.extend([0; 4]);
    out.extend(0x0210_0000u32.to_be_bytes());
    out.extend(b"mntrRGB XYZ ");
    for v in [2026u16, 1, 1, 0, 0, 0] {
        out.extend(v.to_be_bytes());
    }
    out.extend(b"acsp");
    out.extend([0; 28]);
    out.extend([fixed(0.9642), fixed(1.0), fixed(0.8249)].concat());
    out.resize(128, 0);
    out.extend(table);
    out.extend(data);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn icc_table(icc: &[u8]) -> Vec<([u8; 4], usize, usize)> {
        let word = |at: usize| u32::from_be_bytes(icc[at..at + 4].try_into().unwrap()) as usize;
        (0..word(128))
            .map(|i| {
                let e = 132 + 12 * i;
                (icc[e..e + 4].try_into().unwrap(), word(e + 4), word(e + 8))
            })
            .collect()
    }

    fn s15(bytes: &[u8]) -> f64 {
        i32::from_be_bytes(bytes.try_into().unwrap()) as f64 / 65536.0
    }

    #[test]
    fn icc_profile_is_well_formed() {
        let icc = srgb_icc();
        assert_eq!(
            u32::from_be_bytes(icc[..4].try_into().unwrap()) as usize,
            icc.len()
        );
        assert_eq!(&icc[12..20], b"mntrRGB ");
        assert_eq!(&icc[36..40], b"acsp");
        assert_eq!(u32::from_be_bytes(icc[128..132].try_into().unwrap()), 9);
    }

    /// REQ-PDA-20: the embedded sRGB profile has well-formed tags with the expected types and sizes.
    #[test]
    fn srgb_icc_tag_table_points_to_typed_bodies() {
        let icc = srgb_icc();
        let table = icc_table(&icc);
        let expected = [
            (b"desc", b"desc"),
            (b"cprt", b"text"),
            (b"wtpt", b"XYZ "),
            (b"rXYZ", b"XYZ "),
            (b"gXYZ", b"XYZ "),
            (b"bXYZ", b"XYZ "),
            (b"rTRC", b"curv"),
            (b"gTRC", b"curv"),
            (b"bTRC", b"curv"),
        ];
        assert_eq!(table.len(), expected.len());
        for ((sig, at, len), (want_sig, want_type)) in table.iter().zip(expected) {
            assert_eq!(sig, want_sig);
            assert_eq!(&icc[*at..*at + 4], want_type);
            assert_eq!(&icc[*at + 4..*at + 8], [0u8; 4]);
            assert_eq!(len % 4, 0);
            assert!(at + len <= icc.len());
        }
        assert_eq!(table[0].2, 108);
    }

    /// REQ-PDA-20: the sRGB primaries, white point and transfer curve hold the IEC 61966-2-1 values.
    #[test]
    fn srgb_icc_colorants_and_curve_match_iec_61966() {
        let icc = srgb_icc();
        let table = icc_table(&icc);
        let body = |sig: &[u8; 4]| {
            let (_, at, len) = table.iter().find(|(s, _, _)| s == sig).unwrap();
            &icc[*at..*at + *len]
        };
        let xyz = |sig: &[u8; 4]| {
            let b = body(sig);
            [s15(&b[8..12]), s15(&b[12..16]), s15(&b[16..20])]
        };
        let close =
            |got: [f64; 3], want: [f64; 3]| got.iter().zip(want).all(|(g, w)| (g - w).abs() < 1e-4);
        assert!(close(xyz(b"wtpt"), [0.9642, 1.0, 0.8249]));
        assert!(close(xyz(b"rXYZ"), [0.4360747, 0.2225045, 0.0139322]));
        assert!(close(xyz(b"gXYZ"), [0.3850649, 0.7168786, 0.0971045]));
        assert!(close(xyz(b"bXYZ"), [0.1430804, 0.0606169, 0.7141733]));
        let curve = body(b"rTRC");
        assert_eq!(u32::from_be_bytes(curve[8..12].try_into().unwrap()), 1024);
        for i in 0..1024 {
            let x = i as f64 / 1023.0;
            let y = if x <= 0.04045 {
                x / 12.92
            } else {
                ((x + 0.055) / 1.055).powf(2.4)
            };
            assert_eq!(
                &curve[12 + 2 * i..14 + 2 * i],
                ((y * 65535.0).round() as u16).to_be_bytes()
            );
        }
    }
}
