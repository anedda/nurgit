//! File names that are not valid UTF-8 (Linux allows any bytes) travel through the program as `String`s,
//! because they go to the UI as JSON and come back unchanged.
//!
//! Every byte that is not part of a valid UTF-8 sequence becomes one character of a private-use block
//! (`U+10F700 + byte`); [`decode`] turns it back into the exact bytes. To keep the mapping one-to-one,
//! a real character of that block is escaped byte by byte as well, so that no two names share a string.
//! A normal name is left untouched: encoding and decoding it changes nothing.

use std::ffi::OsString;

const BASE: u32 = 0x10_F700;

fn escape(b: u8) -> char {
    char::from_u32(BASE + b as u32).expect("inside the private-use plane")
}

fn is_escape(c: char) -> bool {
    (BASE..BASE + 0x100).contains(&(c as u32))
}

/// The bytes of a name, as a string that [`decode`] gives back exactly.
pub fn encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len());
    let mut rest = bytes;
    while !rest.is_empty() {
        match std::str::from_utf8(rest) {
            Ok(valid) => {
                push_valid(&mut out, valid);
                break;
            }
            Err(e) => {
                let (good, bad) = rest.split_at(e.valid_up_to());
                push_valid(
                    &mut out,
                    std::str::from_utf8(good).expect("checked by valid_up_to"),
                );
                let skip = e.error_len().unwrap_or(bad.len());
                out.extend(bad[..skip].iter().map(|&b| escape(b)));
                rest = &bad[skip..];
            }
        }
    }
    out
}

fn push_valid(out: &mut String, s: &str) {
    for c in s.chars() {
        if is_escape(c) {
            let mut buf = [0u8; 4];
            out.extend(c.encode_utf8(&mut buf).bytes().map(escape));
        } else {
            out.push(c);
        }
    }
}

/// The exact bytes of a name encoded with [`encode`].
pub fn decode(s: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len());
    for c in s.chars() {
        if is_escape(c) {
            out.push((c as u32 - BASE) as u8);
        } else {
            let mut buf = [0u8; 4];
            out.extend_from_slice(c.encode_utf8(&mut buf).as_bytes());
        }
    }
    out
}

/// The name as the operating system wants it (for arguments and for opening the file).
#[cfg(unix)]
pub fn to_os(s: &str) -> OsString {
    use std::os::unix::ffi::OsStringExt;
    OsString::from_vec(decode(s))
}

/// Git for Windows prints names in UTF-8 and Windows names are UTF-16: there are no stray bytes to restore.
#[cfg(not(unix))]
pub fn to_os(s: &str) -> OsString {
    OsString::from(String::from_utf8_lossy(&decode(s)).into_owned())
}

/// `prefix` followed by the name, as one argument (`HEAD:`, `:2:`...).
pub fn spec(prefix: &str, name: &str) -> OsString {
    let mut out = OsString::from(prefix);
    out.push(to_os(name));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normal_names_do_not_change() {
        for n in [
            "a.txt",
            "dir with space/ünï cödé.txt",
            "日本語/ファイル",
            "emoji 🎉.md",
            "",
        ] {
            assert_eq!(encode(n.as_bytes()), n);
            assert_eq!(decode(n), n.as_bytes());
        }
    }

    #[test]
    fn stray_bytes_round_trip() {
        let cases: &[&[u8]] = &[
            b"caf\xe9.txt",            // Latin-1 é
            b"\xff\xfe",               // nothing valid
            b"ok/\xc3",                // truncated sequence at the end
            b"\xe3\x81 ok",            // truncated in the middle
            b"a\xf0\x9f\x8e\x89b\x80", // valid emoji, then a lone continuation byte
            b"\xed\xa0\x80",           // a surrogate, invalid in UTF-8
        ];
        for &c in cases {
            let s = encode(c);
            assert_eq!(decode(&s), c, "{c:?}");
        }
    }

    #[test]
    fn a_real_character_of_the_escape_block_is_not_mistaken_for_a_byte() {
        let real = char::from_u32(BASE + 0xE9).unwrap().to_string();
        let stray = [0xE9u8];
        assert_ne!(encode(real.as_bytes()), encode(&stray));
        assert_eq!(decode(&encode(real.as_bytes())), real.as_bytes());
        assert_eq!(decode(&encode(&stray)), stray);
    }

    #[test]
    fn every_byte_value_round_trips() {
        let all: Vec<u8> = (0..=255).collect();
        assert_eq!(decode(&encode(&all)), all);
    }

    #[cfg(unix)]
    #[test]
    fn spec_joins_prefix_and_bytes() {
        use std::os::unix::ffi::OsStrExt;
        let s = spec(":2:", &encode(b"x\xe9"));
        assert_eq!(s.as_bytes(), b":2:x\xe9");
    }
}
