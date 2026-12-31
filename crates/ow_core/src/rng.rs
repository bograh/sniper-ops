//! Seeded randomness. Each subsystem draws from its own stream so adding a
//! random call in one (say, AI) never shifts the numbers another (wind) sees.

use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

/// Independent random streams within one mission.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u64)]
pub enum Stream {
    Layout = 1,
    Wind = 2,
    Spawns = 3,
    Ai = 4,
    Weapon = 5,
    Effects = 6,
}

/// Seeds every stream of a mission from one mission seed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MissionSeed(pub u64);

impl MissionSeed {
    /// A fresh generator for `stream`. Same seed and stream, same sequence, every run.
    pub fn stream(self, stream: Stream) -> ChaCha8Rng {
        let mixed = self.0 ^ (stream as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        ChaCha8Rng::seed_from_u64(mixed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::RngExt;

    fn draw(seed: u64, stream: Stream) -> Vec<u32> {
        let mut r = MissionSeed(seed).stream(stream);
        (0..8).map(|_| r.random()).collect()
    }

    #[test]
    fn same_seed_same_sequence() {
        assert_eq!(draw(7, Stream::Wind), draw(7, Stream::Wind));
    }

    #[test]
    fn streams_and_seeds_differ() {
        assert_ne!(draw(7, Stream::Wind), draw(7, Stream::Ai));
        assert_ne!(draw(7, Stream::Wind), draw(8, Stream::Wind));
    }
}
