use super::*;
use State::*;

fn wolf() -> Brain {
    let mut wolf = Brain::default();
    wolf.reset_target(Some(10));
    wolf.body.injury(0, 1., false);
    wolf
}

fn scene(now: i64) -> Surroundings {
    Surroundings {
        now,
        visible: true,
        night: true,
        d: 8.,
        ..Default::default()
    }
}

fn update(w: &mut Brain, s: &Surroundings) {
    w.observe(s, [0.; 3], [s.d, 0., 0.]);
    w.step(s, false, || panic!("unexpected new roll"));
}

fn probing(roll: u16) -> Brain {
    let mut w = wolf();
    for now in [0, 5] {
        update(&mut w, &scene(now));
        assert_eq!(w.state, Watch { until: 10 });
    }
    let s = scene(10);
    w.observe(&s, [0.; 3], [8., 0., 0.]);
    w.step(&s, false, || Some(0x10000 | u32::from(roll)));
    assert_eq!(w.state, Shadow);
    assert_eq!(w.attempt.unwrap().deadline(), 70);
    w
}

#[test]
fn same_draw_different_wolves_and_no_personality_change_after_an_encounter() {
    // Two fixed UUIDs with contrasting temperaments. Neither target changes
    // nor a frightening encounter can rewrite the four innate values.
    for (uuid, deadline, attacks) in [(949, 60, true), (730, 80, false)] {
        let mut w = wolf();
        w.temperament = Temperament::from_uuid(uuid);
        update(&mut w, &scene(0));
        w.step(&scene(10), false, || Some(0x10000 | 32768));
        assert_eq!(w.attempt.unwrap().deadline(), deadline);
        update(&mut w, &scene(deadline));
        assert_eq!(matches!(w.state, Attack(Motive::Hunt)), attacks);
        w.step(&scene(deadline + 5), true, || unreachable!());
        assert_eq!(w.state, Retreat(RetreatReason::Fire));
        w.reset_target(Some(77));
        assert_eq!(w.temperament, Temperament::from_uuid(uuid));
    }
}

#[test]
fn curiosity_scales_search_patience_without_extending_a_chase() {
    let mut w = probing(0);
    update(&mut w, &scene(70));
    for (curiosity, until) in [(0., 104), (0.5, 114), (1., 123)] {
        let mut hunter = w;
        hunter.temperament.curiosity = curiosity;
        let mut hidden = scene(75);
        hidden.visible = false;
        // Interest falls from 1 to 0.95 when the player disappears.
        update(&mut hunter, &hidden);
        assert_eq!(hunter.state, Search { until });
        update(&mut hunter, &scene(95));
        hidden.now = 160;
        update(&mut hunter, &hidden);
        assert_eq!(hunter.state, Search { until: 170 });
    }
}

#[test]
fn same_draw_responds_to_a_spear_at_the_deadline() {
    let original = probing(25000);
    for armed in [false, true] {
        let mut w = original;
        for now in (15..=70).step_by(5) {
            let mut s = scene(now);
            s.armed = armed && now >= 65;
            s.watched = true;
            update(&mut w, &s);
            if now < 70 {
                assert_eq!(w.state, Shadow);
            }
        }
        if armed {
            assert_eq!(w.state, Retreat(RetreatReason::Recovery));
            assert_eq!(w.next_probe, 150);
            assert_eq!(w.psyche.gap(), 9.5);
            update(&mut w, &scene(145));
            assert_eq!(w.state, Idle);
        } else {
            assert_eq!(w.state, Attack(Motive::Hunt));
            assert_eq!(w.attempt.unwrap().deadline(), 170);
        }
    }
}

#[test]
fn ordinary_backsteps_and_a_tired_hunter_do_not_signal_flight() {
    let mut w = wolf();
    let mut s = scene(0);
    s.night = false;
    s.d = 4.;
    update(&mut w, &s);
    assert_eq!(w.state, Retreat(RetreatReason::Caution));
    assert!(w.reported_flight(0).is_none());
    w.psyche.fatigue = 1.;
    s.now = 5;
    update(&mut w, &s);
    assert!(w.reported_flight(5).is_none());
    w.landed_bite(5);
    assert!(w.reported_flight(5).is_none());
    s.now = 10;
    w.step(&s, true, || unreachable!());
    assert!(w.reported_flight(10).is_some());
    assert!(w.reported_flight(10 + THINK_INTERVAL + 1).is_none());
}

#[test]
fn a_recall_abandons_a_probe_but_a_charge_can_finish_one_bite() {
    let mut w = probing(0);
    let mut recalled = scene(70);
    recalled.wolves.follow = true;
    let mut probing = w;
    update(&mut probing, &recalled);
    assert!(probing.reported_flight(70).is_some());
    assert!(probing.attempt.is_none());

    update(&mut w, &scene(70));
    let mut charging = w;
    recalled.now = 75;
    recalled.night = false;
    // The wounded leader is no longer close enough to give a fresh hit report.
    update(&mut charging, &recalled);
    assert_eq!(charging.state, Attack(Motive::Hunt));
    let mut timed_out = charging;
    let mut deadline = scene(170);
    deadline.wolves.follow = true;
    update(&mut timed_out, &deadline);
    assert_eq!(timed_out.state, Retreat(RetreatReason::Recovery));
    assert!(timed_out.attempt.is_none());
    charging.landed_bite(75);
    recalled.now = 80;
    update(&mut charging, &recalled);
    assert!(charging.reported_flight(80).is_some());
    assert!(charging.attempt.is_none());

    let mut lost = w;
    recalled.visible = false;
    update(&mut lost, &recalled);
    assert_eq!(lost.state, Retreat(RetreatReason::Follow));
    assert!(lost.attempt.is_none());
    recalled.visible = true;
    w.step(&recalled, true, || unreachable!());
    assert!(w.reported_flight(80).is_some());
}

#[test]
fn the_same_report_can_produce_several_attacks_and_an_independent_retreat() {
    let mut group = [wolf(), wolf(), wolf()];
    let mut s = scene(0);
    s.pack = 2;
    s.wolves.report = Some([8., 0., 0.]);
    for (w, roll) in group.iter_mut().zip([100, 30000, 65000]) {
        w.observe(&s, [0.; 3], [8., 0., 0.]);
        w.step(&s, false, || Some(0x10000 | roll));
        assert_eq!(w.state, Shadow);
    }
    for now in (5..=40).step_by(5) {
        s.now = now;
        for w in &mut group {
            update(w, &s);
        }
    }
    assert_eq!(group[0].state, Attack(Motive::Hunt));
    assert_eq!(group[1].state, Attack(Motive::Hunt));
    assert_eq!(group[2].state, Retreat(RetreatReason::Recovery));
    group[0].landed_bite(40);
    s.now = 45;
    update(&mut group[1], &s);
    assert_eq!(group[1].state, Attack(Motive::Hunt));
}

#[test]
fn secondhand_location_invites_a_probe_but_cannot_start_a_chase() {
    let mut w = wolf();
    let mut s = scene(5);
    s.visible = false;
    s.d = 2.;
    s.wolves.report = Some([2., 0., 0.]);
    update(&mut w, &s);
    assert_eq!(w.state, Shadow);
    assert!(w.attempt.is_none() && w.last_seen.is_none());
    s.wolves.report = None;
    s.now = 25;
    update(&mut w, &s);
    assert_eq!(w.state, Idle);
}

#[test]
fn fresh_harm_shortens_an_existing_probe_without_rerolling() {
    let mut wolf = probing(26000);
    let mut s = scene(15);
    s.wolves.hit_until = 75;
    update(&mut wolf, &s);
    assert_eq!(
        wolf.attempt,
        Some(Attempt::Probe {
            until: 35,
            roll: 26000
        })
    );
    s.now = 20;
    update(&mut wolf, &s);
    assert_eq!(
        wolf.attempt,
        Some(Attempt::Probe {
            until: 35,
            roll: 26000
        })
    );
    s.now = 35;
    update(&mut wolf, &s);
    assert_eq!(wolf.state, Attack(Motive::Hunt));
}

#[test]
fn regrouping_only_postpones_a_fresh_unprovoked_hunt() {
    let mut w = wolf();
    let mut s = scene(0);
    s.regroup = true;
    update(&mut w, &s);
    assert_eq!(w.state, Idle);
    s.d = 4.;
    s.now = 5;
    update(&mut w, &s);
    assert_eq!(w.state, Watch { until: 15 });
    s.d = 8.;
    s.now = 10;
    s.attacker = true;
    w.body.injury(s.now, 0.9, true);
    update(&mut w, &s);
    assert!(matches!(w.state, Attack(Motive::Defend { .. })));

    let mut w = probing(0);
    let mut s = scene(15);
    s.regroup = true;
    update(&mut w, &s);
    assert_eq!(w.state, Shadow);
    s.now = 20;
    w.step(&s, true, || unreachable!());
    assert_eq!(w.state, Retreat(RetreatReason::Fire));
    assert!(w.attempt.is_none());
}

#[test]
fn watch_probe_and_cautious_retreat_keep_sight_but_panic_and_search_do_not() {
    let mut w = wolf();
    let mut s = scene(0);
    for state in [Watch { until: 10 }, Shadow, Retreat(RetreatReason::Caution)] {
        w.state = state;
        s.visible = true;
        assert!(w.guarding(&s));
        s.visible = false;
        assert!(!w.guarding(&s));
    }
    s.visible = true;
    for state in [Idle, Search { until: 35 }, Attack(Motive::Hunt)] {
        w.state = state;
        assert!(!w.guarding(&s));
    }
    w.state = Retreat(RetreatReason::Recovery);
    w.psyche.fatigue = 0.9;
    assert!(w.guarding(&s));
    w.psyche.fear = 0.61;
    assert!(!w.guarding(&s));
    w.psyche.fear = 0.5;
    s.baby = true;
    assert!(!w.guarding(&s));
    s.baby = false;
    w.body.frighten(120);
    assert!(!w.guarding(&s));
}

#[test]
fn daylight_retreat_finishes_its_step_and_fire_breaks_the_stance() {
    let mut w = wolf();
    let mut s = scene(0);
    s.night = false;
    s.d = 5.9;
    update(&mut w, &s);
    assert!(w.guarding(&s));
    s.d = 6.3;
    s.now = 5;
    update(&mut w, &s);
    assert_eq!(w.state, Retreat(RetreatReason::Caution));
    assert!(w.guarding(&s));
    let mut frightened = w;
    s.now = 10;
    frightened.step(&s, true, || unreachable!());
    assert_eq!(frightened.state, Retreat(RetreatReason::Fire));
    assert!(!frightened.guarding(&s));
    s.d = 7.5;
    update(&mut w, &s);
    assert_eq!(w.state, Idle);
    assert!(!w.guarding(&s));
}

#[test]
fn search_freezes_the_fix_and_preserves_both_deadlines() {
    let mut w = probing(0);
    let mut hidden = scene(60);
    hidden.visible = false;
    hidden.d = 1.;
    update(&mut w, &hidden);
    assert_eq!(w.last_seen, Some([8., 0., 0.]));
    assert_eq!(w.state, Search { until: 70 });
    let mut late = w;
    update(&mut late, &scene(70));
    assert_eq!(late.state, Retreat(RetreatReason::Recovery));
    update(&mut w, &scene(65));
    assert_eq!(w.state, Shadow);
    update(&mut w, &scene(70));
    assert_eq!(w.state, Attack(Motive::Hunt));
    hidden.now = 160;
    update(&mut w, &hidden);
    assert_eq!(w.state, Search { until: 170 });
    update(&mut w, &scene(165));
    assert_eq!(w.state, Attack(Motive::Hunt));
    update(&mut w, &scene(170));
    assert_eq!(w.state, Retreat(RetreatReason::Recovery));
    w.reset_target(Some(20));
    assert_eq!(w.last_seen, None);
    assert_eq!(w.psyche.interest, 0.);
}

#[test]
fn fire_beats_the_roll_and_fear_outlasts_the_flame() {
    let mut w = probing(0);
    w.step(&scene(70), true, || unreachable!());
    assert_eq!(w.state, Retreat(RetreatReason::Fire));
    assert_eq!(w.psyche.gap(), 14.);
    assert!(w.attempt.is_none());
    update(&mut w, &scene(80));
    assert_eq!(w.state, Retreat(RetreatReason::Recovery));
    assert!((w.psyche.fear - 0.9).abs() < 0.001);
    update(&mut w, &scene(115));
    assert!(matches!(w.state, Watch { .. }));
}

#[test]
fn fleeing_leader_keeps_running_past_both_normal_ranges_until_sight_breaks() {
    let mut leader = wolf();
    leader.step(&scene(0), true, || unreachable!());
    let mut lone = leader;
    for now in (5..=250).step_by(5) {
        let mut s = scene(now);
        s.d = 8. + now as f64 * 0.47;
        s.wolves.leading_flight = leader.leader_flight();
        update(&mut leader, &s);
        assert!(leader.reported_flight(now).is_some());
        assert_eq!(leader.psyche.fear, 1.);
        assert!(leader.attempt.is_none());
    }
    // The same shock wears off normally without the leader signal.
    let mut distant = scene(60);
    distant.d = 32.;
    update(&mut lone, &distant);
    assert_eq!(lone.state, Idle);

    let mut hidden = Surroundings {
        now: 255,
        ..Default::default()
    };
    hidden.wolves.leading_flight = leader.leader_flight();
    hidden.wolves.report = Some([15., 0., 0.]);
    leader.reset_target(None);
    update(&mut leader, &hidden);
    assert!(leader.leader_flight().is_none());
    assert!(leader.psyche.fear < 1.);
    assert!(leader.last_seen.is_none());
}

#[test]
fn switching_visible_threats_during_flight_does_not_restart_the_hunt() {
    let mut leader = wolf();
    leader.step(&scene(0), true, || unreachable!());
    let mut s = scene(100);
    s.d = 60.;
    // An old alarm mustn't scare others, but the resuming leader can
    // still see a threat for itself, even if it is a different player.
    assert!(leader.reported_flight(s.now).is_none());
    s.wolves.leading_flight = leader.leader_flight();
    leader.reset_target(Some(11));
    update(&mut leader, &s);
    assert!(leader.reported_flight(s.now).is_some());
    assert_eq!(leader.body.target, Some(11));
    assert_eq!(leader.last_seen, Some([60., 0., 0.]));
}

#[test]
fn critical_health_blocks_hunting_but_not_rejoining_after_a_scare() {
    for hp in [7. / 20., 4. / 20.] {
        let mut w = wolf();
        assert!(w.body.injury(0, hp, true));
        let mut s = scene(0);
        s.d = 4.;
        update(&mut w, &s);
        assert_eq!(w.state, Retreat(RetreatReason::Injury));
        w.reset_target(None);
        for now in (5..=190).step_by(5) {
            update(
                &mut w,
                &Surroundings {
                    now,
                    ..Default::default()
                },
            );
            if now < 140 {
                assert_eq!(w.state, Retreat(RetreatReason::Injury));
            }
        }
        // The injury hasn't healed. A calm Idle wolf can use pack navigation.
        assert!(w.body.afraid(190));
        assert_eq!(w.state, Idle);
        assert!(!w.psyche.reluctant());

        w.reset_target(Some(10));
        s.now = 195;
        s.d = SAFE_GAP;
        s.wolves.hit_until = 250;
        s.wolves.report = Some([s.d, 0., 0.]);
        update(&mut w, &s);
        assert_eq!(w.state, Idle);
        assert!(w.attempt.is_none());
        s.now = 200;
        s.d -= 0.1;
        update(&mut w, &s);
        assert_eq!(w.state, Retreat(RetreatReason::Injury));
        assert!(w.psyche.panicked());
    }
}

#[test]
fn critical_wolf_loaded_far_from_the_player_can_move_immediately() {
    let mut w = Brain::default();
    assert!(!w.body.injury(100, 7. / 20., false));
    let s = Surroundings {
        now: 100,
        ..Default::default()
    };
    update(&mut w, &s);
    assert_eq!(w.state, Idle);
    assert_eq!(w.psyche.fear, 0.);
    w.step(&s, true, || unreachable!());
    assert_eq!(w.state, Retreat(RetreatReason::Fire));
    assert_eq!(w.psyche.fear, 1.);
}

#[test]
fn no_attack_during_an_alarm_on_peaceful_or_when_young() {
    for case in 0..6 {
        let mut w = probing(0);
        update(&mut w, &scene(70));
        let mut s = scene(75);
        s.d = 1.;
        s.wolves.hit_until = 135;
        match case {
            0 => s.peaceful = true,
            1 => s.baby = true,
            2 => w.body.frighten(255),
            3 => assert!(w.body.injury(75, 0.7, true)),
            4 => {
                w.body.injury(75, 0.35, true);
                s.now = 240;
                s.wolves.hit_until = 300;
            }
            _ => w.psyche.fatigue = 0.9,
        }
        if case == 5 {
            s.wolves.hit_until = 0;
        }
        update(&mut w, &s);
        assert!(matches!(w.state, Idle | Retreat(_)));
        assert!(w.attempt.is_none());
    }
}

#[test]
fn individual_defence_and_independent_daylight_support() {
    let mut s = scene(100);
    s.night = false;
    s.attacker = true;
    let (mut victim, mut helper, mut other) = (wolf(), wolf(), wolf());
    assert!(!victim.body.injury(s.now, 0.95, true));
    update(&mut victim, &s);
    assert_eq!(victim.state, Attack(Motive::Defend { until: 160 }));
    victim.landed_bite(100);
    s.now = 145;
    update(&mut victim, &s);
    assert_eq!(victim.state, Idle);
    s.attacker = false;
    s.now = 105;
    s.wolves.hit_until = 160;
    for (w, roll) in [(&mut helper, 0), (&mut other, 65535)] {
        w.observe(&s, [0.; 3], [8., 0., 0.]);
        w.step(&s, false, || Some(0x10000 | roll));
        assert_eq!(w.state, Shadow);
    }
    s.now = 120;
    update(&mut helper, &s);
    update(&mut other, &s);
    assert_eq!(helper.state, Attack(Motive::Hunt));
    assert_eq!(other.state, Retreat(RetreatReason::Recovery));
}

#[test]
fn retreat_can_turn_into_a_short_counter_only_for_a_persistent_pursuer() {
    let mut w = wolf();
    w.state = Retreat(RetreatReason::Recovery);
    w.retreat_until = 40;
    let mut s = scene(0);
    s.night = false;
    s.d = 5.;
    for i in 0..=3 {
        s.now = i * 5;
        w.observe(&s, [0., 0., 5. + i as f64], [0., 0., i as f64]);
        w.step(&s, false, || unreachable!());
        if i < 3 {
            assert_eq!(w.state, Retreat(RetreatReason::Recovery));
        }
    }
    assert_eq!(w.state, Attack(Motive::Counter { until: 45 }));
    s.now = 45;
    update(&mut w, &s);
    assert_eq!(w.state, Retreat(RetreatReason::Recovery));
}

#[test]
fn pausing_breaking_sight_or_swapping_pursuers_cannot_trigger_a_bite() {
    let mut w = wolf();
    w.state = Retreat(RetreatReason::Recovery);
    w.retreat_until = 40;
    w.body.next_hit = 20;
    let mut s = scene(0);
    s.night = false;
    s.d = 5.;
    for i in 0..=3 {
        s.now = 5 * i;
        w.observe(&s, [0., 0., 5. + i as f64], [0., 0., i as f64]);
        w.step(&s, false, || unreachable!());
    }
    assert!(matches!(w.state, Watch { .. }));
    s.now = 20;
    for case in 0..4 {
        let mut next = w;
        let mut sample = Surroundings { ..s };
        match case {
            0 => sample.visible = false,
            1 => next.reset_target(Some(17)),
            2 => sample.allies = 1,
            _ => {}
        }
        let z = if case == 3 { 3. } else { 4. };
        next.observe(&sample, [0., 0., z + 5.], [0., 0., z]);
        next.step(&sample, false, || unreachable!());
        assert!(!matches!(next.state, Attack(_)));
    }
    w.observe(&s, [0., 0., 9.], [0., 0., 4.]);
    w.step(&s, false, || unreachable!());
    assert_eq!(w.state, Attack(Motive::Counter { until: 50 }));
}

#[test]
fn repeated_light_damage_interrupts_defence_but_a_heavy_hit_ends_it() {
    let mut w = wolf();
    let mut s = scene(100);
    s.attacker = true;
    assert!(!w.body.injury(100, 0.9, true));
    update(&mut w, &s);
    assert_eq!(w.state, Attack(Motive::Defend { until: 160 }));
    s.now = 110;
    assert!(!w.body.injury(110, 0.8, true));
    for now in [110, 115, 120] {
        s.now = now;
        s.wolves.leading_flight = w.leader_flight();
        update(&mut w, &s);
        assert_eq!(w.state, Retreat(RetreatReason::Flinch));
        assert!(w.guarding(&s) && !w.psyche.panicked());
        assert_eq!(w.leader_flight(), None);
        assert_eq!(w.reported_flight(now + 3), None);
    }
    s.now = 125;
    update(&mut w, &s);
    assert_eq!(w.state, Attack(Motive::Defend { until: 170 }));
    assert!(w.body.injury(130, 0.5, true));
    s.now = 130;
    update(&mut w, &s);
    assert_eq!(w.state, Retreat(RetreatReason::Injury));
    assert_eq!(w.body.wound_until, 270);
    assert_eq!(w.reported_flight(131), Some(RetreatReason::Injury));
}

#[test]
fn danger_overrides_a_flinch_but_local_retreat_cannot_recall_the_pack() {
    let mut w = wolf();
    w.body.injury(0, 0.95, true);
    w.body.injury(15, 0.9, true);
    let mut s = scene(15);
    let mut scared = w;
    scared.body.frighten(195);
    update(&mut scared, &s);
    assert_eq!(scared.leader_flight(), Some(RetreatReason::DeathAlarm));
    scared.step(&s, true, || unreachable!());
    assert_eq!(scared.leader_flight(), Some(RetreatReason::Fire));
    s.now = 30;
    s.allies = 1;
    update(&mut w, &s);
    assert_eq!(w.state, Retreat(RetreatReason::Avoid));
    assert!(w.psyche.panicked());
    assert_eq!(w.reported_flight(32), None);
    s.wolves.follow = true;
    s.now = 35;
    update(&mut w, &s);
    assert_eq!(w.reported_flight(37), Some(RetreatReason::Follow));
    assert_eq!(w.leader_flight(), None);
}

#[test]
fn normal_hunts_require_confirmed_sight_and_respect_coats_and_daylight() {
    let mut w = wolf();
    let mut s = scene(0);
    s.d = super::HUNT_RANGE;
    update(&mut w, &s);
    assert_eq!(w.state, Idle);
    s.d = 10.;
    s.coat = true;
    s.now = 5;
    update(&mut w, &s);
    assert_eq!(w.state, Idle);
    update(&mut w, &scene(10));
    assert!(matches!(w.state, Watch { .. }));
    s.now = 15;
    s.coat = false;
    s.visible = false;
    update(&mut w, &s);
    assert_eq!(w.state, Idle);
    update(&mut w, &scene(20));
    assert_eq!(w.state, Watch { until: 30 });
    let mut w = probing(0);
    s.visible = true;
    s.night = false;
    s.now = 20;
    update(&mut w, &s);
    assert_eq!(w.state, Retreat(RetreatReason::Recovery));
    assert!(w.attempt.is_none());
}
