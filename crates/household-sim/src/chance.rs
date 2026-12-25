//! The simulation's only randomness, and the hash of its state, on the owner's hash kernels.

use hash_kernels::splitmix64;
use serde::{Deserialize, Serialize};

/// A stream of chance fixed by its seed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Chance {
    key: u64,
    drawn: u64,
}

impl Chance {
    #[must_use]
    pub fn new(seed: u64) -> Self {
        Self {
            key: splitmix64(seed ^ 0x686f_7573_6568_6f6c),
            drawn: 0,
        }
    }

    pub fn word(&mut self) -> u64 {
        self.drawn += 1;
        splitmix64(self.key ^ self.drawn)
    }

    /// A number in `0..count`; 0 for no count.
    pub fn below(&mut self, count: i32) -> i32 {
        if count <= 0 {
            return 0;
        }
        ((u128::from(self.word()) * count as u128) >> 64) as i32
    }

    /// A number in `low..=high`.
    pub fn between(&mut self, low: i32, high: i32) -> i32 {
        low + self.below(high - low + 1)
    }

    /// True `percent` times in a hundred.
    pub fn percent(&mut self, percent: i32) -> bool {
        self.below(100) < percent
    }

    pub fn pick<'a, T>(&mut self, from: &'a [T]) -> Option<&'a T> {
        from.get(self.below(from.len() as i32) as usize)
    }

    pub fn shuffle<T>(&mut self, list: &mut [T]) {
        for i in (1..list.len()).rev() {
            list.swap(i, self.below(i as i32 + 1) as usize);
        }
    }
}

/// Folds bytes into 64 bits.
#[must_use]
pub fn hash(bytes: &[u8]) -> u64 {
    let mut state = splitmix64(bytes.len() as u64);
    for chunk in bytes.chunks(8) {
        let mut word = [0; 8];
        word[..chunk.len()].copy_from_slice(chunk);
        state = splitmix64(state ^ u64::from_le_bytes(word));
    }
    state
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chance_is_the_seeds_alone_and_stays_in_bounds() {
        let (mut a, mut b) = (Chance::new(4), Chance::new(4));
        let mut seen = [0; 6];
        for _ in 0..600 {
            let drawn = a.between(-1, 4);
            assert_eq!(drawn, b.between(-1, 4));
            seen[(drawn + 1) as usize] += 1;
        }
        assert!(seen.iter().all(|&n| n > 60), "{seen:?}");
        assert_ne!(Chance::new(5).word(), Chance::new(4).word());
    }

    #[test]
    fn the_hash_sees_every_byte() {
        assert_ne!(hash(b"home"), hash(b"home\0"));
        assert_ne!(hash(b"home"), hash(b"hone"));
    }
}
