use eddie_core::{
    languages::Encoding::*,
    positions::{Lines, Point},
};

#[test]
fn ls4_precise_boundaries_for_utf8_utf16_and_utf32() {
    let text = "a🍎中e\u{301}\r\nline\rlast\n";
    let lines = Lines::new(text).unwrap();
    for (encoding, sizes) in [
        (Utf8, [0, 1, 5, 8, 9, 11]),
        (Utf16, [0, 1, 3, 4, 5, 6]),
        (Utf32, [0, 1, 2, 3, 4, 5]),
    ] {
        for (byte, character) in [0, 1, 5, 8, 9, 11].into_iter().zip(sizes) {
            let point = Point { line: 0, character };
            assert_eq!(lines.offset(text, point, encoding).unwrap(), byte);
            assert_eq!(lines.point(text, byte, encoding).unwrap(), point);
        }
        assert_eq!(
            lines.point(text, 13, encoding).unwrap(),
            Point {
                line: 1,
                character: 0
            }
        );
        assert_eq!(
            lines.point(text, text.len(), encoding).unwrap(),
            Point {
                line: 3,
                character: 0
            }
        );
        assert!(lines.point(text, 12, encoding).is_err());
        assert!(lines
            .offset(
                text,
                Point {
                    line: 5,
                    character: 0
                },
                encoding
            )
            .is_err());
    }
    for encoding in [Utf8, Utf16] {
        assert!(lines
            .offset(
                text,
                Point {
                    line: 0,
                    character: 2
                },
                encoding
            )
            .is_err())
    }
    assert!(lines.point(text, 3, Utf8).is_err());
}
