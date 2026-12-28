//! Connected groups of skills. Pack only justified nodes, never reserve
//! a space or draw a dangling edge for a future discovery.
use super::*;
use Skill::*;

const GROUPS: [[Skill; 3]; 3] = [[Stone, Cord, Haft], [Fire, Keep, Cook], [Hunt, Bind, Gear]];

fn learned(guides: &[Guide], skill: Skill) -> bool {
    guides.iter().any(|g| g.skill == Some(skill) && g.done)
}

impl Journal {
    pub(super) fn discoveries(&self, next: &[Guide]) -> Vec<Skill> {
        GROUPS
            .into_iter()
            .flatten()
            .filter(|&s| learned(next, s) && !learned(&self.guides, s))
            .collect()
    }

    pub(super) fn nodes(&self) -> Vec<Skill> {
        GROUPS
            .into_iter()
            .flatten()
            .filter(|s| self.guides.iter().any(|g| g.skill == Some(*s)))
            .collect()
    }
    pub(super) fn first_node(&self) -> Option<Skill> {
        let nodes = self.nodes();
        nodes
            .iter()
            .copied()
            .find(|&n| learned(&self.guides, n))
            .or_else(|| nodes.first().copied())
    }
    pub(super) fn routes(&self) -> Vec<usize> {
        let mut list: Vec<_> = self
            .guides
            .iter()
            .enumerate()
            .filter(|(_, g)| g.skill.is_some() && g.skill == self.nav.node)
            .map(|(i, _)| i)
            .collect();
        list.sort_by_key(|&i| !self.guides[i].done);
        list
    }
    fn mark(&self, g: Guide) -> Option<usize> {
        let id = match g.topic {
            "spark" | "ignite" => "civilization:pyrite",
            "drill" => "civilization:fire_bow",
            "bank" | "carry" | "borrow" => HEARTH,
            _ => &g.recipe()?.outputs[0].ids[0],
        };
        index(id).filter(|&i| self.visible_item(i))
    }
    pub(super) fn draw_tree(&self, h: &dyn ClientHost, p: &mut Page, x: f32, y: f32, w: f32) {
        let t = |k: &str| tr(h, k);
        let nodes = self.nodes();
        let groups: Vec<_> = GROUPS
            .iter()
            .filter(|group| group.iter().any(|s| nodes.contains(s)))
            .collect();
        let gap = 16.;
        let cw = ((w - 24. - 2. * gap) / 3.).floor();
        let mut points = vec![];
        for (row, group) in groups.iter().enumerate() {
            let shown: Vec<_> = group
                .iter()
                .copied()
                .filter(|s| nodes.contains(s))
                .collect();
            let start = x + ((w + gap - (cw + gap) * shown.len() as f32) / 2.).floor();
            for (n, node) in shown.into_iter().enumerate() {
                let top = match groups.len() {
                    3 => 24. + row as f32 * 39.,
                    2 => 40. + row as f32 * 49.,
                    _ => 64.,
                };
                points.push((node, [start + n as f32 * (cw + gap), y + top, cw, 37.]));
            }
        }
        let rect = |s| points.iter().find(|(n, _)| *n == s).map(|v| v.1);
        for (a, b) in [
            (Stone, Cord),
            (Cord, Haft),
            (Stone, Haft),
            (Fire, Keep),
            (Fire, Cook),
            (Hunt, Bind),
            (Bind, Gear),
        ] {
            if !learned(&self.guides, a) {
                continue;
            }
            if let (Some(from), Some(to)) = (rect(a), rect(b)) {
                let solid = learned(&self.guides, b);
                let wide = to[0] - from[0] > cw + gap + 1.;
                if wide && groups.len() == 3 {
                    continue;
                }
                if wide {
                    let top = if a == Fire {
                        from[1] + 44.
                    } else {
                        from[1] - 8.
                    };
                    let begin = from[0] + cw / 2.;
                    let end = to[0] + cw / 2.;
                    p.branch(begin, from[1] + 18., begin, top, solid);
                    p.branch(begin, top, end, top, solid);
                    p.branch(end, top, end, to[1] + 18., solid);
                } else {
                    p.branch(from[0] + cw, from[1] + 18., to[0], to[1] + 18., solid);
                }
            }
        }
        for (node, r) in points {
            let known = learned(&self.guides, node);
            let Some((i, &g)) = self
                .guides
                .iter()
                .enumerate()
                .find(|(_, g)| g.skill == Some(node) && g.done == known)
            else {
                continue;
            };
            let focus = self.nav.node == Some(node);
            let hot = inside(r, p.mouse);
            let ink = if hot {
                RUST
            } else if known {
                GREEN
            } else {
                MUTED
            };
            let [u, v, width, height] = r;
            p.d.fill([u + 1., v + 2., width, height], 0xffd5b684);
            p.d.fill(r, ink);
            p.d.fill(
                [u + 1., v + 1., width - 2., height - 2.],
                if hot {
                    0xfff9d79c
                } else if focus {
                    0xfffff8df
                } else {
                    0xfff8e2b9
                },
            );
            if focus {
                p.d.fill([u + 1., v + 1., 3., height - 2.], ink);
            }
            let mut dx = u + 6.;
            if known && let Some(k) = self.mark(g).and_then(|i| self.icons[i]) {
                p.d.item(k, [dx, v + 9.], 18.);
                dx += 21.;
            }
            let title = if known {
                t(node.title())
            } else {
                self.guide_text(h, g, "title")
            };
            let label = if known {
                "master"
            } else if g.ready {
                "explore"
            } else {
                "clue"
            };
            p.text(dx, v + 7., &p.fit(&title, u + width - dx - 3.), INK);
            p.text(dx, v + 21., &p.fit(&t(label), u + width - dx - 5.), ink);
            if known && self.guides.iter().any(|g| g.skill == Some(node) && !g.done) {
                p.text(u + width - 10., v + 21., "?", RUST);
            }
            p.hits.push((
                r,
                if known {
                    Action::Node(node)
                } else {
                    Action::Guide(i)
                },
            ));
        }
        p.d.fill([x, y + 141., w, 83.], 0xfff4dbac);
        p.d.fill([x, y + 141., w, 1.], 0xffbd9561);
        let list = self.routes();
        let pos = self.nav.route.min(list.len().saturating_sub(1));
        let Some(&i) = list.get(pos) else { return };
        let g = self.guides[i];
        let u = x + 12.;
        p.text(u, y + 152., &p.fit(&self.guide_title(h, g), w - 112.), RUST);
        p.arrows(x + w - 89., y + 149., 78., pos, list.len(), false);
        let note = if g.done {
            t(&format!("{}.note", g.skill.unwrap().title()))
        } else {
            self.guide_text(h, g, "hint")
        };
        p.paragraph([u, y + 168., w - 24., 30.], &note);
        p.button(
            [u, y + 201., 96., 16.],
            &t(if g.done { "review" } else { "clues" }),
            Action::Guide(i),
            true,
        );
        if g.done
            && let Some(k) = self.mark(g)
        {
            p.button(
                [u + 102., y + 201., 96., 16.],
                &self.names[k],
                Action::Select(k),
                false,
            );
        }
        if g.done
            && let Some(&q) = list.iter().find(|&&j| !self.guides[j].done)
        {
            p.button(
                [x + w - 90., y + 201., 79., 16.],
                &t("clues"),
                Action::Guide(q),
                false,
            );
        }
    }
}

impl Page<'_> {
    fn branch(&mut self, x: f32, y: f32, x2: f32, y2: f32, solid: bool) {
        let dx = (x2 - x).abs();
        let dy = (y2 - y).abs();
        let x = x.min(x2);
        let y = y.min(y2);
        if solid {
            self.d.fill([x, y, dx + 1., dy + 1.], GREEN);
        } else {
            for at in (0..dx.max(dy) as usize).step_by(5) {
                let k = at as f32;
                self.d.fill(
                    if dx > 0. {
                        [x + k, y, 3., 1.]
                    } else {
                        [x, y + k, 1., 3.]
                    },
                    MUTED,
                );
            }
        }
    }
}
