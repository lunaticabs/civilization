//! One server-side step into reach of a world-space animation. Never keep
//! teleporting a player who is walking away, or bypass a blocked approach.
use mod_api::*;

type Point = [f64; 3];
type Pos = [i32; 3];

#[derive(Clone, Copy)]
pub enum Task {
    Drill,
    Chop,
}

impl Task {
    fn aim(self, [x, y, z]: Pos) -> Point {
        [
            x as f64 + 0.5,
            y as f64
                + match self {
                    Self::Drill => 0.12,
                    Self::Chop => 0.5,
                },
            z as f64 + 0.5,
        ]
    }
    pub fn close(self, feet: Point, pos: Pos) -> bool {
        let [x, y, z] = self.aim(pos);
        let distance = (x - feet[0]).hypot(z - feet[2]);
        match self {
            Self::Drill => distance <= 1.001 && (y - feet[1] - 0.12).abs() <= 0.51,
            Self::Chop => distance <= 2.001 && (y - feet[1] - 1.35).abs() <= 1.25,
        }
    }

    pub fn start(self, h: &mut dyn ServerHost, p: PlayerRef, pos: Pos) -> bool {
        if self.approach(h, p, pos).is_some() {
            return true;
        }
        let _ = p.action_bar(h, crate::lang::tr("action.civilization.no_footing"));
        false
    }

    fn approach(self, h: &mut dyn ServerHost, p: PlayerRef, pos: Pos) -> Option<()> {
        let e = p.entity();
        let l = p.level(h)?;
        let from = e.position(h)?;
        if e.is_passenger(h)? || e.is_vehicle(h)? || !e.on_ground(h)? {
            return None;
        }
        if self.close(from, pos) {
            return Some(());
        }
        let eye = e.eye_position(h)?;
        let border = l.world_border(h)?;
        let (to, rotation) = self.alignment(
            from,
            eye[1],
            pos,
            |a, b| clear_on_level(h, l, e, border, a, b).unwrap_or(false),
            |eyes, aim| l.clip(h, eyes, aim, ClipBlock::Outline, ClipFluid::None),
        )?;
        if !e.teleport_to(h, to, Some(rotation)) {
            return None;
        }
        let _ = e.set_velocity(h, [0.; 3]);
        Some(())
    }

    fn alignment(
        self,
        from: Point,
        eye_y: f64,
        pos: Pos,
        clear: impl FnMut(Point, Point) -> bool,
        clip: impl FnOnce(Point, Point) -> Option<ClipHit>,
    ) -> Option<(Point, [f32; 2])> {
        let to = self.destination(from, pos, clear)?;
        let aim = self.aim(pos);
        // The entire approach stays on the player's current floor.
        let eyes = [to[0], eye_y, to[2]];
        let hit = clip(eyes, aim)?;
        if hit.miss || hit.block != pos || hit.world_border {
            return None;
        }
        let [dx, dz] = [aim[0] - from[0], aim[2] - from[2]];
        let yaw = (-dx).atan2(dz).to_degrees() as f32;
        let pitch = (eyes[1] - aim[1])
            .atan2((aim[0] - to[0]).hypot(aim[2] - to[2]))
            .to_degrees() as f32;
        Some((to, [yaw, pitch]))
    }

    fn destination(
        self,
        from: Point,
        pos: Pos,
        mut clear: impl FnMut(Point, Point) -> bool,
    ) -> Option<Point> {
        let [x, _, z] = self.aim(pos);
        let (dx, dz) = (from[0] - x, from[2] - z);
        let distance = dx.hypot(dz);
        let radius = match self {
            Self::Drill => 1.,
            Self::Chop => 1.6,
        };
        if distance <= radius || distance > 6. {
            return None;
        }
        let end = [
            x + dx * radius / distance,
            from[1],
            z + dz * radius / distance,
        ];
        if !self.close(end, pos) {
            return None;
        }
        let n = ((distance - radius) * 8.).ceil() as usize;
        let mut last = from;
        for i in 1..=n {
            let next = std::array::from_fn(|j| from[j] + (end[j] - from[j]) * i as f64 / n as f64);
            if !clear(last, next) {
                return None;
            }
            last = next;
        }
        Some(end)
    }
}

fn clear_on_level(
    h: &dyn ServerHost,
    l: LevelRef,
    e: EntityRef,
    border: [f64; 4],
    a: Point,
    b: Point,
) -> Option<bool> {
    safe(
        border,
        a,
        b,
        |bounds| l.has_collisions(h, bounds),
        |low, high| {
            for other in l.entities_in(h, low, high)? {
                if other.id() != e.id()
                    && other.is_alive(h)?
                    && other.kind(h)?.id(h) != "minecraft:item"
                {
                    return Some(true);
                }
            }
            Some(false)
        },
        |cell| {
            let fluid = l.fluid_height(h, cell)? as f64;
            Some((l.block_state(h, cell)?.block().id(h), fluid))
        },
    )
}

// Check the swept body, support under the destination and hazards at
// foot or head level independently of the level's collision backend.
fn safe(
    border: [f64; 4],
    a: Point,
    b: Point,
    collides: impl Fn([f64; 6]) -> Option<bool>,
    occupied: impl FnOnce(Point, Point) -> Option<bool>,
    read: impl Fn(Pos) -> Option<(String, f64)>,
) -> Option<bool> {
    let y = b[1];
    let x0 = a[0].min(b[0]) - 0.3;
    let z0 = a[2].min(b[2]) - 0.3;
    let x1 = a[0].max(b[0]) + 0.3;
    let z1 = a[2].max(b[2]) + 0.3;
    if x0 < border[0]
        || z0 < border[1]
        || x1 > border[2]
        || z1 > border[3]
        || collides([x0, y + 0.0001, z0, x1, y + 1.8, z1])?
        || !collides([
            b[0] - 0.01,
            y - 0.03,
            b[2] - 0.01,
            b[0] + 0.01,
            y,
            b[2] + 0.01,
        ])?
        || occupied([x0, y, z0], [x1, y + 1.8, z1])?
    {
        return Some(false);
    }
    for x in x0.floor() as i32..=x1.floor() as i32 {
        for z in z0.floor() as i32..=z1.floor() as i32 {
            for by in (y - 0.01).floor() as i32..=(y + 1.799).floor() as i32 {
                let (id, fluid) = read([x, by, z])?;
                if matches!(
                    id.as_str(),
                    "minecraft:fire"
                        | "minecraft:soul_fire"
                        | "minecraft:magma_block"
                        | "minecraft:cactus"
                        | "minecraft:campfire"
                        | "minecraft:soul_campfire"
                        | "minecraft:powder_snow"
                        | "minecraft:sweet_berry_bush"
                        | "minecraft:wither_rose"
                        | "minecraft:nether_portal"
                        | "minecraft:end_portal"
                        | "minecraft:end_gateway"
                        | "minecraft:pointed_dripstone"
                ) || (fluid > 0. && by as f64 + fluid > y)
                {
                    return Some(false);
                }
            }
        }
    }
    Some(true)
}

#[cfg(test)]
mod tests;
