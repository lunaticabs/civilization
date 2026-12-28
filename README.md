<img src="icon.png" alt="A hearth under a crescent moon" align="right" width="100">

# Civilization

**English** · [简体中文](docs/README.zh-CN.md) · [Reviewer guide for 0.1.0](docs/review-0.1.0.md) · [Download the alpha](https://github.com/lunaticabs/civilization/releases/tag/v0.1.0)

Civilization is a native survival mod for **Horizon on Minecraft Java Edition 26.4.1**. Start with a piece of flint. Knap a sharp flake, cut grass for fiber and twist it into cord to bind a blade to a handle. Can you cook a meal over a fire you made yourself before nightfall?

**The 0.2.0 development build adds hunting and camp gear.** Hold use to charge a stone spear and release to throw. Right-click fallen game with a stone knife to collect loot. Light a bundle torch at the hearth for travel, or set a grease lamp on level ground for longer-lasting light. The download above is the earlier 0.1.0 alpha.

| Cooking over a hearth | The Field Journal's knapping demo |
| --- | --- |
| ![Several foods cooking in the ashes, on wooden spits and on a stone griddle](docs/images/cooking/after.png) | ![A hammerstone above a core with a timing bar showing the green and gold strike zones](docs/images/journal/knapping-en.png) |

## Your first day

Wooden tool recipes are disabled. Look for loose stones first.

1. **Find flint and a hammerstone.** Right-click a pile of loose stones with an empty hand. Look for a quartzite pebble on a riverbank or use a basalt chunk as your hammerstone.
2. **Knap a flake.** Hold the flint, sneak and right-click solid ground. Right-click the core with an empty hand to cycle through shapes. Right-click with the hammerstone to start. Click when the marker reaches green. A gold hit improves quality.
3. **Open the Field Journal.** Press **J** in your survival inventory. Read a clue, reveal the full method or pause and rotate a 3D demonstration. The skill tree records what you learn by doing. Reading an entry alone gives no progress.
4. **Light a hearth.** Craft a hearth from four pieces of firewood. Gather cattail fluff for tinder. Use a bow drill or strike flint against pyrite. Cook in the ashes, on wooden spits or on a stone griddle. When you see steam, collect your meal before it burns.

In the development build, right-click a fallen branch with an empty hand or snap a two-block young tree for one piece of firewood. Chop a three-block small tree with a knapped axe for two pieces. Mature trees require a stronger axe. To make a stick, place one piece of firewood and a stone flake or knife in separate crafting slots. [See the same forest before and after generation changes](docs/trees.md).

## Installation

The [0.1.0 release](https://github.com/lunaticabs/civilization/releases/tag/v0.1.0) contains a single native source package, `civilization-0.1.0.hmod`. It has no other mod dependencies. Follow [Horizon registry submission #4191](https://github.com/horizon-rust/horizon-mods/pull/4191) for listing status.

Once listed, install it through the launcher.

1. Select or create a Horizon instance for Minecraft 26.4.1. The tested build is `nightly-2026-12-25-0342a42`.
2. Open **Mods**, select **Horizon** as the source and search for **Civilization** by **lunaticabs**. Install it and check **Installed Mods** on the instance home page.
3. Native Rust code runs with your account's permissions. Review the [release source](https://github.com/lunaticabs/civilization/tree/v0.1.0) before allowing the launcher to build it.
4. Start a fresh survival world or back up an existing one. New resources appear in newly generated chunks.

For multiplayer, install the same mod version on the server and every client. Each player can independently select **English (US)** or **Simplified Chinese** in **Options → Language**.

## Build and review

The [reviewer guide](docs/review-0.1.0.md) links to the exact source submitted for review, lists the SDK revisions and package checksum, and explains what the mod saves and sends over the game connection.

To reproduce the release, use the [v0.1.0 tag](https://github.com/lunaticabs/civilization/tree/v0.1.0), Rust 1.99.1, Make and the [Horizon mod tools](https://playhorizon.dev/docs/make-a-mod). From the repository root, run

```sh
make check test build
cargo horizon-mod check target/horizon-mod/civilization.hmod
```

The build produces `target/horizon-mod/civilization.hmod`. The package includes its README, so documentation edits on the default branch change the package checksum.

## Credits and license

AI tools assisted with development and documentation. Playing the mod requires no AI service.

© 2026 lunaticabs · [AGPL-3.0-only](LICENSE)
