//! What a plate's figures are checked against: the picture of a drawing, kept here byte for byte
//! under the code of its bytes, or a plain statement that there is none. A file's name says nothing
//! and is not kept. The picture stays in the data folder: only its code goes into a package.

use std::fs;
use std::io;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::model::sha256_hex;
use crate::shelf::{Part, StoreError};

/// The largest picture taken, in bytes. In base64 it still fits a request.
pub const MAX_IMAGE: usize = 11 * 1024 * 1024;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Source {
    /// Nobody has said yet.
    #[default]
    None,
    Drawing {
        sha256: String,
        bytes: usize,
        media_type: String,
        /// Pixels.
        width: u32,
        height: u32,
    },
    /// There is no drawing: a person entered the figures. The id is made when they say so.
    Manual { id: String },
}

impl Source {
    /// Whether it names something, and in the form it is written here.
    pub fn sound(&self) -> bool {
        let code =
            |s: &str, long: usize| s.len() == long && s.bytes().all(|b| b.is_ascii_hexdigit());
        match self {
            Source::None => false,
            Source::Drawing {
                sha256, media_type, ..
            } => code(sha256, 64) && ["image/png", "image/jpeg"].contains(&media_type.as_str()),
            Source::Manual { id } => id.strip_prefix("manual-").is_some_and(|c| code(c, 8)),
        }
    }

    /// In words, for the list of changes.
    pub fn words(&self) -> String {
        match self {
            Source::None => "chưa có nguồn".into(),
            Source::Drawing { sha256, .. } => {
                format!("ảnh {}", sha256.chars().take(12).collect::<String>())
            }
            Source::Manual { id } => format!("nhập tay, mã {id}"),
        }
    }
}

/// `text` out of base64, as RFC 4648 writes it, padding and all.
pub fn from_base64(text: &str) -> Option<Vec<u8>> {
    let value = |b: u8| {
        Some(u32::from(match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        }))
    };
    let bytes = text.as_bytes();
    if !bytes.len().is_multiple_of(4) {
        return None;
    }
    let mut out = Vec::with_capacity(bytes.len() / 4 * 3);
    let last = bytes.len() / 4;
    for (k, four) in bytes.chunks(4).enumerate() {
        let pad = four.iter().rev().take_while(|b| **b == b'=').count();
        if pad > 2 || (pad > 0 && k + 1 != last) {
            return None;
        }
        let mut n = 0;
        for b in &four[..4 - pad] {
            n = n << 6 | value(*b)?;
        }
        n <<= 6 * pad;
        // What the padding cuts off must be nothing, or two texts would give the same bytes.
        if n & ((1 << (8 * pad)) - 1) != 0 {
            return None;
        }
        out.extend_from_slice(&n.to_be_bytes()[1..4 - pad]);
    }
    Some(out)
}

/// What kind of picture `b` is and its size in pixels, from its own bytes.
fn picture(b: &[u8]) -> Option<(&'static str, u32, u32)> {
    let be = |at: usize, n: usize| {
        let part = b.get(at..at + n)?;
        Some(part.iter().fold(0u32, |v, x| v << 8 | u32::from(*x)))
    };
    if b.starts_with(b"\x89PNG\r\n\x1a\n") && b.get(12..16) == Some(b"IHDR") {
        return Some(("image/png", be(16, 4)?, be(20, 4)?));
    }
    if !b.starts_with(b"\xff\xd8\xff") {
        return None;
    }
    // A JPEG is a row of marked parts, each with its length; one of them gives the size.
    let mut at = 2;
    loop {
        if b.get(at) != Some(&0xff) {
            return None;
        }
        let mark = *b.get(at + 1)?;
        match mark {
            0xff => at += 1,
            0xc0..=0xcf if ![0xc4, 0xc8, 0xcc].contains(&mark) => {
                return Some(("image/jpeg", be(at + 7, 2)?, be(at + 5, 2)?));
            }
            0xd9 | 0xda => return None,
            _ => at += 2 + usize::try_from(be(at + 2, 2)?).ok()?,
        }
    }
}

/// The pictures kept in the data folder.
pub struct Drawings(Part);

impl Drawings {
    pub fn new(part: Part) -> Drawings {
        Drawings(part)
    }

    fn path(&self, sha256: &str) -> Option<PathBuf> {
        let code = sha256.len() == 64 && sha256.bytes().all(|b| b.is_ascii_hexdigit());
        code.then(|| self.0.dir.join(sha256))
    }

    /// What `bytes` are, or why they cannot be the picture of a drawing.
    pub fn read(bytes: &[u8]) -> Result<Source, &'static str> {
        if bytes.len() > MAX_IMAGE {
            return Err("Ảnh lớn quá 11 MB.");
        }
        let Some((media_type, width, height)) = picture(bytes) else {
            return Err("Tệp không phải ảnh PNG hoặc JPEG đọc được.");
        };
        if !(1..=20_000).contains(&width) || !(1..=20_000).contains(&height) {
            return Err("Ảnh có cỡ không dùng được.");
        }
        Ok(Source::Drawing {
            sha256: sha256_hex(bytes),
            bytes: bytes.len(),
            media_type: media_type.into(),
            width,
            height,
        })
    }

    /// Keeps the picture `sha256` of these `bytes`, where it is not kept already.
    pub fn keep(&self, sha256: &str, bytes: &[u8]) -> Result<(), StoreError> {
        let path = self.path(sha256);
        let path = path.ok_or_else(|| io::Error::from(io::ErrorKind::InvalidFilename))?;
        if self.get(sha256).is_some() {
            return Ok(());
        }
        fs::create_dir_all(&self.0.dir)?;
        // What has its name and is not what the name says, it takes the place of.
        let had = fs::read(&path).ok();
        match self.0.write(&path, bytes, had.as_deref(), None) {
            // The same picture was brought twice at once, or by another program meanwhile.
            Err(StoreError::Outside(_)) if self.get(sha256).is_some() => Ok(()),
            done => done,
        }
    }

    /// The picture `sha256`, if it is here and still what its code says.
    pub fn get(&self, sha256: &str) -> Option<Vec<u8>> {
        let bytes = fs::read(self.path(sha256)?).ok()?;
        (sha256_hex(&bytes) == sha256).then_some(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_comes_back_as_it_went() {
        for n in 0..40usize {
            let bytes: Vec<u8> = (0..n).map(|k| (k * 37 + n) as u8).collect();
            let text = crate::server::base64(&bytes);
            assert_eq!(from_base64(&text), Some(bytes), "{text}");
        }
        for bad in [
            "A", "AAA", "A===", "Zg==Zg==", "Zh==", "Zm9=", "Zm9v\n", "Zm-v",
        ] {
            assert_eq!(from_base64(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_picture_says_itself_what_it_is() {
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        png.extend([0, 0, 4, 176, 0, 0, 3, 32]);
        assert_eq!(picture(&png), Some(("image/png", 1200, 800)));
        // A comment of two bytes, then the frame: 8 bits, 480 high, 640 wide.
        let jpeg = b"\xff\xd8\xff\xfe\0\x04hi\xff\xc0\0\x0b\x08\x01\xe0\x02\x80\x01\x01\x11\0";
        assert_eq!(picture(jpeg), Some(("image/jpeg", 640, 480)));
        for bad in [
            &b""[..],
            b"\x89PNG\r\n\x1a\n",
            b"GIF89a\x01\0\x01\0",
            b"<svg xmlns='http://www.w3.org/2000/svg'/>",
            b"\xff\xd8\xff\xd9",
            b"\xff\xd8\xff\xfe\0",
        ] {
            assert_eq!(picture(bad), None);
        }
    }
}
