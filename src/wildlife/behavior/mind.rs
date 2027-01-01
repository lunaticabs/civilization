//! One short-lived memory per animal. Decisions use game ticks, including
//! wound and recovery windows, so a stale last-attacker never sustains a chase.
use super::*;
use Action::*;
mod pursuit;

pub(super) const CRITICAL_HP: f32 = 0.35;
pub(super) const SAFE_GAP: f64 = 14.;
pub(super) const CAUTIOUS_HP: f32 = 0.60;
const AMBUSH_RECOVERY: i64 = 90;
pub(super) const HURT_TICKS: i64 = 60;

fn charge_range(kind: Species) -> f64 {
    if kind == Ox { 9. } else { 7. }
}

fn pounce_range(kind: Species, water: bool) -> f64 {
    if kind == Cat {
        6.
    } else if water {
        5.5
    } else {
        2.8
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Action {
    #[default]
    Idle,
    Watch,
    Shadow,
    Stalk,
    Bask,
    Warn,
    Bluff,
    Windup,
    Charge,
    Chase,
    Counter,
    Pounce,
    Drag,
    Feed,
    Recover,
    Flee,
}

impl Action {
    pub fn attacking(self) -> bool {
        matches!(self, Charge | Chase | Counter | Pounce | Drag)
    }
}

#[derive(Default)]
pub(super) struct Surroundings {
    pub now: i64,
    pub d: f64,
    pub night: bool,
    pub visible: bool,
    pub watched: bool,
    pub weak: bool,
    pub armed: bool,
    pub allies: usize, // other players near the target
    pub pack: usize,   // other fit adults
    pub regroup: bool, // a scattered wolf pack is gathering before a new hunt
    pub aid: bool,
    pub wolves: wolf::Signals,
    pub attacker: bool,
    pub guarding: bool,
    pub baby: bool,
    pub cover: bool,
    pub water: bool,
    pub inland: f64,
    pub over_bank: bool,
    pub food: bool,
    pub meat: u32,
    pub coat: bool,
    pub peaceful: bool,
}

#[derive(Clone, Copy, Default, PartialEq)]
pub(super) struct Mind {
    pub action: Action,
    pub body: Body,
    pub home: Option<Point>,
    pub bank: Option<crocodile::Climb>,
    pub aim: Point,
    pub since: i64,
    pub fed_until: i64,
}

/// Common injury, threat and contact history. Wolves share these constraints
/// with the other species without giving every animal a wolf brain.
#[derive(Clone, Copy, Default, PartialEq)]
pub(super) struct Body {
    pub target: Option<u32>,
    pub next_hit: i64,
    pub hurt_until: i64,
    // Keep an interruption distinct from a serious wound or a neighbour's
    // alarm. A second hit can overlap either without replacing it.
    pub flinch_until: i64,
    pub wound_until: i64,
    pub alarm_until: i64,
    health: Option<f32>, // last observed fraction of maximum
    pursuit: Option<pursuit::Pursuit>,
}

impl Body {
    pub fn injured(&self) -> bool {
        self.health.is_some_and(|hp| hp < CAUTIOUS_HP)
    }

    pub fn reset_pursuit(&mut self) {
        self.pursuit = None;
    }

    pub fn must_flee(&self, s: &Surroundings) -> bool {
        let hurt = s.now < self.hurt_until;
        let exposed = s.allies > s.pack || (s.armed && s.watched && s.pack == 0);
        self.afraid(s.now) || (self.injured() && (exposed || hurt)) || (hurt && s.allies > s.pack)
    }

    pub fn frighten(&mut self, until: i64) {
        self.alarm_until = self.alarm_until.max(until);
    }

    pub fn critical(&self) -> bool {
        self.health.is_some_and(|hp| hp <= CRITICAL_HP)
    }

    pub fn afraid(&self, now: i64) -> bool {
        now < self.flinch_until
            || now < self.wound_until
            || now < self.alarm_until
            || self.critical()
    }

    // True once per severe injury, never once per red-flash tick.
    pub fn injury(&mut self, now: i64, hp: f32, flashing: bool) -> bool {
        let old = self.health.replace(hp);
        if !old.map_or(flashing && hp < 1., |prev| hp < prev) {
            return false;
        }
        let repeated = now < self.hurt_until;
        let severe = hp <= CRITICAL_HP
            || old.unwrap_or(1.) - hp >= 0.30 - f32::EPSILON
            || (repeated && hp < CAUTIOUS_HP);
        self.hurt_until = now + HURT_TICKS;
        if severe {
            self.wound_until = now + 140;
        } else {
            // A glancing follow-up can interrupt an attack without causing
            // seven seconds of panic or scattering the whole pack.
            if repeated {
                self.flinch_until = now + 15;
            }
            self.next_hit = self.next_hit.min(now + 20);
        }
        severe
    }
}

impl Mind {
    pub fn switch(&mut self, action: Action, now: i64) {
        if action != self.action {
            self.action = action;
            self.since = now;
        }
    }

    pub fn landed_hit(&mut self, kind: Species, pos: Point, now: i64) {
        self.body.pursuit = None;
        match kind {
            Cat => {
                // Keep the pause between pounces, but stand ground after a bite.
                self.body.next_hit = now + AMBUSH_RECOVERY;
                self.switch(Watch, now);
            }
            Croc if now >= self.body.hurt_until
                && self.home.is_some_and(|p| distance(p, pos) <= 6.) =>
            {
                self.switch(Drag, now);
            }
            Bear => {}
            _ => self.switch(Recover, now),
        }
    }

    pub fn decide(&self, kind: Species, s: &Surroundings) -> Action {
        let hurt = s.now < self.body.hurt_until;
        let age = s.now - self.since;
        let d = s.d;
        if matches!(kind, Deer | Sheep) || s.baby {
            return if d < 11. || hurt { Flee } else { Idle };
        }
        if s.peaceful {
            return Idle;
        }
        // Even a committed lunge, a defended den or a fresh carcass can be abandoned.
        if self.body.must_flee(s) {
            return Flee;
        }
        // A defensive rush must survive the end of the original hurt window.
        if self.action == Counter {
            return if s.visible && s.d < 9. && age < 30 {
                Counter
            } else {
                Recover
            };
        }
        if let Some(action) = self.turn_on_pursuer(kind, s) {
            return action;
        }
        let fresh = hurt && self.body.hurt_until - HURT_TICKS > self.since;
        if kind == Croc && self.action != Drag {
            // A fresh hit can draw it out even as it is heading back to water.
            // Once it bites, the same wound cannot restart the chase.
            if self.action == Chase || (hurt && (self.action != Recover || fresh)) {
                let pursuing = self.action == Chase;
                return if (s.visible || s.over_bank)
                    && s.d < 16.
                    && s.inland < 12.
                    && (!pursuing || age < 100)
                {
                    Chase
                } else {
                    Recover
                };
            }
        }
        if self.action == Recover && !fresh {
            let pause = match kind {
                Cat | Croc => AMBUSH_RECOVERY,
                Boar => 120,
                Bear | Ox => 80,
                _ => 40,
            };
            if age < pause {
                return Recover;
            }
        }
        if kind == Hyena && !hurt {
            if s.now < self.fed_until {
                return Recover;
            }
            if s.food {
                return Feed;
            }
        }
        if !s.visible && !(kind == Croc && s.over_bank && self.action != Drag) {
            return if self.action.attacking() || self.action == Windup {
                Recover
            } else {
                Idle
            };
        }
        match kind {
            Hyena => self.hyena(s, hurt, age),
            Bear => self.bear(s, hurt, age),
            Boar | Ox => self.hooves(kind, s, hurt, age),
            Cat | Croc => self.ambush(kind, s, hurt, age),
            Wolf | Sheep | Deer => unreachable!(),
        }
    }

    fn hyena(&self, s: &Surroundings, hurt: bool, age: i64) -> Action {
        let scent = s.meat > 0;
        let attracted = scent && s.d < 15. + 2. * s.meat.min(5) as f64;
        let defend = (hurt || s.aid) && s.d < 15.;
        let hunting = s.night && s.d < 12.;
        if !defend && s.coat && !scent && s.d > 4. {
            return Idle;
        }
        if !defend && !hunting && !attracted {
            return if s.d < 6. { Flee } else { Idle };
        }
        let wary = s.allies > s.pack || (s.armed && s.watched && s.pack <= s.allies);
        if wary && !s.weak && !defend {
            return if s.d < 6. { Flee } else { Shadow };
        }
        if self.action == Chase {
            return if age < 100 { Chase } else { Recover };
        }
        // An isolated animal takes longer to test the approach. A close
        // companion can flank while the first one holds the player's gaze.
        let delay = 60 - 10 * s.pack.min(3) as i64 - if s.weak { 15 } else { 0 };
        if defend || s.d < 3. || (self.action == Shadow && age >= delay) {
            Chase
        } else {
            Shadow
        }
    }

    fn bear(&self, s: &Surroundings, hurt: bool, age: i64) -> Action {
        if self.action == Chase {
            return if s.d > 12. || age >= 80 || (!hurt && !s.guarding && s.d > 8.) {
                Recover
            } else {
                Chase
            };
        }
        if (hurt && s.d < 12.) || s.d < 2.5 {
            return Chase;
        }
        if !s.guarding && s.d >= if s.meat > 0 { 10. } else { 7. } {
            return Idle;
        }
        match self.action {
            Warn if age >= 25 => Bluff,
            Bluff if s.d < 3. || (age >= 25 && (s.guarding || s.d < 5.)) => Chase,
            Bluff if age >= 35 => Recover,
            Bluff => Bluff,
            _ => Warn,
        }
    }

    fn hooves(&self, kind: Species, s: &Surroundings, hurt: bool, age: i64) -> Action {
        let reach = charge_range(kind);
        let (windup, rush, close) = if kind == Ox {
            (20, 25, 3.)
        } else {
            (10, 15, 3.5)
        };
        match self.action {
            Charge => return if age < rush { Charge } else { Recover },
            Windup if s.d > reach => return Recover,
            Windup => return if age >= windup { Charge } else { Windup },
            _ => {}
        }
        if hurt && s.d > reach {
            return Flee;
        }
        if hurt || ((s.aid || s.guarding) && s.d <= reach) || s.d < close {
            Windup
        } else if s.d < 6. {
            Warn
        } else {
            Idle
        }
    }

    pub fn rest_at_shore(&self, now: i64, inland: f64) -> Action {
        let age = now - self.since;
        if self.home.is_none() {
            Idle
        } else if inland > 5.
            || self.body.afraid(now)
            || (self.action == Bask && age >= 120)
            || (self.action == Recover && age < AMBUSH_RECOVERY)
        {
            Recover
        } else {
            Bask
        }
    }

    fn ambush(&self, kind: Species, s: &Surroundings, hurt: bool, age: i64) -> Action {
        if self.action == Drag {
            return if age < 15 && s.d < 2.8 && !hurt {
                Drag
            } else {
                Recover
            };
        }
        if self.action == Pounce {
            let limit = if kind == Cat {
                40
            } else if s.water {
                30
            } else {
                20
            };
            return if age < limit && s.d < 9. {
                Pounce
            } else {
                Recover
            };
        }
        let close = s.d < pounce_range(kind, s.water);
        if kind == Croc {
            return if close {
                Pounce
            } else if (s.water && s.d < 11.) || (self.home.is_some() && s.inland <= 5. && s.d < 7.)
            {
                Stalk
            } else {
                self.rest_at_shore(s.now, s.inland)
            };
        }
        if s.now < self.body.next_hit {
            Watch
        } else if s.d < 3.5 || (hurt && close) {
            Pounce
        } else if hurt || (s.allies > 0 && s.watched && !s.weak) {
            Flee
        } else if s.d < 17.
            && (s.cover || s.night || !s.watched || matches!(self.action, Stalk | Watch))
        {
            if s.watched {
                Watch
            } else if close {
                Pounce
            } else {
                Stalk
            }
        } else {
            Idle
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const DANGEROUS: [Species; 6] = [Hyena, Cat, Bear, Croc, Boar, Ox];

    fn encounter(d: f64) -> Surroundings {
        Surroundings {
            d,
            visible: true,
            now: 100,
            ..Default::default()
        }
    }

    #[test]
    fn below_sixty_percent_health_an_exposed_animal_retreats_even_after_the_hurt_window() {
        let mut body = Body::default();
        let mut s = encounter(8.);
        s.armed = true;
        s.watched = true;
        body.injury(0, 0.60, false);
        assert!(!body.must_flee(&s));
        body.injury(1, 0.59, true);
        assert!(body.must_flee(&s));
        s.watched = false;
        assert!(!body.must_flee(&s));
        s.watched = true;
        s.armed = false;
        assert!(!body.must_flee(&s));
        s.armed = true;
        s.pack = 1;
        assert!(!body.must_flee(&s));
        s.allies = 2;
        assert!(body.must_flee(&s));
    }

    #[test]
    fn a_light_follow_up_only_escalates_below_sixty_percent_within_three_seconds() {
        let mut body = Body::default();
        let mut s = encounter(9.);
        s.allies = 1;
        // A red flash with full health must not start a retaliation window.
        assert!(!body.injury(90, 1., true));
        assert!(!body.must_flee(&s));
        assert!(!body.injury(100, 0.75, true));
        s.now = 159;
        assert!(body.must_flee(&s));
        s.now = 160;
        assert!(!body.must_flee(&s));
        for (tick, hp, severe) in [(159, 0.59, true), (159, 0.60, false), (160, 0.59, false)] {
            let mut follow_up = body;
            assert_eq!(follow_up.injury(tick, hp, true), severe, "{tick}, {hp}");
            assert_eq!(follow_up.afraid(tick + 15), severe);
        }
    }

    #[test]
    fn a_light_hit_shortens_the_cats_post_bite_pause_to_one_second() {
        let mut m = Mind::default();
        let mut s = encounter(4.);
        m.body.injury(90, 1., false);
        m.landed_hit(Cat, [0.; 3], 90);
        assert!(!m.body.injury(100, 0.95, true));
        s.now = 119;
        assert_eq!(m.decide(Cat, &s), Watch);
        s.now = 120;
        assert_eq!(m.decide(Cat, &s), Pounce);
    }

    #[test]
    fn bears_keep_chasing_while_crocodiles_only_drag_near_home_after_recovering() {
        for (kind, distance, hurt_until, expected) in [
            (Bear, 3., 0, Chase),
            (Croc, 6., 100, Drag),
            (Croc, 6.01, 100, Recover),
            (Croc, 6., 101, Recover),
        ] {
            let mut m = Mind {
                action: Chase,
                home: Some([0.; 3]),
                ..Mind::default()
            };
            m.body.hurt_until = hurt_until;
            m.landed_hit(kind, [distance, 0., 0.], 100);
            assert_eq!(m.action, expected, "{kind:?}, {distance}, {hurt_until}");
        }
    }

    #[test]
    fn wounds_interrupt_every_attack_even_at_a_den_or_meal() {
        let mut s = encounter(1.);
        s.guarding = true;
        s.food = true;
        s.pack = 4;
        s.night = true;
        for kind in DANGEROUS {
            for action in [Charge, Pounce, Drag, Chase, Counter, Windup, Feed] {
                let mut m = Mind {
                    action,
                    body: Body {
                        health: Some(0.35),
                        ..Body::default()
                    },
                    ..Default::default()
                };
                assert_eq!(m.decide(kind, &s), Flee, "{kind:?} {action:?}");
                m.body.injury(s.now, 1., false);
                assert!(m.body.injury(s.now + 5, 0.7, true));
                let danger = Surroundings {
                    now: s.now + 10,
                    ..s
                };
                assert_eq!(m.decide(kind, &danger), Flee);
            }
        }
    }

    #[test]
    fn two_light_hits_only_interrupt_a_healthy_animal_briefly() {
        let mut m = Mind::default();
        let mut s = encounter(9.);
        m.body.injury(90, 1., false);
        assert!(!m.body.injury(100, 0.9, true));
        assert_eq!(m.decide(Hyena, &s), Chase);
        assert!(!m.body.injury(105, 0.9, true)); // same hurt flash
        s.now = 160;
        assert_eq!(m.decide(Hyena, &s), Idle);
        assert!(!m.body.injury(160, 0.8, true));
        assert!(!m.body.injury(180, 0.75, true));
        s.now = 190;
        assert_eq!(m.decide(Hyena, &s), Flee);
        s.now = 195;
        assert_eq!(m.decide(Hyena, &s), Chase);
        assert!(m.body.injury(200, 0.55, true));
        s.now = 320;
        assert_eq!(m.decide(Hyena, &s), Flee);
        s.now = 340;
        assert_eq!(m.decide(Hyena, &s), Idle);
    }

    #[test]
    fn hyena_pack_shadows_flanks_aids_and_abandons_an_attack_after_a_loss() {
        let mut m = Mind::default();
        let mut s = encounter(10.);
        assert_eq!(m.decide(Hyena, &s), Idle);
        s.night = true;
        s.coat = true;
        assert_eq!(m.decide(Hyena, &s), Idle);
        s.coat = false;
        assert_eq!(m.decide(Hyena, &s), Shadow);
        m.switch(Shadow, s.now);
        s.now += 40;
        assert_eq!(m.decide(Hyena, &s), Shadow);
        s.pack = 2;
        assert_eq!(m.decide(Hyena, &s), Chase);
        s.pack = 0;
        s.now += 20;
        s.armed = true;
        s.watched = true;
        assert_eq!(m.decide(Hyena, &s), Shadow);
        s.weak = true;
        assert_eq!(m.decide(Hyena, &s), Chase);
        s.weak = false;
        s.night = false;
        s.aid = true;
        assert_eq!(m.decide(Hyena, &s), Chase);
        m.switch(Chase, s.now);
        m.body.frighten(s.now + 180);
        m.body.frighten(s.now + 80);
        s.now += 100;
        assert_eq!(m.decide(Hyena, &s), Flee);
        s.aid = false;
        s.now += 80;
        assert_eq!(m.decide(Hyena, &s), Idle);
    }

    #[test]
    fn scavengers_prefer_a_real_meal_and_pause_before_feeding_again() {
        let mut m = Mind::default();
        let mut s = encounter(20.);
        s.meat = 1;
        assert_eq!(m.decide(Hyena, &s), Idle);
        s.meat = 4;
        assert_eq!(m.decide(Hyena, &s), Shadow);
        s.food = true;
        assert_eq!(m.decide(Hyena, &s), Feed);
        m.fed_until = s.now + 200;
        assert_eq!(m.decide(Hyena, &s), Recover);
        s.now += 200;
        assert_eq!(m.decide(Hyena, &s), Feed);
    }

    #[test]
    fn den_warning_and_bluff_leave_time_to_back_out() {
        let mut m = Mind::default();
        let mut s = encounter(9.);
        assert_eq!(m.decide(Bear, &s), Idle);
        s.guarding = true;
        assert_eq!(m.decide(Bear, &s), Warn);
        m.switch(Warn, s.now);
        s.now += 25;
        assert_eq!(m.decide(Bear, &s), Bluff);
        assert!(!Bluff.attacking());
        m.switch(Bluff, s.now);
        s.guarding = false;
        assert_eq!(m.decide(Bear, &s), Idle);
        s.guarding = true;
        s.now += 25;
        assert_eq!(m.decide(Bear, &s), Chase);
        m.switch(Chase, s.now);
        s.d = 13.;
        assert_eq!(m.decide(Bear, &s), Recover);
    }

    #[test]
    fn smilodon_watches_after_a_bite_and_can_defend_itself_again() {
        let mut m = Mind::default();
        let mut s = encounter(4.);
        s.watched = true;
        m.body.injury(95, 1., false);
        assert!(!m.body.injury(s.now, 43. / 44., true));
        assert_eq!(m.decide(Cat, &s), Pounce);
        m.switch(Pounce, s.now);
        s.now += 10;
        m.landed_hit(Cat, [0.; 3], s.now);
        assert_eq!(m.action, Watch);

        // Closing in must neither send the cat running nor chain another bite.
        s.d = 2.;
        let bite = s.now;
        for elapsed in (5..90).step_by(5) {
            s.now = bite + elapsed;
            assert_eq!(m.decide(Cat, &s), Watch);
        }
        s.now = bite + 90;
        assert_eq!(m.decide(Cat, &s), Pounce);
        s.d = 5.;
        assert_eq!(m.decide(Cat, &s), Watch);
        s.watched = false;
        assert_eq!(m.decide(Cat, &s), Pounce);
    }

    #[test]
    fn smilodon_can_still_break_off_after_a_bite() {
        let mut m = Mind::default();
        let mut s = encounter(2.);
        m.body.injury(s.now, 1., false);
        m.landed_hit(Cat, [0.; 3], s.now);
        s.now += 5;
        s.visible = false;
        assert_eq!(m.decide(Cat, &s), Idle);
        m.switch(Idle, s.now);
        s.now += 5;
        s.visible = true;
        assert_eq!(m.decide(Cat, &s), Watch);
        assert!(m.body.injury(s.now, 28. / 44., true));
        assert_eq!(m.decide(Cat, &s), Flee);
    }

    #[test]
    fn crocodile_can_bask_then_return_or_ambush_on_the_bank() {
        let mut m = Mind {
            home: Some([0.; 3]),
            ..Default::default()
        };
        let mut s = encounter(15.);
        s.water = true;
        assert_eq!(m.decide(Croc, &s), Bask);
        m.switch(Bask, s.now);
        s.water = false;
        s.inland = 3.;
        s.now += 60;
        assert_eq!(m.decide(Croc, &s), Bask);
        s.d = 5.;
        assert_eq!(m.decide(Croc, &s), Stalk);
        s.d = 2.;
        assert_eq!(m.decide(Croc, &s), Pounce);
        s.d = 15.;
        s.now += 60;
        assert_eq!(m.decide(Croc, &s), Recover);
    }

    #[test]
    fn crocodile_pursues_a_fresh_hit_across_the_bank_with_limits() {
        let mut m = Mind {
            home: Some([0.; 3]),
            ..Default::default()
        };
        let mut s = encounter(12.);
        s.water = true;
        m.switch(Recover, 80);
        m.body.injury(95, 1., false);
        assert!(!m.body.injury(s.now, 27. / 28., true));
        assert_eq!(m.decide(Croc, &s), Chase);
        m.switch(Chase, s.now);
        s.now += 20;
        s.visible = false;
        assert_eq!(m.decide(Croc, &s), Recover);
        s.over_bank = true;
        assert_eq!(m.decide(Croc, &s), Chase);
        s.over_bank = false;
        s.visible = true;
        s.water = false;
        s.inland = 7.;
        s.d = 4.;
        s.now += 50;
        assert_eq!(m.decide(Croc, &s), Chase);
        s.inland = 12.;
        assert_eq!(m.decide(Croc, &s), Recover);
        s.inland = 7.;
        s.now += 30;
        assert_eq!(m.decide(Croc, &s), Recover);
    }

    #[test]
    fn a_bite_ends_the_crocodiles_retaliation_and_damage_breaks_a_grab() {
        let mut m = Mind {
            home: Some([0.; 3]),
            ..Default::default()
        };
        let mut s = encounter(1.);
        m.landed_hit(Croc, [1.; 3], s.now);
        assert_eq!(m.action, Drag);
        s.now += 5;
        m.body.injury(s.now, 0.95, true);
        assert_eq!(m.decide(Croc, &s), Recover);
        m.switch(Recover, s.now);
        s.now += 5;
        assert_eq!(m.decide(Croc, &s), Recover);
        m.switch(Chase, s.now);
        m.landed_hit(Croc, [1.; 3], s.now);
        s.now += 5;
        assert_eq!(m.decide(Croc, &s), Recover);
    }

    #[test]
    fn ambushers_lose_the_opportunity_and_cannot_chain_lunges() {
        let mut m = Mind::default();
        let mut s = encounter(8.);
        s.cover = true;
        assert_eq!(m.decide(Cat, &s), Stalk);
        s.watched = true;
        assert_eq!(m.decide(Cat, &s), Watch);
        s.watched = false;
        s.d = 5.;
        assert_eq!(m.decide(Cat, &s), Pounce);
        assert_eq!(m.decide(Croc, &s), Idle);
        s.water = true;
        assert_eq!(m.decide(Croc, &s), Pounce);
        m.switch(Pounce, s.now);
        s.water = false;
        s.now += 20;
        assert_eq!(m.decide(Croc, &s), Recover);
        assert_eq!(m.decide(Cat, &s), Pounce);
        s.now += 20;
        assert_eq!(m.decide(Cat, &s), Recover);
        m.switch(Drag, s.now);
        s.d = 2.;
        assert_eq!(m.decide(Croc, &s), Drag);
        s.d = 3.;
        assert_eq!(m.decide(Croc, &s), Recover);
        s.d = 2.;
        s.visible = false;
        assert_eq!(m.decide(Croc, &s), Recover);
        s.visible = true;
        s.now += 15;
        assert_eq!(m.decide(Croc, &s), Recover);
    }

    #[test]
    fn hoofed_animals_telegraph_then_recover_and_do_not_pursue() {
        for (kind, delay, duration) in [(Boar, 10, 15), (Ox, 20, 25)] {
            let mut s = encounter(5.);
            let mut m = Mind::default();
            assert_eq!(m.decide(kind, &s), Warn);
            s.guarding = true;
            assert_eq!(m.decide(kind, &s), Windup);
            m.switch(Windup, s.now);
            s.now += delay - 5;
            assert_eq!(m.decide(kind, &s), Windup);
            s.now += 5;
            assert_eq!(m.decide(kind, &s), Charge);
            m.switch(Charge, s.now);
            s.now += duration;
            assert_eq!(m.decide(kind, &s), Recover);
            m.switch(Recover, s.now);
            s.d = 1.;
            s.now += 40;
            assert_eq!(m.decide(kind, &s), Recover);
        }
    }

    #[test]
    fn peaceful_babies_and_herbivores_cannot_attack() {
        let mut s = encounter(1.);
        s.night = true;
        let m = Mind {
            action: Chase,
            body: Body {
                hurt_until: 200,
                ..Body::default()
            },
            ..Default::default()
        };
        for kind in DANGEROUS {
            s.peaceful = true;
            s.baby = false;
            assert_eq!(m.decide(kind, &s), Idle);
            s.peaceful = false;
            s.baby = true;
            assert_eq!(m.decide(kind, &s), Flee);
        }
        s.baby = false;
        for kind in [Deer, Sheep] {
            assert_eq!(m.decide(kind, &s), Flee);
        }
    }
}
