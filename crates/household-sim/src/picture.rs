//! Pictures players bring along. The world knows only what a picture is called, how large it is
//! and that it was checked; its bytes travel beside the world, by its name, which is their hash.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fmt;

/// Pictures a household can have.
pub const MOST: usize = 12;
/// A picture's longer side in pixels, at the most.
pub const SIDE: u32 = 512;
/// A picture's bytes, at the most.
pub const BYTES: usize = 256 * 1024;

/// The first half of the SHA-256 of a picture's bytes.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct PictureId([u8; 16]);

impl PictureId {
    #[must_use]
    pub fn of(bytes: &[u8]) -> Self {
        let mut id = [0; 16];
        id.copy_from_slice(&Sha256::digest(bytes)[..16]);
        Self(id)
    }
}

impl fmt::Display for PictureId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.iter().try_for_each(|byte| write!(f, "{byte:02x}"))
    }
}

impl fmt::Debug for PictureId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "PictureId({self})")
    }
}

impl From<PictureId> for String {
    fn from(id: PictureId) -> Self {
        id.to_string()
    }
}

impl TryFrom<String> for PictureId {
    type Error = String;
    fn try_from(text: String) -> Result<Self, String> {
        let mut id = [0; 16];
        let good = text.len() == 32 && text.is_ascii();
        for (i, byte) in id.iter_mut().enumerate() {
            let digits = good.then(|| &text[2 * i..2 * i + 2]);
            let value = digits.and_then(|d| u8::from_str_radix(d, 16).ok());
            *byte = value.ok_or("not a picture's name")?;
        }
        Ok(Self(id))
    }
}

/// What the world knows of a picture.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PictureMeta {
    pub id: PictureId,
    pub name: String,
    pub width: u32,
    pub height: u32,
}

impl PictureMeta {
    /// Checks what a player says of a picture.
    ///
    /// # Errors
    ///
    /// What is wrong with it.
    pub fn check(&self) -> Result<(), String> {
        let sides = 1..=SIDE;
        if !sides.contains(&self.width) || !sides.contains(&self.height) {
            return Err(format!("{} × {} pixels", self.width, self.height));
        }
        if !crate::catalogue::plain(&self.name, 40) {
            return Err("its name".into());
        }
        Ok(())
    }

    /// Checks a picture's bytes, as they come from a file or another player: a JPEG of the game's
    /// own making, no larger than allowed and what its name says. Decoding them is left to whoever
    /// shows it.
    ///
    /// # Errors
    ///
    /// What is wrong with it.
    pub fn check_bytes(&self, bytes: &[u8]) -> Result<(), String> {
        self.check()?;
        if bytes.len() > BYTES {
            return Err(format!("the picture has {} bytes", bytes.len()));
        }
        if !bytes.starts_with(&[0xff, 0xd8, 0xff]) {
            return Err("the picture is no JPEG".into());
        }
        if PictureId::of(bytes) != self.id {
            return Err("the picture is not the one named".into());
        }
        Ok(())
    }
}

/// Pictures' bytes by their names.
pub type Album = BTreeMap<PictureId, Vec<u8>>;
