# 真实引擎测试

需要与 [horizon-mod.toml](../horizon-mod.toml) 匹配的 Nightly、游戏资源、`horizon-ctl` 和原生构建环境，安装步骤见[开发说明](develop.md#换一台机器)。测试会启动离屏客户端和内置服务器，需可用的图形设备和本地控制套接字。无需登录、手动点击或指定玩家存档。

| 命令 | 用途 |
| --- | --- |
| `make test-game` | 运行整套 GameTest 和客户端交互测试 |
| `make test-game GAME_TEST=--list` | 列出可选用例，只检查注册表 |
| `make test-game GAME_TEST=kitchen` | 运行单个服务端 GameTest，也接受 `civilization:kitchen` |
| `make test-game GAME_TEST=knapping` | 只跑打制屏幕交互 |
| `make test-game GAME_TEST=reload` | 退出后以新进程重开同一个临时存档 |
| `make test-multiplayer` | 两个客户端同时加入同一个世界，争抢物品和打制权 |
| `make test-visual` | 检查两组共十张离屏渲染截图 |
| `make test-visual SCENE=world` | 只检查体感条和火塘 |
| `make test-visual SCENE=journal` | 只检查手记 |

[运行脚本](../scripts/game_tests.py) 用 `make test-world` 创建一次性超平坦世界，在 `target/game-tests/` 下保留 `results.json`、`client.log` 和重载场景的 `reload.log`。退出时删除临时游戏目录和套接字。只在第一次启动时传入 `--game-tests`。重载通过 `make run` 打开原临时世界，检查普通模式下无法运行测试实例。全量 `make verify` 已包含 `make test-game`，日常 `make test` 仍可在没有游戏资源的环境中运行。

## 覆盖范围

| 用例 | 通过真实引擎验证的结果 |
| --- | --- |
| [wood](../src/game_tests/hearth.rs) | 右键放下柴捆，拒收不足一组或超容量的柴火。拆取、整捆拿回复放后仅最后一组返绳 |
| [kitchen](../src/game_tests/hearth.rs) | 火塘放置、安装烤签、冷火拒收、借火、放肉、取回生肉和烤签。核对每次点击后的物品和方块状态 |
| [cattail](../src/game_tests/blocks.rs) | 阻止采过的香蒲重复挖根。成熟时挖根，水下两层回水、上方两层消失，只掉一份根茎 |
| [tools](../src/game_tests/blocks.rs) | 对比空手、斧头和硬化挖掘棒破坏原木或山药植株时的实际掉落 |
| [collision](../src/game_tests/blocks.rs) | 引擎射线能选中套索和篮子提手，移动碰撞只命中篮身 |
| [basket](../src/game_tests/world.rs) | 放置时还原末槽骨针及磨损。通过自动化接口尝试套放、回滚、提交，再原位换篮，确认旧句柄失效 |
| [wildlife](../src/game_tests/world.rs) | 牛的自然生成和命令生成分别被拦截和放行，棕熊出生时的生命值和上限正确 |
| [carcass](../src/game_tests/world.rs) | 在真实关卡生成带物品附件的猎物，两次争取同一份肉只成功一次，剩余骨和皮不消失 |
| [bundle](../scripts/bundle_game_test.py) | 真实背包合成、普通与 Shift 领取、解捆、光标持有无关物品时按 Esc，核对背包和地上物品总量 |
| [knapping](../scripts/knapping_game_test.py) | 放下燧石、切换石刃目标、用两种锤石开窗，检查 Esc 和失去锤石后的会话释放与重开 |
| [reload](../scripts/reload_game_test.py) | 棕熊受伤、兔子死亡转为猎物、篮子末槽存物与火塘入料。重启后核对生命值及永久修正器、取出篮中物品、完成烹饪、开刀取尽猎物 |

## 新增服务端场景

1. 在 [src/game_tests/](../src/game_tests/) 增加返回 `Check` 的场景，用 `equal` 或 `Err` 描述失败时的操作与实际值。将唯一的 `civilization:名称` 及函数加入 [CASES](../src/game_tests.rs)。注册表测试会检查函数解析并为脚本提供清单。
2. 使用 `Arena` 的相对坐标，三个轴的范围均为 0 到 6。模板内初始全部为空气，地基需要显式放置。直接调用 SDK 时以 `t.pos(relative)` 转到本次尝试的世界坐标。`set` 会触发邻居更新，`drops` 读取实际物品实体。用例结束后清理房间内新增的物品实体和生物。
3. 验证玩家行为时用 `use_on`、`use_at` 和 `break_block`。每次动作通过 SDK 的 `perform_action_scoped` 走生存玩家路径，独立设置手持物。需要连续使用物品时，显式传递前次结果的 `held` 或 `other`，同时检查消耗和返还。按在线 UUID 查询不到模拟玩家，事件处理可以从 `acting_player` 取得与点击者匹配的句柄。
4. 单独运行新用例，再跑整套。脚本给每项测试分配独立区域，核对测试实例方块上的名称、`finished` 和 `error_message`。引擎也会将失败的尝试标成 `finished`。命令接纳只表示开始执行。

[超平坦存档生成器](../scripts/flat_world.py) 在启用测试时将 `civilization:gametest/arena` 写进这个新存档的 `generated/civilization/structures/`。需要手动调试时可用 `make test-world GAME_ARGS=--game-tests`，进入后执行 `/test run civilization:wood`。测试会在玩家附近放置结构。

## 何时使用客户端

本项目锁定的 Horizon 版本每次尝试只调用一次 `GameTestFunction::run`。返回 `Pending` 仍会超时，不能靠它轮询后续刻。模拟玩家无法打开真实菜单，直接破坏方块也会跳过挖掘耗时。需要等待服务器推进、打开真实界面或跨进程读档的步骤，使用[共享客户端驱动](../scripts/engine.py)和游戏自己的 `horizon-ctl`。

单进程的客户端用例实现 `exercise(ctl, wait_for)`，登记到 [INPUT_CASES](../scripts/game_tests.py)。按可观察的状态等待界面和服务器同步，避免重复执行点击、投掷或领取。出错后脚本保留日志并退出。多阶段场景可参考 `reload` 的准备、保存和重新验证流程。

[无界面测试](headless-testing.md)继续覆盖大规模输入组合。长距离寻路和自然地形见[实机回归](develop.md#自动化测试)。`make verify` 串行运行上述三组真实引擎测试和实机回归。

## 双客户端并发

[双客户端驱动](../scripts/multiplayer_tests.py)通过 `make test-world` 启动房主，随后用同一构建的原生客户端加入世界，避免重复获取开发启动锁。两个进程各有独立的临时游戏目录、名字、控制套接字和日志。两名玩家都处在生存模式。房主用命令布置场景，访客没有命令权限。锁定版 Horizon 的 `HORIZON_TEST_LOOPBACK=1` 将动态端口绑定到 `127.0.0.1` 并关闭局域网广播。

测试用 `server-hold on` 暂停服务端模拟和玩家包处理，两个线程同步开始，分别在各自客户端发出操作。收到两个响应后确认游戏刻未变，再恢复服务端，等待双方观察到实际结果。这个过程约束提交时机，允许任一方先获服务端处理。它没有模拟公网延迟和丢包。

| 场景 | 自动核对 |
| --- | --- |
| 两人分割同一头鹿 | 从三份肉各取一份，再争最后一份。双方重开菜单确认肉已取尽、骨头仍在，合计只消耗一点刀具耐久 |
| 两人打开同一只篮子 | 访客存入三颗榛子，双方同时 Shift 取出。只有一人拿到整叠，服务端存储为空，拆篮后两边的菜单都关闭 |
| 两人使用同一石核 | 仅一人进入打制，另一人收到占用提示。按 Esc 后可以换人。访客占用时断线，检查房主的在线名单和服务端占用记录，确认在 160 刻空闲超时前释放并能接手 |

前两项用 `/clear <玩家> <物品> 0` 只读查询服务端计数，与两边背包逐一比对，并检查地上没有额外掉落。查看 `target/multiplayer/results.json` 中各轮的游戏刻、物品分配、首次取得打制权的玩家和断线释放耗时。启动或同步失败时结合同目录的 `host.log` 和 `guest.log` 排查。

## 视觉渲染

默认用 uv 运行 Python 3.12 和 Pillow 12.2.0，首次运行可能需要下载依赖。离线环境可运行 `make test-visual VISUAL_PYTHON=/path/to/venv/bin/python`，指定已经装好 Pillow 的解释器。同一变量也适用于 `make verify`。

[渲染驱动](../scripts/visual_tests.py)使用 1152 × 768 逻辑窗口，按截图尺寸换算界面坐标。每次在空目录采集新帧，按区域测量，允许抗锯齿和火焰动画造成的局部差异。成功或失败后都将已采集的 PNG 放在 `target/visual/`，同目录的 `results.json` 记录本次测量或失败原因，`client.log` 记录客户端输出。

- [世界画面](../scripts/world_visual.py)在平原、雪原和沙漠检查冷暖渐变、读数颜色和白色指针的位置，指针容许偏差为一个界面像素。玩家实际拥有 12 级和部分经验时，画面应隐藏绿色经验条和等级数字。固定视角对比未点燃和旺火状态，要求两次都有木架、燃烧后火焰面积明显增加，并排除缺失纹理的紫色方格。
- [手记画面](../scripts/journal_visual.py)使用完整图鉴，检查 15 格图标、文字、面板和标签。翻页时比对成品与左栏石片、石刃的轮廓，确认原料与锤石保持不变，返回后页码和成品恢复。搜索火塘后检查筛选结果与合成格。切换中文后检查各处文字更新且物品保持不变。

这些断言只检查已选画面区域。其他窗口比例、字体可读性、设备差异和系统输入法仍需专项验证。
