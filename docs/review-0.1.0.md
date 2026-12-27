# Reviewing Civilization 0.1.0

[English README](../README.md) · [Horizon submission #4191](https://github.com/horizon-rust/horizon-mods/pull/4191) · [Tagged source](https://github.com/lunaticabs/civilization/tree/v0.1.0) · [Release file](https://github.com/lunaticabs/civilization/releases/download/v0.1.0/civilization-0.1.0.hmod)

Civilization is a native Rust mod for the client and server. This alpha covers most of the Paleolithic era. It changes early tool progression and adds stone knapping, foraging, fire making, cooking and a per-player Field Journal.

**Use the `v0.1.0` tag to reproduce the submission.** The default branch includes documentation added after the release. The package embeds the README, so rebuilding from a newer README can change its hash.

## Identify the submitted file

| Item | Value |
| --- | --- |
| Publisher and mod ID | `lunaticabs` · `civilization` |
| Source commit | [`4cb1557d03b7999141161e659252687397cbf33b`](https://github.com/lunaticabs/civilization/commit/4cb1557d03b7999141161e659252687397cbf33b) |
| Package | `civilization-0.1.0.hmod` · 557,847 bytes · native source |
| SHA-256 | `c322a4dc0c174338cb71b20301707e7f33d899bcd24bec9791ce4a3fc04ec942` |
| Minecraft Java Edition | `26.4.1` |
| Horizon | `0342a42bd8279d6d5ba4b06ef6f3271b797f5667` |
| Horizon Mixins | `4b21053b491513f3991272cca1898e39889de06c` |
| Build environment | Rust `1.99.1` · macOS on Apple Silicon |
| License | [AGPL-3.0-only](https://github.com/lunaticabs/civilization/blob/v0.1.0/LICENSE) |

## Inspect the source

The links below point to the released code. Native code runs with the player's OS permissions. The [manifest](https://github.com/lunaticabs/civilization/blob/v0.1.0/horizon-mod.toml) declares the `registries` capability and targets both sides. The [Cargo manifest](https://github.com/lunaticabs/civilization/blob/v0.1.0/Cargo.toml) lists the Horizon SDK's mod API as its only direct dependency. No other mods are required.

| Area | Where to look |
| --- | --- |
| Registration and game rules | [Entry point](https://github.com/lunaticabs/civilization/blob/v0.1.0/src/lib.rs#L182-L225) registers the modules and routes block interactions. [Tool rules](https://github.com/lunaticabs/civilization/blob/v0.1.0/src/tools.rs) restrict wooden tools and log harvesting. |
| Saved progress | [Journal](https://github.com/lunaticabs/civilization/blob/v0.1.0/src/journal.rs) stores discoveries and techniques in the player's world data under `civilization:journal` and `civilization:techniques`. The server sends journal updates to that player. |
| World state | [Placed logs](https://github.com/lunaticabs/civilization/blob/v0.1.0/src/trees/placed.rs) use a chunk attachment to distinguish player builds from natural trees. [Hearths](https://github.com/lunaticabs/civilization/blob/v0.1.0/src/hearth.rs#L300) store fire and cooking state. |
| Game messages | [Knapping](https://github.com/lunaticabs/civilization/blob/v0.1.0/src/knapping/window.rs#L37-L63) sends input to the server and returns the view to the client. The server checks the player's active session before processing a strike. [Fire strikes](https://github.com/lunaticabs/civilization/blob/v0.1.0/src/hearth/strike.rs) and [falling trees](https://github.com/lunaticabs/civilization/blob/v0.1.0/src/trees/fall.rs) send animation data over the game connection. |
| Local access | The [journal UI](https://github.com/lunaticabs/civilization/blob/v0.1.0/src/journal/ui.rs#L93) reads the optional `CIVILIZATION_JOURNAL_DEBUG` environment variable. Setting it to `1` shows the development catalog. Unit tests read project resources such as [language files](https://github.com/lunaticabs/civilization/blob/v0.1.0/src/lang.rs). |

The mod does not start external processes or contact third-party services. AI tools assisted with development and documentation. The mod uses no AI service at runtime.

## Verify the download

With Git, curl and [Horizon mod tools](https://playhorizon.dev/docs/make-a-mod) installed, check out the tag in a fresh directory. Compare the commit and the downloaded file's digest with the table above.

```sh
git clone --branch v0.1.0 --single-branch https://github.com/lunaticabs/civilization.git
cd civilization
git rev-parse HEAD
curl -fL -o civilization-0.1.0.hmod https://github.com/lunaticabs/civilization/releases/download/v0.1.0/civilization-0.1.0.hmod
cargo horizon-mod check civilization-0.1.0.hmod
```

The registry checker used for this submission was [`ee172b7b26ebc080a62d0914363e5e3c4de68c84`](https://github.com/horizon-rust/horizon-mods/blob/d842dfcf947fe9087c52287fe721a9f0dfa5c58d/.github/horizon-rev). The game SDK revision comes from the mod manifest.

## Rebuild and test

After reviewing the source, run these commands from the tagged checkout with Make, Rust 1.99.1 and the matching Horizon SDK available. This step compiles native code and runs the project's tests.

```sh
make check test build
cargo horizon-mod check target/horizon-mod/civilization.hmod
cmp civilization-0.1.0.hmod target/horizon-mod/civilization.hmod
```

The release builds matched byte for byte on macOS. All 92 unit tests passed. A temporary launcher instance installed the package from a local candidate index. In two separate development worlds, the [game tests](https://github.com/lunaticabs/civilization/blob/v0.1.0/scripts/smoke.py) exercised crafting, tool wear, the skill tree, saved discoveries and switching from English search to Chinese pinyin search. Windows and multiplayer were not tested for this release.
