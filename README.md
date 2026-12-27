<img src="icon.png" alt="月夜里的火塘" align="right" width="100">

# Civilization · 史前生存

**Horizon 原生模组 · Minecraft Java 版 26.4.1 · 0.1.0 Alpha**

**0.1.0 是测试版。目前只完成了旧石器时代的大部分内容，后续时代尚未开放。**

一片燧石能做什么？先打出锋利的石片，再用它割取草茎里的纤维。把纤维搓成绳，给石刃绑上木柄。天黑前，试试用亲手点燃的火塘烤熟一顿晚饭。

| 火塘烹饪 | 文明手记 · 石器打制 |
| --- | --- |
| ![烤签上的鱼和鸡肉，灰烬和石板上的食物](docs/images/cooking/after.png) | ![手记用三维推演展示锤石敲击的时机](docs/images/journal/known-hammer.png) |

## 第一天

1. **捡石头。** 空手右击碎石堆，找一块燧石。去河岸找石英岩卵石，或用玄武岩块当锤石。
2. **试敲一片薄刃。** 拿着燧石潜行右击硬地，空手右击石核选型。换上锤石，等指针进入绿区时敲击。
3. **翻开手记。** 在生存背包里按 **J**。先看看「探索线索」，卡住时再展开完整做法。可以旋转和暂停三维推演，亲手完成的工艺会记入科技树。
4. **留住火种。** 在水边找香蒲绒，备好柴火。试试钻木或击石取火。守着烤签、石板和灰烬，留意食物冒出的蒸汽。

[文明手记](docs/field-journal.md) · [火塘与食材](docs/hearth-cooking.md) · [采集引火物](docs/tinder.md)

## 安装

目标版本为 Horizon `nightly-2026-12-25-0342a42`，模组 ID 为 `civilization`。上架后，选中一个兼容的 Horizon 实例，在「模组」里选 Horizon 来源，搜索 **Civilization** 并核对作者 **lunaticabs**。首次安装请阅读原生代码提示，确认信任后再构建。[玩家安装步骤](docs/play.txt)

推荐新建生存世界。已有世界请先备份，新地物只会在新生成的区块出现。联机时，服务端和玩家需要相同版本的模组。

在「选项 → 语言」中选择简体中文或 English (US)。物品、手记、打制窗口和操作提示都跟随各自的客户端语言。

## English · Civilization

**0.1.0 is a test release covering most of the Paleolithic era. Later eras are not yet playable.**

Choose **English (US)** or **简体中文** under **Options → Language**. Each player can use their own language on the same server. [Installation and first steps](docs/play.txt)

### Your first day

1. **Find a hammerstone.** Right-click loose stones with an empty hand to find flint. Pick up a quartzite pebble by a river or use a chunk of basalt as your hammerstone.
2. **Knap a flake.** Sneak and right-click solid ground with the flint. Right-click the core with an empty hand to change its shape. Use your hammerstone to start, then click when the pointer enters the green zone. Use the flake to cut grass for plant fiber.
3. **Open the Field Journal.** Press **J** in your survival inventory. Start with **Clues** or reveal the full method. You can rotate and pause the 3D demos. The tech tree records what you learn by doing.
4. **Cook before dark.** Gather cattail fluff by the water and collect firewood. Start a fire with a bow drill or strike flint against pyrite. Cook in the ashes, on a spit or on a stone griddle. Watch for steam.

### Installation

This alpha targets Minecraft Java Edition 26.4.1 on Horizon `nightly-2026-12-25-0342a42`. Once listed, select a compatible instance and find **Civilization** by **lunaticabs** in the Horizon mod catalog. Native Rust code runs with your account's permissions. Review the source before allowing the build. Start a fresh world or back up an existing one. New resources appear in newly generated chunks. Multiplayer requires the same mod version on the server and every client.

## 开发与许可

本项目使用了 AI 辅助开发和编写文档。游玩时无需 AI 服务。

AI tools assisted with development and documentation. Playing the mod requires no AI service.

使用 [Horizon 官方模组工具](https://playhorizon.dev/docs/make-a-mod) 和 Rust 1.99.1。运行 `make check`、`make test` 和 `make build`，生成 `target/horizon-mod/civilization.hmod`。[开发说明](docs/develop.md)

© 2026 lunaticabs · [AGPL-3.0-only](LICENSE)
