//! Innate traits are a pure function of the entity's saved UUID. The byte
//! order, mixing constants and lane order determine existing wolves' traits.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Temperament {
    pub boldness: f32,
    pub aggressiveness: f32,
    pub conformity: f32,
    pub curiosity: f32,
}

impl Default for Temperament {
    fn default() -> Self {
        Self {
            boldness: 0.5,
            aggressiveness: 0.5,
            conformity: 0.5,
            curiosity: 0.5,
        }
    }
}

impl Temperament {
    pub fn from_uuid(uuid: u128) -> Self {
        // Fixed FNV-1a over both halves. Never advance the world's RNG.
        let bits = uuid
            .to_le_bytes()
            .into_iter()
            .fold(0xcbf2_9ce4_8422_2325_u64, |h, byte| {
                (h ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3)
            });
        let unit = |shift: u32| f32::from((bits >> shift) as u16) / f32::from(u16::MAX);
        Self {
            boldness: unit(0),
            aggressiveness: unit(16),
            conformity: unit(32),
            curiosity: unit(48),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_uuid_fixes_each_trait_across_loads_and_builds() {
        let uuid = 0x550e8400_e29b_41d4_a716_446655440000;
        let t = Temperament::from_uuid(uuid);
        assert_eq!(
            [t.boldness, t.aggressiveness, t.conformity, t.curiosity],
            [44132., 22349., 63936., 22010.].map(|n| n / 65535.)
        );
        assert_ne!(t, Temperament::from_uuid(uuid ^ 1));
        assert_ne!(t, Temperament::from_uuid(uuid ^ (1 << 127)));
    }
}
