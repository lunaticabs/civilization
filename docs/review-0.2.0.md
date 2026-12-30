# Reviewing Civilization 0.2.0 Alpha

[Tagged source](https://github.com/lunaticabs/civilization/tree/v0.2.0) · [Changes since 0.1.0](https://github.com/lunaticabs/civilization/compare/v0.1.0...v0.2.0) · [Download the native source package](https://github.com/lunaticabs/civilization/releases/download/v0.2.0/civilization-0.2.0.hmod)

Civilization is a native Rust mod for the client and server. This update adds hunting, fishing and a temperature system. The Field Journal now groups discoveries in a grid and lets players follow links on a zoomable skill tree.

## Build and package

| Item | Value |
| --- | --- |
| Publisher and mod ID | `lunaticabs` · `civilization` |
| File | `civilization-0.2.0.hmod` · 850,349 bytes |
| SHA-256 | `3a01d898b204c965b26c820081dc8bceadcece7180711616746bb1d7f23a8c2f` |
| Minecraft Java Edition | `26.4.1` |
| Horizon SDK | `fbf1ec3bd1fa6b7749fb4e9c66f58f94a2e6c5b6` |
| Horizon Mixins | `4b21053b491513f3991272cca1898e39889de06c` |
| Rust | `1.99.1` on macOS, Apple Silicon |
| License | [AGPL-3.0-only](../LICENSE) |

The [manifest](../horizon-mod.toml) declares the `registries` capability for both sides. The [Cargo manifest](../Cargo.toml) lists the Horizon mod API as its only direct dependency. No other mods are required.

## What to inspect

| Area | Behavior |
| --- | --- |
| Wildlife | [Registration](../src/wildlife.rs), [animal behavior](../src/wildlife/behavior.rs) and [rock shelters](../src/wildlife/refuge.rs) run through Horizon's game API. |
| Hunting and fishing | The server stores [thrown spear state](../src/wildlife/hunt/spear.rs) and [remaining loot](../src/wildlife/hunt/carcass.rs) on entities. It tracks [bait and catches](../src/wildlife/hunt/fishing.rs) and sends fishing line data over the game connection. |
| Climate and rest | The server samples [thermal comfort](../src/paleo/climate.rs), applies hunger and movement effects and sends readings for the HUD. [Camp rules](../src/paleo/camp.rs) check for rain, predators and a visible fire during sleep. |
| Personal progress | The [journal](../src/journal.rs) stores discoveries and techniques in player data and sends updates to that player. The [skill tree](../src/journal/ui/tree.rs) displays those records. The client reads the optional `CIVILIZATION_JOURNAL_DEBUG` environment variable to show the full catalog. |
| Other game data | The world stores [placed logs](../src/trees/placed.rs) and [hearth contents](../src/hearth.rs). Knapping input, fire strikes and falling tree animations use the game connection. |

Native code runs with the player's OS permissions. The mod does not launch external processes or contact third-party services. Tests read files from this project. AI tools assisted with development, documentation and release preparation.

## Reproduce the package

Use the tagged source, including its README, because the package embeds that file. After reviewing the source, run these commands with Make, Rust 1.99.1 and [Horizon mod tools](https://playhorizon.dev/docs/make-a-mod) from [`fbf1ec3`](https://github.com/horizon-rust/horizon/tree/fbf1ec3bd1fa6b7749fb4e9c66f58f94a2e6c5b6) installed.

```sh
git clone --branch v0.2.0 --single-branch https://github.com/lunaticabs/civilization.git
cd civilization
curl -fL -o civilization-0.2.0.hmod https://github.com/lunaticabs/civilization/releases/download/v0.2.0/civilization-0.2.0.hmod
cargo horizon-mod check civilization-0.2.0.hmod
make check test build
cmp civilization-0.2.0.hmod target/horizon-mod/civilization.hmod
```

The [registry checker](https://github.com/horizon-rust/horizon-mods/blob/b7a862c50c1a6de179f1fdddd5366c257c75c259/.github/horizon-rev) and the SDK in the manifest both target `fbf1ec3` for this release.

## Local verification

The 184 unit tests passed on macOS with Apple Silicon. Horizon Launcher 0.2.163 compiled Civilization 0.2.0 for `nightly-2026-12-29-fbf1ec3`. Its build manifest included Civilization with no skipped mods.

Five [game checks](../scripts/smoke.py) ran in temporary worlds on that Nightly. They covered journal progression, hunting and fishing, thermal comfort and sleep, wildlife behavior, and English and Chinese search and crafting. The tested game code and resources match the release. Windows, Linux and multiplayer were not tested.
