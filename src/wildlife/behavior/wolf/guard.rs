//! A short stance between two decisions. Use only a position actually seen
//! by this wolf. Turning and taking a step do not query the player again.
use super::super::*;

const BACK_SPEED: f64 = 0.095;
const SIDE_SPEED: f64 = 0.155;

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Guard {
    eyes: Point,
    step: Point,
}

impl Guard {
    pub fn watch(eyes: Point) -> Self {
        Self {
            eyes,
            step: [0.; 3],
        }
    }

    pub fn back_off(&mut self, h: &dyn Host, a: EntityRef, pos: Point, gap: f64) {
        let [x, _, z] = movement::bearing(self.eyes, pos);
        let room = gap - (pos[0] - self.eyes[0]).hypot(pos[2] - self.eyes[2]);
        if room <= 0. {
            return;
        }
        let speed = BACK_SPEED.min(room / THINK_INTERVAL as f64);
        // Keep a component away from the player even when a wall blocks
        // the direct retreat. With no safe footing, hold rather than fall.
        for [dx, dz] in [
            [x, z],
            [0.6 * x + 0.8 * z, 0.6 * z - 0.8 * x],
            [0.6 * x - 0.8 * z, 0.6 * z + 0.8 * x],
        ] {
            let step = [dx * speed, 0., dz * speed];
            if can_step(h, a, pos, step) {
                self.step = step;
                break;
            }
        }
    }

    // Navigation can handle walking forwards. On the flank, a short
    // sidestep keeps the wolf from turning its back to reach a side goal.
    pub fn sidestep(&mut self, h: &dyn Host, a: EntityRef, pos: Point, goal: Point) -> bool {
        let [x, _, z] = movement::bearing(pos, goal);
        let [fx, _, fz] = movement::bearing(pos, self.eyes);
        let step = [x * SIDE_SPEED, 0., z * SIDE_SPEED];
        if x * fx + z * fz < 0.7 && can_step(h, a, pos, step) {
            self.step = step;
            true
        } else {
            false
        }
    }

    pub fn tick(self, h: &mut dyn ServerHost, m: MobRef) {
        let a = m.entity();
        if self.step != [0.; 3] && a.on_ground(h) == Some(true) {
            // A collision-resolved step leaves gravity and knockback intact.
            a.move_self(h, self.step);
        }
        let Some(from) = a.eye_position(h) else {
            return;
        };
        let Some(yaw) = movement::heading(movement::bearing(from, self.eyes)) else {
            return;
        };
        let horizontal = (from[0] - self.eyes[0]).hypot(from[2] - self.eyes[2]);
        let pitch = (from[1] - self.eyes[1]).atan2(horizontal).to_degrees() as f32;
        // LookControl is short-lived. Refresh it after the template's move
        // control has run, and keep the gaze inside the model's neck limit.
        let body = if m.is_done(h) == Some(false) {
            torso(yaw, a.rotation(h).map_or(yaw, |r| r[0]))
        } else {
            yaw
        };
        m.look_at(h, self.eyes);
        a.set_rotation(h, body, pitch.clamp(-28., 28.));
        let _ = a.set_body_yaw(h, body);
        a.set_head_yaw(h, yaw);
    }
}

fn torso(look: f32, heading: f32) -> f32 {
    let delta = (heading - look + 180.).rem_euclid(360.) - 180.;
    look + delta.clamp(-35., 35.)
}

// Check one decision's worth of ground before leaving the pathfinder.
// The actual small steps still collide with any newly placed block.
fn can_step(h: &dyn Host, a: EntityRef, pos: Point, step: Point) -> bool {
    let Some(l) = a.level(h) else { return false };
    let Some([[x0, y0, z0], [x1, y1, z1]]) = a.bounding_box(h) else {
        return false;
    };
    let [dx, _, dz] = step.map(|v| v * THINK_INTERVAL as f64);
    let [x, y, z] = [pos[0] + dx, pos[1], pos[2] + dz];
    let swept = [
        x0 + dx.min(0.),
        y0 + 0.01,
        z0 + dz.min(0.),
        x1 + dx.max(0.),
        y1,
        z1 + dz.max(0.),
    ];
    a.on_ground(h) == Some(true)
        && l.has_collisions(h, swept) == Some(false)
        && l.has_collisions(h, [x - 0.1, y - 0.4, z - 0.1, x + 0.1, y + 0.01, z + 0.1])
            == Some(true)
        && l.fluid_height(h, [x, y, z].map(|v| v.floor() as i32)) == Some(0.)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn body_turns_by_the_short_arc_with_room_for_the_head_to_track() {
        assert_eq!(torso(179., -179.), 181.);
        assert_eq!(torso(-179., 179.), -181.);
        assert_eq!(torso(45., 32.), 32.);
        assert_eq!(torso(0., 90.), 35.);
        assert_eq!(torso(0., -90.), -35.);
    }
}
