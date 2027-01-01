# 无界面玩法测试

日常改动先跑 `make test`。这套测试使用本地 Rust 工具链、Cargo 依赖和项目锁定的 Horizon SDK。运行时无需客户端、服务器或游戏存档。首次缺少匹配的 SDK 时，Make 会调用 `cargo horizon-mod check` 准备 SDK。环境安装见[开发说明](develop.md#换一台机器)。

| 要验证的行为 | 命令 |
| --- | --- |
| 单个模块里的连续操作，例如封火、开火、冷却和取灰 | `make test-module` |
| 跨模块的结果，例如石刃品质传到装柄石刀，手记只奖励合成者 | `make test-integration` |
| 上述两组和所有原有单元、性质、资源测试 | `make test` |
| 单独复现两人同时查看同一具猎物的情况 | `cargo test --lib two_players_with_the_same_loot_view` |
| 真实服务端事件、掉落实体、菜单和跨进程读档 | [`make test-game`](game-testing.md) |
| 两个真实客户端并发领取、菜单同步和断线释放 | [`make test-multiplayer`](game-testing.md#双客户端并发) |
| 体感条、火塘、手记图标和翻页的像素检查 | [`make test-visual`](game-testing.md#视觉渲染) |
| 自然地形和较长的连续游戏流程 | [`make smoke`](develop.md#自动化测试) |

两组名称说明测试覆盖的行为。它们都是库内的 Rust 测试，分别由 `module_tests::`、`integration_tests::` 过滤。这样能直接使用模组内部的玩法类型，无需给游戏或外部库增加测试接口。`make release` 和 `make verify` 已经依赖 `make test`。

## Horizon 已经提供什么

[Horizon 官方测试指南](https://playhorizon.dev/docs/test-a-mod)介绍了普通 Rust 测试、开启 `horizon-mod-api/testing` 的 `FakeHost`、包检查和实机验证。以下能力以 [horizon-mod.toml](../horizon-mod.toml) 锁定的 `fbf1ec3` 为准。

| 官方能力 | 项目怎样用 | 还需要什么 |
| --- | --- | --- |
| `mod_api::testing::FakeHost` | 内存中的玩家、物品注册表、方块实体、附件、物品能力和事务日志。失败时 SDK 可回滚物品与附件 | 没有完整的游戏循环。项目提供可控时钟、天气、随机输入和按玩家隔离的手记数据 |
| `with_mods`、`with_recipe_types` | 可在作用域中安装分发与控制器、姿态或原始配方类型。适合检查注册和加载 | 场景直接调用模组物品声明和配方构造器，避免在并行测试中重装模组的全局注册状态 |
| `register_game_tests` 和 `GameTestDefinition` | 游戏打开世界时注册测试，回调收到真实测试关卡的 `ServerHost` 和 `GameTestContext`，由运行器管理尝试和超时 | 需要游戏运行环境，适合方块更新、实体碰撞等引擎行为。见[真实引擎测试](game-testing.md)，跨刻和菜单场景由真实客户端驱动 |
| `cargo horizon-mod check`、[`horizon-ctl`](https://playhorizon.dev/docs/apis) | 前者检查包、原生及 WebAssembly 编译和 API 使用，后者驱动已启动的游戏 | 编译检查无法判断玩家拿到了几份食物。控制接口也需要游戏进程 |

准备好 SDK 后，可在 `.horizon/sdk/api/crates/` 查看 `horizon-mod-api/src/testing.rs`、`horizon-mod-vocab/src/testing.rs`、`horizon-mod-vocab/src/testing/players.rs` 和 `horizon-mod-vocab/src/hooks/register_game_tests.rs`。升级 Horizon 时先对照这些文件复核测试替身的能力。

## 如何写一个场景

[世界夹具](../src/test_world.rs)只在 `cfg(test)` 下编译。每个用例创建自己的 `TestWorld`。物品来自实际声明和手记用到的原版 ID。给物品时会检查注册和堆叠上限。两个测试玩家的 UUID 低位相同，可暴露把 UUID 截短的错误。

```rust
use crate::test_world::{ALICE, BOB, CAMP, TestWorld};

#[test]
fn the_collector_learns_ash_roasting() {
    let mut w = TestWorld::new(237);
    w.join(ALICE);
    w.join(BOB);
    w.hearth(CAMP, 4);
    w.ignite(ALICE, CAMP);
    w.advance(1500);
    w.give(ALICE, 0, "civilization:river_clam", 1);
    assert!(w.cook(ALICE, CAMP, 0, 0, false));
    w.advance(239);
    w.reload();
    assert!(!w.cook(BOB, CAMP, 0, 0, false));
    w.advance(1);
    assert!(w.cook(BOB, CAMP, 0, 0, false));
    assert_eq!(w.count(BOB, "civilization:roasted_clam"), 1);
    assert!(w.practiced(BOB, "ash/civilization:roasted_clam"));
    assert!(!w.mastered(ALICE, "skill.cook"));
}
```

- 通用操作放在 `TestWorld`。具体玩法在所属模块的 `cfg(test)` 代码中扩展，例如[火塘](../src/hearth/headless.rs)、[手记](../src/journal/headless.rs)和[猎物](../src/wildlife/hunt/carcass/headless.rs)。先提取能被游戏和测试共同调用的规则，夹具只准备环境、输入和回调。
- `advance(n)` 将所有已登记的火塘逐刻推进，再把场景时钟增加 n 刻。体感采样、AI 决策、投射物碰撞和死亡事件由用例显式触发。测试依赖 `rand_chacha` 固定随机输入，运行时依赖保持不变。种子用于复现当前测试，不承诺和同种子的地形或游戏随机流一致。
- `cook(player, pos, station, slot, sneak)` 指定命中的烹饪位置、玩家背包槽和潜行状态。0–3 为灰窝，4–7 为烤签，8–9 为石板。测试通过真实的火候、拾取和成品判定，省去视角、手部动作和动画等待。
- `reload()` 重建宿主，按 UUID 恢复手记和选中槽，物品经过 SDK 的存档 NBT 编解码。火塘保存方块实体数据，投矛和猎物保存附件。时刻、天气和随机流延续，菜单视图失效。重载前需要关闭事务、清空合成格并处理溢出物品。该操作不读写磁盘。
- 当前 SDK 的 `FakeHost` 用一张附件表回答所有持有者的请求。`with_entity` 为每个实体单独加载和保存 SDK 的附件 NBT，并在同一次操作内完成库存事务。多具猎物测试专门防止附件串用。
- 模块场景放入对应的 `module_tests`，跨模块流程优先写在[集成测试](../src/test_world/integration_tests.rs)。需要内部 AI 类型的用例放在[恐狼运行逻辑](../src/wildlife/behavior/wolf/runtime.rs)旁。用玩法规定的刻数、物品数量和实际受益玩家做断言。对照连续运行与重载时，也要独立检查预期产量。

## 无界面地形与掉落

[Terrain](../src/test_world/feature.rs) 实现了 SDK 的地形、结构片段、方块元数据和邻居查询接口。测试通过 [register](../src/test_world.rs) 在 `with_mods` 的独立作用域内一起构造地形、生成器和物品键。这样可调用正式的 `find_generation_point`、`load_piece`、`post_process` 和 `place`，也能用 `update`、`break_at` 触发邻居更新和掉落规则。不同注册表的数字键不能混用。

- `surface` 和 `heights` 表示各列第一个空气格。写入会改变后续方块查询，初始高度图保持不变。`columns` 单独指定噪声采样列，可模拟选址后地表发生变化。
- `draws` 依次提供整数随机输入，队列为空时返回 0。有范围的抽样会检查输入是否合法。需要触发最大值和回退路径时要显式提供序列。
- `bounds` 限制写入区域，`outside` 记录越界尝试，`reject` 可模拟指定位置写入失败。验证结构边界时，先用足够大的范围生成，再比较全部写入与重载后的包围盒，避免裁剪掩盖问题。
- 夹具只模拟用例需要的标签、支撑面和实体数据。它不会自动传播方块变化、刷新高度图、生成活动实体或运行寻路。

可参考[露头重载](../src/outcrop/tests.rs)、[香蒲和枯木](../src/tinder/habitat/placement_tests.rs)、[熊穴](../src/wildlife/refuge/generation_tests.rs)和[采集掉落](../src/forage/habitat/tests.rs)。单独运行这些测试可用 `cargo test --lib outcrop::tests` 或 `cargo test --lib placement_tests` 等名称过滤器。

## 覆盖范围和实机边界

| 模块 | 无界面检查 |
| --- | --- |
| 火塘、体感与过夜 | 雨中断点火，封火后重载、冷却、取灰，雨披与浸水，助眠和取暖随距离及火势变化 |
| 手记和合成 | 用实际生成的手记消息检查首次发现、线索、掌握、重复制作与重新登录。缺料无副作用，多堆柴火自动填充后整组捆扎 |
| 储物和打制 | 小袋装满、拒收、重载后逆序取出。回收石矛、存入矛袋、重载后再次投掷并检查磨损。打制暂停、冷却、碎裂、成品品质与装柄耐久 |
| 狩猎和烹饪 | 蓄力、飞行中重载、命中磨损、回收、分割、烤肉。两人持旧视图抢取、空间不足时整笔回滚、多个猎物独立保存 |
| 烹饪和进度 | 生食和焦食不给做法，封火中断后由另一人完成取餐，连续烤松果重载后产量与空壳数量一致 |
| 恐狼 | 观察、试探、进攻、遇火、跟撤和归队。制成火把后点燃，检查作用距离、到期刻、撤离决策和方向 |
| 地形与采集 | 石堆靠水距离、露头边界、浅水香蒲、河蚌、枯木、熊穴、支撑丢失和工具对应掉落 |
| 树木 | 幼树长大失败回滚后重试，砍伐保留树桩，筛选失去支撑的叶子，落地后结算掉落位置 |

菜单点击通过手记的计划和测试回放驱动。合成格使用四槽 SDK 容器，战利品领取用 36 槽容器映射背包。多人用例按确定顺序交错提交请求。它们能检查过期数据和物品守恒。引擎中的菜单同步、客户端事件投递、光标、视线遮挡、寻路、碰撞、生成与死亡回调、真实存档落盘仍由实机验证。
