//! Every wolf owns its decision and its random draw. Packmates contribute
//! observations, never a shared attack slot or a prescribed action.
use super::{Body, Point, Surroundings, THINK_INTERVAL, mind::SAFE_GAP};

mod guard;
mod pack;
mod presence;
mod psyche;
mod runtime;
mod temperament;
#[cfg(test)]
mod tests;

pub(super) use pack::Signals;
pub(crate) use pack::{damage, resolve_hits};
use psyche::Psyche;
pub(super) use runtime::{between_decisions, died, frighten, tick};
use temperament::Temperament;

pub(super) const HUNT_RANGE: f64 = 21.;
const BREAK_OFF: i64 = 40;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum State {
    #[default]
    Idle,
    Watch {
        until: i64,
    },
    Shadow,
    Search {
        until: i64,
    },
    Attack(Motive),
    Retreat(RetreatReason),
}

impl State {
    fn retreating(self) -> bool {
        matches!(self, Self::Retreat(_))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RetreatReason {
    Caution,
    Recovery,
    Flinch,
    Avoid,
    Follow,
    Fire,
    Injury,
    DeathAlarm,
}

impl RetreatReason {
    fn starts_flight(self) -> bool {
        matches!(self, Self::Fire | Self::Injury | Self::DeathAlarm)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Motive {
    Hunt,
    Defend { until: i64 },
    Counter { until: i64 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Attempt {
    Probe { until: i64, roll: u16 },
    Chase { until: i64 },
}

impl Attempt {
    fn deadline(self) -> i64 {
        match self {
            Self::Probe { until, .. } | Self::Chase { until } => until,
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq)]
pub(super) struct Brain {
    pub(super) body: Body,
    state: State,
    temperament: Temperament,
    psyche: Psyche,
    last_tick: Option<i64>,
    last_seen: Option<Point>,
    observed_at: i64,
    attempt: Option<Attempt>,
    side: i8,
    retreat_until: i64,
    defended: i64,
    hit: Option<(u32, i64)>,
    next_probe: i64,
}

impl Brain {
    // While backing off, fear sets the gait. Fatigue can end a hunt
    // without making the wolf panic or take its eyes off the player.
    fn guarding(&self, s: &Surroundings) -> bool {
        s.visible
            && !s.baby
            && !self.psyche.panicked()
            && (!self.body.afraid(s.now) || self.state == State::Retreat(RetreatReason::Flinch))
            && matches!(
                self.state,
                State::Watch { .. } | State::Shadow | State::Retreat(_)
            )
    }

    fn engaged(&self) -> bool {
        self.attempt.is_some() || matches!(self.state, State::Attack(_))
    }

    // A follower contributes to nearby flight, but cannot inherit a
    // runaway signal if it becomes leader while returning to the pack.
    fn flight(&self) -> Option<RetreatReason> {
        let State::Retreat(reason) = self.state else {
            return None;
        };
        (self.psyche.panicked() && (reason.starts_flight() || reason == RetreatReason::Follow))
            .then_some(reason)
    }

    fn leader_flight(&self) -> Option<RetreatReason> {
        self.flight().filter(|reason| reason.starts_flight())
    }

    fn reported_flight(&self, now: i64) -> Option<RetreatReason> {
        self.flight().filter(|_| {
            self.last_tick
                .is_some_and(|t| (0..=THINK_INTERVAL).contains(&(now - t)))
        })
    }

    fn leave(&mut self) {
        self.attempt = None;
        self.side = 0;
    }

    fn reset_target(&mut self, target: Option<u32>) {
        self.body.target = target;
        self.body.reset_pursuit();
        self.psyche.interest = 0.;
        self.last_seen = None;
        self.leave();
        self.state = State::Idle;
    }

    fn withdraw(&mut self, now: i64, abandoned: bool) -> State {
        self.leave();
        self.retreat_until = self.retreat_until.max(now + BREAK_OFF);
        if abandoned {
            self.next_probe = now + 80;
            self.psyche.fear = self.psyche.fear.max(0.5);
        }
        State::Retreat(RetreatReason::Recovery)
    }

    fn landed_bite(&mut self, now: i64) {
        self.body.reset_pursuit();
        self.psyche.fatigue = (self.psyche.fatigue + 0.2).min(1.);
        self.state = self.withdraw(now, false);
    }

    fn observe(&mut self, s: &Surroundings, pos: Point, at: Point) {
        if s.visible {
            self.last_seen = Some(at);
            self.observed_at = s.now;
        }
        self.body.observe_pursuit(
            s,
            pos,
            at,
            self.state.retreating(),
            matches!(
                self.state,
                State::Idle | State::Watch { .. } | State::Shadow
            ),
        );
    }

    fn step(&mut self, s: &Surroundings, fire: bool, draw: impl FnOnce() -> Option<u32>) {
        let dt = self
            .last_tick
            .replace(s.now)
            .map_or(THINK_INTERVAL, |prev| (s.now - prev).max(0));
        let hunting = s.visible && s.night && s.d < 24. && (!s.coat || s.d <= 4.);
        let defending =
            s.visible && (s.attacker || s.wolves.hit(s.now) || self.body.pressed(s.now));
        self.psyche.advance(
            dt,
            self.temperament,
            hunting,
            defending,
            matches!(self.state, State::Attack(_)),
        );
        self.state = self.decide(s, fire, draw);
        // A calm animal outside player range needs no attachment write for a
        // clock alone. Its next encounter starts with a single observation.
        if self.body.target.is_none() && self.psyche == Psyche::default() {
            self.last_tick = None;
        }
    }

    fn decide(
        &mut self,
        s: &Surroundings,
        fire: bool,
        draw: impl FnOnce() -> Option<u32>,
    ) -> State {
        let now = s.now;
        // Low health can rule out combat for the rest of the wolf's life.
        // Only a present threat or a recent scare should keep it running.
        let avoid_combat = self.body.must_flee(s);
        let danger = now < self.body.hurt_until || (s.visible && s.d < SAFE_GAP);
        // A committed bite gets to finish, but a recalled wolf won't
        // search for lost prey or start another attack. Personal danger
        // still interrupts the charge immediately.
        let finishing = s.wolves.follow && matches!(self.state, State::Attack(_)) && s.visible;
        let retreat = if fire {
            Some(RetreatReason::Fire)
        } else if now < self.body.alarm_until {
            Some(RetreatReason::DeathAlarm)
        } else if now < self.body.wound_until || (self.body.critical() && danger) {
            Some(RetreatReason::Injury)
        } else if let Some(reason) = s.wolves.leading_flight.filter(|_| s.visible) {
            Some(reason)
        } else if s.wolves.follow && !finishing {
            Some(RetreatReason::Follow)
        } else if now < self.body.flinch_until {
            Some(RetreatReason::Flinch)
        } else if (avoid_combat && danger) || (s.baby && s.visible && s.d < 11.) {
            Some(RetreatReason::Avoid)
        } else {
            None
        };
        if let Some(reason) = retreat {
            // A glancing follow-up interrupts the bite for 15 ticks. Raising
            // fear to panic here would also suppress the next decision.
            if reason != RetreatReason::Flinch {
                self.psyche.fear = 1.;
            }
            self.body.reset_pursuit();
            self.leave();
            return State::Retreat(reason);
        }
        if avoid_combat || s.baby || s.peaceful || self.body.target.is_none() {
            self.leave();
            return State::Idle;
        }

        // Personal defence still works during the hunt cooldown.
        if let State::Attack(Motive::Counter { until }) = self.state {
            return if now < until && s.visible && s.d < 9. {
                self.state
            } else {
                self.withdraw(now, false)
            };
        }
        if self.body.pressed(now) && s.visible && !self.psyche.panicked() {
            if s.d < 8. && now >= self.body.next_hit {
                self.leave();
                self.body.reset_pursuit();
                return State::Attack(Motive::Counter { until: now + 30 });
            }
            if self.attempt.is_none() {
                // Face the pursuer before the bite is ready. This look must
                // never count as confirmation for a new hunt.
                return State::Watch { until: now + 10 };
            }
        }
        if s.visible && s.d < 15. && s.attacker && self.body.hurt_until > self.defended {
            self.leave();
            self.defended = self.body.hurt_until;
            return State::Attack(Motive::Defend {
                until: self.defended,
            });
        }
        if let State::Attack(Motive::Defend { until }) = self.state {
            return if now < until && s.visible && s.d < 15. {
                self.state
            } else {
                self.withdraw(now, false)
            };
        }

        if now < self.retreat_until || self.psyche.reluctant() {
            if self.attempt.is_some() {
                return self.withdraw(now, false);
            }
            return State::Retreat(RetreatReason::Recovery);
        }
        let aid = s.wolves.hit(now) && s.d < 15.;
        // A fleeing packmate can leave communication range mid-charge.
        // Losing that daytime aid signal doesn't itself end the last run.
        if (!s.night && !aid && !finishing)
            || (s.visible && (s.d >= 24. || (!aid && s.coat && s.d > 4.)))
        {
            if self.attempt.is_some() {
                return self.withdraw(now, false);
            }
            if !s.night && s.visible && s.d < 6. {
                self.psyche.fear = self.psyche.fear.max(0.35);
                return State::Retreat(RetreatReason::Caution);
            }
            if !s.night && s.visible && self.state.retreating() && s.d < self.psyche.gap() {
                return State::Retreat(RetreatReason::Caution);
            }
            return State::Idle;
        }

        if self.attempt.is_none() {
            let alerted = aid || s.wolves.report.is_some();
            if now < self.next_probe || s.d >= HUNT_RANGE || (s.regroup && s.d >= 6. && !alerted) {
                return State::Idle;
            }
            if !s.visible {
                // A report can bring the wolf over to investigate. Only a
                // firsthand sighting starts its own timed, armed probe.
                return if s.wolves.report.is_some() {
                    State::Shadow
                } else {
                    State::Idle
                };
            }
            if !alerted {
                match self.state {
                    State::Watch { until } if now >= until => {}
                    State::Watch { .. } => return self.state,
                    _ => return State::Watch { until: now + 10 },
                }
            }
            let Some(word) = draw() else {
                return State::Idle;
            };
            let (until, roll) = psyche::plan(s, self.temperament, word);
            self.side = s.wolves.side;
            self.attempt = Some(Attempt::Probe { until, roll });
        }
        self.hunt(s)
    }

    fn hunt(&mut self, s: &Surroundings) -> State {
        let now = s.now;
        let Some(attempt) = self.attempt else {
            return State::Idle;
        };
        let deadline = attempt.deadline();
        if matches!(self.state, State::Search { until } if now >= until)
            || (matches!(attempt, Attempt::Chase { .. }) && now >= deadline)
        {
            return self.withdraw(now, false);
        }
        if !s.visible {
            if now >= deadline || self.last_seen.is_none() {
                return self.withdraw(now, false);
            }
            return match self.state {
                State::Search { .. } => self.state,
                _ => State::Search {
                    until: deadline.min(now + self.psyche.search_ticks(self.temperament)),
                },
            };
        }
        if s.d < 6.
            && !s.weak
            && (s.allies > s.pack || (s.armed && s.watched && s.pack <= s.allies))
        {
            return self.withdraw(now, true);
        }
        if let Attempt::Probe { until, roll } = attempt {
            // New information may bring a decision forward, never postpone
            // it or replace this wolf's roll.
            let until = if s.wolves.hit(now) {
                until.min(now + 20)
            } else {
                until
            };
            self.attempt = Some(Attempt::Probe { until, roll });
            if s.d >= 3. {
                if now < until {
                    return State::Shadow;
                }
                if !self
                    .psyche
                    .commit(s, self.body.injured(), self.temperament, roll)
                {
                    return self.withdraw(now, true);
                }
            }
            self.attempt = Some(Attempt::Chase { until: now + 100 });
        }
        State::Attack(Motive::Hunt)
    }
}
