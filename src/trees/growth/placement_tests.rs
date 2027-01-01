use super::*;
use crate::test_world::{feature::Terrain, register};

const ROOT: Pos = [4, 69, -3];

fn terrain() -> Terrain {
    register(|r| {
        Terrain::new(
            r,
            &[YOUNG, SMALL, "minecraft:spruce_sapling", "minecraft:stone"],
        )
    })
}

#[test]
fn the_vanilla_giant_choice_reaches_both_halves_of_the_sprout() {
    let mut world = terrain();
    world.set(ROOT, "minecraft:spruce_sapling");
    let mut feature = Some(String::from("minecraft:mega_pine"));
    intercept(
        &world,
        &mut BlockGrowFeatureEvent {
            pos: BlockPos::new(4, 69, -3),
            dimension: LevelDimension::Overworld,
            feature: &mut feature,
            cancelled: false,
        },
    );
    let name = feature.unwrap();
    assert_eq!(name, "civilization:sprout_mega_pine");
    let path = format!(
        "data/civilization/worldgen/feature/{}.json",
        name.strip_prefix("civilization:").unwrap()
    );
    let json: serde_json::Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    world.config.values.push((
        "tree".into(),
        DatapackValue::Text(json["tree"].as_str().unwrap().into()),
    ));
    // Vanilla removes the sapling before invoking its chosen feature.
    world.blocks.clear();
    assert!(Sprout(world.key(YOUNG)).place(&mut world, ROOT).unwrap());
    assert_eq!(world.blocks.len(), 2);
    for (i, part) in ["base", "crown"].into_iter().enumerate() {
        let state = world.at(up(ROOT, i));
        assert_eq!(world.state_block(state), Some(YOUNG));
        assert_eq!(world.state_property(state, "part"), Some(part));
        assert_eq!(world.state_property(state, "form"), Some("mega_pine"));
    }
}

#[test]
fn sprout_checks_both_cells_before_writing_and_restores_the_first_on_failure() {
    let mut world = terrain();
    let sprout = Sprout(world.key(YOUNG));
    assert!(!sprout.place(&mut world, ROOT).unwrap());
    for tree in ["minecraft:unknown", "other:oak"] {
        world.config.values = vec![("tree".into(), DatapackValue::Text(tree.into()))];
        assert!(!sprout.place(&mut world, ROOT).unwrap());
        assert!(world.blocks.is_empty());
    }
    world.config.values = vec![("tree".into(), DatapackValue::Text("minecraft:oak".into()))];
    let crown = up(ROOT, 1);
    world.bounds.max[1] = ROOT[1];
    assert!(!sprout.place(&mut world, ROOT).unwrap());
    assert!(world.blocks.is_empty() && world.outside.is_empty());
    world.bounds.max[1] = 319;
    let air = world.state(world.key("minecraft:air"));
    for at in [ROOT, crown] {
        world.set(at, "minecraft:stone");
        let before = world.blocks.clone();
        assert!(!sprout.place(&mut world, ROOT).unwrap());
        assert_eq!(world.blocks, before);
        world.blocks.clear();
        world.reject = Some(at);
        assert!(!sprout.place(&mut world, ROOT).unwrap());
        assert_eq!([world.at(ROOT), world.at(crown)], [air, air]);
        world.reject = None;
        world.blocks.clear();
    }
}

#[test]
fn a_link_needs_the_expected_vertical_neighbour_of_the_same_stage_and_form() {
    let mut w = terrain();
    let part = |id, p, f| w.state_with(w.key(id), &[("part", p), ("form", f)]);
    let base = part(SMALL, "base", "oak");
    let stem = part(SMALL, "stem", "oak");
    let crown = part(SMALL, "crown", "oak");
    let air = w.state(w.key("minecraft:air"));
    let dirt = w.state(w.key("minecraft:dirt"));
    for (state, direction, neighbour, result) in [
        (base, Direction::Down, dirt, None),
        (base, Direction::Down, air, Some(air)),
        (base, Direction::Up, stem, None),
        (base, Direction::Up, crown, Some(air)),
        (stem, Direction::Down, base, None),
        (stem, Direction::Down, part(YOUNG, "base", "oak"), Some(air)),
        (
            stem,
            Direction::Up,
            part(SMALL, "crown", "birch"),
            Some(air),
        ),
        (stem, Direction::Up, crown, None),
        (stem, Direction::North, air, None),
        (crown, Direction::Down, stem, None),
        (crown, Direction::Down, air, Some(air)),
        (crown, Direction::Up, air, None),
    ] {
        let pos = BlockPos::new(4, 69, -3);
        let [dx, dy, dz] = direction.normal();
        let neighbour_pos = pos.offset(dx, dy, dz);
        w.blocks.insert(xyz(neighbour_pos), neighbour);
        let mut event = UpdateShapeEvent {
            dimension: LevelDimension::Overworld,
            pos,
            state,
            direction,
            neighbour_pos,
            neighbour,
        };
        assert_eq!(
            Growing.update_shape(&mut w, &mut event),
            result,
            "{direction:?}, {state:?}, {neighbour:?}"
        );
    }
}

#[test]
fn failed_growth_preserves_external_edits_and_never_grows_a_partially_written_column() {
    let old = ["base", "stem", "crown"];
    let mut column = old;
    let result = replace_column(
        &mut column,
        old,
        ["air"; 3],
        |c, i, s| {
            if i == 1 {
                return false;
            }
            c[i] = s;
            true
        },
        |c, i| Some(c[i]),
        |_| panic!("missing part of column"),
    );
    assert!(result.is_none());
    assert_eq!(column, old);
    let result = replace_column(
        &mut column,
        old,
        ["air"; 3],
        |c, i, s| {
            c[i] = s;
            true
        },
        |c, i| Some(c[i]),
        |c| {
            c[1] = "external";
            false
        },
    );
    assert!(result.is_none());
    assert_eq!(column, ["base", "external", "crown"]);
}
