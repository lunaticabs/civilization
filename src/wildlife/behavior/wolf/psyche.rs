//! Internal drives have inertia. They change the odds and movement parameters,
//! but never issue navigation commands or bypass a safety check.
use super::{Surroundings, THINK_INTERVAL, Temperament};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Psyche {
    pub fear: f32,
    pub aggression: f32,
    pub fatigue: f32,
    pub interest: f32,
}

impl Psyche {
    pub fn advance(
        &mut self,
        ticks: i64,
        traits: Temperament,
        hunting: bool,
        defending: bool,
        running: bool,
    ) {
        let dt = ticks as f32;
        let desired = if defending {
            1.
        } else if hunting {
            0.25 + 0.5 * traits.aggressiveness
        } else {
            0.
        };
        self.aggression += (desired - self.aggression).clamp(-0.01 * dt, 0.02 * dt);
        self.interest =
            (self.interest + dt * if hunting || defending { 0.025 } else { -0.01 }).clamp(0., 1.);
        self.fatigue = (self.fatigue + dt * if running { 0.008 } else { -0.005 }).clamp(0., 1.);
        self.fear = (self.fear - 0.01 * dt).max(0.);
    }

    pub fn panicked(&self) -> bool {
        self.fear > 0.6
    }

    pub fn reluctant(&self) -> bool {
        self.panicked() || self.fatigue >= 0.85
    }

    pub fn search_ticks(&self, traits: Temperament) -> i64 {
        10 + ((20. + 20. * traits.curiosity) * self.interest).round() as i64
    }

    pub fn gap(&self) -> f64 {
        5. + 9. * f64::from(self.fear)
    }

    fn score(&self, s: &Surroundings, injured: bool, traits: Temperament) -> f32 {
        let range = if s.d < 6. {
            1.
        } else if s.d < 12. {
            0.
        } else {
            -1.
        };
        let mood =
            2. * (self.aggression - 0.5) + self.interest - 1. - 2. * self.fear - 2. * self.fatigue;
        let peers = &s.wolves;
        let movement = f32::from(peers.advancing > 0) - peers.retreating.min(2) as f32;
        let social = f32::from(s.pack > 0)
            + (0.5 + traits.conformity) * movement
            + 2. * f32::from(peers.hit(s.now))
            - 2. * peers.impaired.min(2) as f32;
        let situation = social - 2. * s.allies.min(2) as f32 + 2. * f32::from(s.weak)
            - 3. * f32::from(s.armed && s.watched)
            - 2. * f32::from(injured)
            + range;
        situation + mood + 2. * (traits.boldness - 0.5)
    }

    pub fn commit(&self, s: &Surroundings, injured: bool, traits: Temperament, roll: u16) -> bool {
        accepts(self.score(s, injured, traits), roll)
    }
}

pub(super) fn accepts(score: f32, roll: u16) -> bool {
    // Keep fractional mood and temperament until the final 16-bit comparison.
    let s = f64::from(score.clamp(-5., 5.));
    roll < (65536. / (1. + (-s).exp2())).round() as u16
}

/// One word per individual attempt. Reserve independent bits for the deadline and
/// the choice. Only evaluate the score when the deadline arrives.
pub(super) fn plan(s: &Surroundings, traits: Temperament, word: u32) -> (i64, u16) {
    let jitter = [-10, 0, 0, 10][((word >> 16) & 3) as usize];
    let delay = if s.wolves.hit(s.now) {
        15 + jitter / 2
    } else {
        let base = (60 - 10 * s.pack.min(3) as i64 - 15 * i64::from(s.weak)).max(30);
        let adjustment = 20. * (0.5 - traits.aggressiveness);
        // Round to the nearest decision to avoid biasing every fractional
        // delay toward the next, slower update.
        base + jitter + (adjustment / THINK_INTERVAL as f32).round() as i64 * THINK_INTERVAL
    };
    (s.now + delay, word as u16)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounded_drives_remember_fire_and_allow_conflicting_motives() {
        let mut p = Psyche {
            fear: 1.,
            ..Default::default()
        };
        p.advance(25, Temperament::default(), false, true, true);
        assert!(p.reluctant());
        assert_eq!(p.aggression, 0.5);
        assert!((p.gap() - 11.75).abs() < 0.01);
        p.advance(200, Temperament::default(), true, true, true);
        assert_eq!(
            (p.aggression, p.interest, p.fatigue, p.fear),
            (1., 1., 1., 0.)
        );
        assert_eq!(p.search_ticks(Temperament::default()), 40);
        assert!(p.reluctant());
        p.advance(500, Temperament::default(), false, false, false);
        assert_eq!(p, Psyche::default());
        assert_eq!(p.gap(), 5.);
    }

    #[test]
    fn closing_distance_and_weak_prey_encourage_attack_but_injury_discourages_it() {
        let traits = Temperament::default();
        let mut wolf = Psyche {
            aggression: 0.5,
            interest: 1.,
            ..Default::default()
        };
        let mut scene = Surroundings::default();
        for (distance, score) in [(5.9, 1.), (6., 0.), (11.9, 0.), (12., -1.)] {
            scene.d = distance;
            assert_eq!(wolf.score(&scene, false, traits), score);
            assert_eq!(wolf.score(&scene, true, traits), score - 2.);
        }
        let (ordinary, roll) = plan(&scene, traits, 1 << 16);
        scene.weak = true;
        assert_eq!(wolf.score(&scene, false, traits), 1.);
        assert_eq!(plan(&scene, traits, 1 << 16), (ordinary - 15, roll));
        wolf.fear = 0.6;
        assert!(!wolf.panicked());
        wolf.fear = 0.61;
        assert!(wolf.panicked());
    }

    #[test]
    fn timing_and_choice_use_disjoint_bits() {
        let s = Surroundings {
            pack: 2,
            d: 8.,
            ..Default::default()
        };
        // Preserve the original integer thresholds while allowing all intermediate scores.
        const THRESHOLDS: [u16; 11] = [
            1986, 3855, 7282, 13107, 21845, 32768, 43691, 52429, 58254, 61681, 63550,
        ];
        for score in -5..=5 {
            let cut = u32::from(THRESHOLDS[(score + 5) as usize]);
            let ideal = 1. / (1. + 2f64.powi(-score));
            assert!((f64::from(cut) / 65536. - ideal).abs() <= 0.5 / 65536.);
            let mut attacks = [0u32; 3];
            for word in 0..(1 << 18) {
                let (ticks, roll) = plan(&s, Temperament::default(), word);
                let i = match ticks {
                    30 => 0,
                    40 => 1,
                    50 => 2,
                    _ => unreachable!(),
                };
                attacks[i] += u32::from(accepts(score as f32, roll));
            }
            assert_eq!(attacks, [cut, 2 * cut, cut]);
        }
    }

    #[test]
    fn small_changes_in_temperament_and_mood_survive_the_probability_calculation() {
        let mut s = Surroundings {
            d: 8.,
            ..Default::default()
        };
        let mut p = Psyche {
            aggression: 0.5,
            interest: 1.,
            ..Default::default()
        };
        let mut traits = Temperament::default();
        assert!(!p.commit(&s, false, traits, 32800));
        traits.boldness = 0.51;
        assert!(p.commit(&s, false, traits, 32800));
        p.fear = 0.01;
        assert!(!p.commit(&s, false, traits, 32800));

        traits.conformity = 0.75;
        s.wolves.advancing = 1;
        assert!((p.score(&s, false, traits) - 1.25).abs() < 1e-6);
        s.wolves.advancing = 0;
        s.wolves.retreating = 1;
        assert!((p.score(&s, false, traits) + 1.25).abs() < 1e-6);
        assert!(accepts(-20., 1985) && !accepts(20., 63550));
    }

    #[test]
    fn aggressiveness_changes_hunting_but_preserves_the_urgent_aid_window() {
        for (aggressiveness, delay) in [(0., 70), (0.25, 65), (0.5, 60), (0.75, 55), (1., 50)] {
            let traits = Temperament {
                aggressiveness,
                ..Default::default()
            };
            let mut p = Psyche::default();
            p.advance(100, traits, true, false, false);
            assert_eq!(p.aggression, 0.25 + 0.5 * aggressiveness);
            let mut s = Surroundings::default();
            assert_eq!(plan(&s, traits, 0x10033), (delay, 0x33));
            s.wolves.hit_until = 60;
            assert_eq!(plan(&s, traits, 0x10033), (15, 0x33));
            p.advance(100, traits, true, true, false);
            assert_eq!(p.aggression, 1.);
        }
    }

    #[test]
    fn the_player_can_change_the_odds_during_a_probe() {
        let mut s = Surroundings {
            pack: 2,
            d: 8.,
            watched: true,
            ..Default::default()
        };
        let mut p = Psyche {
            aggression: 0.5,
            interest: 1.,
            ..Default::default()
        };
        assert_eq!(p.score(&s, false, Temperament::default()), 1.);
        let mut attacks = 0u32;
        for word in 0..(1 << 18) {
            let (ticks, roll) = plan(&s, Temperament::default(), word);
            s.armed = ticks >= 35;
            attacks += u32::from(p.commit(&s, false, Temperament::default(), roll));
        }
        assert_eq!(attacks, 43691 + 3 * 13107);
        assert_eq!(p.score(&s, false, Temperament::default()), -2.);
        p.fear = 0.5;
        assert_eq!(p.score(&s, false, Temperament::default()), -3.);
        p.fatigue = 0.5;
        assert_eq!(p.score(&s, false, Temperament::default()), -4.);
        s.allies = 1;
        assert_eq!(p.score(&s, false, Temperament::default()), -6.);
    }

    #[test]
    fn a_packmates_charge_can_tip_one_wolf_and_an_injury_can_deter_another() {
        let p = Psyche {
            aggression: 0.5,
            interest: 1.,
            ..Default::default()
        };
        let mut s = Surroundings {
            now: 20,
            pack: 2,
            d: 8.,
            ..Default::default()
        };
        assert_eq!(p.score(&s, false, Temperament::default()), 1.);
        assert!(!p.commit(&s, false, Temperament::default(), 48000));
        s.wolves.advancing = 1;
        assert!(p.commit(&s, false, Temperament::default(), 48000));
        s.wolves.advancing = 0;
        s.wolves.hit_until = 80;
        assert_eq!(p.score(&s, false, Temperament::default()), 3.);
        assert!(p.commit(&s, false, Temperament::default(), 56000));
        s.wolves.impaired = 1;
        s.wolves.retreating = 1;
        assert_eq!(p.score(&s, false, Temperament::default()), 0.);
        assert!(!p.commit(&s, false, Temperament::default(), 56000));
        s.now = 80;
        assert_eq!(p.score(&s, false, Temperament::default()), -2.);
    }

    #[test]
    fn reports_of_a_hit_shorten_probes_without_synchronising_every_deadline() {
        let mut s = Surroundings {
            now: 20,
            ..Default::default()
        };
        s.wolves.hit_until = 80;
        for (i, delay) in [10, 15, 15, 20].into_iter().enumerate() {
            let (due, roll) = plan(&s, Temperament::default(), ((i as u32) << 16) | 123);
            assert_eq!(due, 20 + delay);
            assert_eq!(roll, 123);
        }
    }
}
