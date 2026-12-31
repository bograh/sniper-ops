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
    /// A fresh generator for `stream`. Same seed and stream, same sequence, on the same build and dependency set.
    pub fn stream(self, stream: Stream) -> ChaCha8Rng {
        let mut r = ChaCha8Rng::seed_from_u64(self.0);
        r.set_stream(stream as u64);
        r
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

    #[test]
    fn wind_stream_output_is_pinned() {
        let mut r = MissionSeed(1).stream(Stream::Wind);
        assert_eq!(
            [r.random::<u64>(), r.random::<u64>()],
            [16166618085559792950, 12594345941331415253]
        );
    }

    #[test]
    fn first_draws_of_all_streams_are_distinct() {
        use Stream::*;
        let firsts: std::collections::HashSet<u64> = [Layout, Wind, Spawns, Ai, Weapon, Effects]
            .into_iter()
            .map(|s| MissionSeed(42).stream(s).random())
            .collect();
        assert_eq!(firsts.len(), 6);
    }
}
