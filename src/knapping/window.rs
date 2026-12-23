use super::*;
use mod_api::{
    ClientHost, IPayloadContext, PayloadCodec, PayloadId, PlayerRef, ToClient, ToServer,
};

const MOD: &str = "civilization";

#[derive(PayloadCodec)]
struct Input {
    session: i64,
    close: bool,
    cursor: i32,
}

#[derive(PayloadCodec)]
struct View {
    session: i64,
    open: bool,
    active: bool,
    material: i32,
    target: i32,
    progress: i32,
    flaws: i32,
    center: i32,
    width: i32,
    cursor: i32,
    step: i32,
    feedback: String,
    remaining: i32,
    cooldown: i32,
}

static UP: OnceLock<ToServer<Input>> = OnceLock::new();
static DOWN: OnceLock<ToClient<View>> = OnceLock::new();

pub(super) fn register(r: &mut dyn Registrar) {
    let mut handlers = r.payload_handlers();
    let mut channels = handlers.registrar("1");
    let _ = UP
        .set(channels.play_to_server_typed(PayloadId("civilization:strike".into()), receive_input));
    let _ = DOWN.set(
        channels.play_to_client_typed(PayloadId("civilization:knapping".into()), receive_view),
    );
}

fn receive_input(msg: Input, ctx: &mut dyn IPayloadContext) -> Result<(), String> {
    let player = ctx.player().map_err(|e| format!("{e:?}"))?;
    let host = ctx.server_host().map_err(|e| format!("{e:?}"))?;
    let current = ACTIVE_KNAPPERS.lock().unwrap().get(&player.uuid()).copied();
    if let Some((pos, token)) = current {
        if token == msg.session {
            strike(host, player, pos, (!msg.close).then_some(msg.cursor));
        }
    }
    Ok(())
}

fn receive_view(msg: View, ctx: &mut dyn IPayloadContext) -> Result<(), String> {
    let host = ctx.client_host().map_err(|e| format!("{e:?}"))?;
    update(host, msg);
    Ok(())
}

pub(super) fn sync(
    host: &mut dyn ServerHost,
    player: PlayerRef,
    core: &CoreState,
    hammer: Option<HammerSpec>,
    open: bool,
) -> bool {
    let Some((_, session)) = ACTIVE_KNAPPERS.lock().unwrap().get(&player.uuid()).copied() else {
        return false;
    };
    let msg = View {
        session,
        open,
        active: hammer.is_some(),
        material: core.material.index() as i32,
        target: core.target as i32,
        progress: core.progress,
        flaws: core.flaws,
        center: core.sweet_center,
        width: hammer.map_or(0, |h| core.width(h)),
        cursor: core.cursor(),
        step: core.material.phase_step(),
        feedback: core.feedback.clone(),
        remaining: core.feedback_ticks,
        cooldown: (STRIKE_COOLDOWN_TICKS as i32 - core.idle_ticks).max(0),
    };
    DOWN.get()
        .is_some_and(|tx| tx.send(host, player, &msg).is_ok())
}

struct Panel {
    view: View,
    received: u64,
    pending: Option<i32>,
    displayed: i32,
    correction: f32,
}

impl Panel {
    fn cursor_at(&self, now: u64) -> f32 {
        let ticks = now.saturating_sub(self.received) as f32 / 50.;
        (self.view.cursor as f32
            + ticks.min(10.) * self.view.step as f32
            + self.correction * (1. - ticks / 4.).max(0.))
        .rem_euclid(2000.)
    }
}

static PANEL: Mutex<Option<Panel>> = Mutex::new(None);

fn update(host: &mut dyn ClientHost, msg: View) {
    if msg.open && !host.mod_screen_open(MOD) {
        send(host, msg.session, None);
        return;
    }
    let mut panel = PANEL.lock().unwrap();
    if !msg.open && panel.as_ref().map(|p| p.view.session) != Some(msg.session) {
        return;
    }
    if !msg.active {
        *panel = None;
        drop(panel);
        host.mod_screen_close(MOD);
        return;
    }
    let mut next = Panel {
        correction: 0.,
        received: host.millis(),
        pending: None,
        displayed: msg.cursor,
        view: msg,
    };
    if !next.view.open {
        if let Some(old) = panel.take() {
            // Ease small sync errors away over four ticks, including across the wrap.
            let previous = old.cursor_at(next.received);
            let error = (previous - next.view.cursor as f32 + 1000.).rem_euclid(2000.) - 1000.;
            if error.abs() <= 2. * next.view.step as f32 {
                next.correction = error;
            }
            next.pending = old.pending;
            next.displayed = old.displayed;
        }
    }
    *panel = Some(next);
}

fn send(host: &mut dyn ClientHost, session: i64, cursor: Option<i32>) {
    if let Some(tx) = UP.get() {
        let _ = tx.send(
            host,
            &Input {
                session,
                close: cursor.is_none(),
                cursor: cursor.unwrap_or_default(),
            },
        );
    }
}

// Screen input hooks are read-only. Flush the click with the cursor that
// was actually drawn, before the next frame, on the mutable client host.
pub(crate) fn flush(host: &mut dyn ClientHost) {
    let mut panel = PANEL.lock().unwrap();
    let Some(p) = panel.as_mut() else {
        return;
    };
    let session = p.view.session;
    if host.mod_screen() != Some(MOD) || host.millis().saturating_sub(p.received) > 2000 {
        *panel = None;
        drop(panel);
        host.mod_screen_close(MOD);
        send(host, session, None);
    } else if let Some(cursor) = p.pending.take() {
        drop(panel);
        send(host, session, Some(cursor));
    }
}

pub(crate) fn click(host: &dyn ClientHost, button: i32) -> Flow {
    if host.mod_screen() != Some(MOD) || !matches!(button, 0 | 1) {
        return Flow::Continue;
    }
    if let Some(p) = PANEL.lock().unwrap().as_mut() {
        p.pending.get_or_insert(p.displayed);
    }
    Flow::Cancel
}

fn center_text(d: &mut dyn mod_api::DrawContext, text: &str, x: f32, y: f32, color: u32) {
    let left = (x - d.text_width(text) / 2.).round();
    d.text(text, [left, y], color, false);
}

pub(crate) fn draw(host: &dyn ClientHost, d: &mut dyn mod_api::DrawContext) {
    if host.mod_screen() != Some(MOD) {
        return;
    }
    let mut panel = PANEL.lock().unwrap();
    let Some(p) = panel.as_mut() else {
        return;
    };
    let v = &p.view;
    let Some(&mat) = Material::ALL.get(v.material as usize) else {
        return;
    };
    let Some(&target) = [
        Target::Flake,
        Target::Blade,
        Target::Spearhead,
        Target::AxeHead,
    ]
    .get(v.target as usize) else {
        return;
    };
    let now = host.millis();
    let ticks = now.saturating_sub(p.received) as f32 / 50.;
    let cursor = p.cursor_at(now);
    p.displayed = cursor.round() as i32;
    let [w, h] = d.size();
    let x = (w / 2.).floor();
    let y = (h / 2.).floor() - 71.;
    d.fill([0., 0., w, h], 0x8309080b);
    // Bevelled container frame and recessed work surface.
    for (inset, color) in [
        (0., 0xff120f12),
        (1., 0xfff4eee0),
        (3., 0xff706b66),
        (5., 0xffc7c2b9),
    ] {
        d.fill(
            [
                x - 120. + inset,
                y + inset,
                240. - 2. * inset,
                142. - 2. * inset,
            ],
            color,
        );
    }
    d.fill([x - 117., y + 3., 232., 134.], 0xffc7c2b9);
    let ink = 0xff332d29;
    if let Some(keys) = KNAPPING_KEYS.get() {
        d.item(keys.raw_items[mat.index()], [x - 108., y + 9.], 18.);
        if let Some(&item) = keys.outputs.get(&(mat, target)) {
            d.item(item, [x + 90., y + 9.], 18.);
        }
    }
    center_text(
        d,
        &format!("打制   {} · {}", mat.display_name(), target.display_name()),
        x,
        y + 14.,
        ink,
    );
    let hits = hits_required(mat, target);
    d.text(
        &format!("进度  {} / {}", v.progress, hits),
        [x - 105., y + 33.],
        ink,
        false,
    );
    let flaws = if target == Target::Flake {
        format!("瑕疵 {}  石片不碎", v.flaws)
    } else {
        format!("瑕疵 {} / {}", v.flaws, mat.max_flaws())
    };
    let right = x + 105. - d.text_width(&flaws);
    d.text(&flaws, [right, y + 33.], ink, false);
    d.fill([x - 108., y + 48., 216., 50.], 0xfff6f1e4);
    d.fill([x - 109., y + 47., 217., 50.], 0xff625d58);
    d.fill([x - 107., y + 49., 214., 48.], 0xff27262b);
    let left = x - 100.;
    d.fill([left, y + 61., 200., 12.], 0xff58535a);
    for i in 0..=20 {
        let height = if i % 5 == 0 { 5. } else { 2. };
        d.fill(
            [left + i as f32 * 10., y + 59. - height, 1., height],
            0xffa49d92,
        );
    }
    let sweet = left + v.center as f32 * 0.2;
    for (half, color) in [(v.width / 2, 0xff51b992), (v.width * 2 / 10, 0xffffca59)] {
        let radius = half as f32 * 0.2;
        d.fill([sweet - radius, y + 61., 2. * radius, 12.], color);
    }
    let needle = left + cursor.min(2000. - cursor) * 0.2;
    d.fill([needle - 2., y + 55., 4., 22.], 0xff161418);
    d.fill([needle - 1., y + 54., 2., 22.], 0xffffffff);
    d.fill([needle - 3., y + 53., 6., 3.], 0xffffffff);
    let (label, color) = if ticks < v.remaining as f32 {
        (
            v.feedback.as_str(),
            if v.feedback.starts_with("偏") {
                0xffff9381
            } else {
                0xffffd681
            },
        )
    } else {
        ("绿色命中   金色完美", 0xffeee6da)
    };
    center_text(d, label, x, y + 82., color);
    let ready =
        (1. - (v.cooldown as f32 - ticks).max(0.) / STRIKE_COOLDOWN_TICKS as f32).clamp(0., 1.);
    d.fill([left, y + 104., 200., 3.], 0xff817a75);
    d.fill([left, y + 104., 200. * ready, 3.], 0xff347962);
    center_text(d, "左键或右键敲击     Esc 暂停", x, y + 118., ink);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn client_moves_between_ticks_and_eases_across_wrap() {
        let panel = Panel {
            view: View {
                session: 1,
                open: false,
                active: true,
                material: 0,
                target: 0,
                progress: 0,
                flaws: 0,
                center: 500,
                width: 200,
                cursor: 10,
                step: 38,
                feedback: String::new(),
                remaining: 0,
                cooldown: 0,
            },
            received: 100,
            pending: None,
            displayed: 1990,
            correction: -20.,
        };
        assert_eq!(panel.cursor_at(100), 1990.);
        assert_eq!(panel.cursor_at(125), 11.5);
        assert_eq!(panel.cursor_at(300), 162.);
        assert_eq!(panel.cursor_at(600), panel.cursor_at(1600));
    }
}
