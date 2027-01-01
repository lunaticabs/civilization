# Civilization 开发

开发版本见 [horizon-mod.toml](../horizon-mod.toml) 的 `[native]`。发布时只面向最新 Horizon Nightly 及其对应的 Minecraft 版本。以下命令在仓库根目录运行。打开背包按 **J** 查阅[文明手记](field-journal.md)。启动和打包只使用 Civilization，保留原版配方书。

| 命令 | 用途 |
| --- | --- |
| `make doctor` | 只读检查本地 SDK、项目 CLI、Rust 组件和 Python |
| `make sync` | 提前安装当前提交指定的工具链和 SDK |
| `make client` | 按需安装匹配的 Horizon Nightly，不启动客户端 |
| `make survival` | 启动器按当前源码构建，进入持久生存存档 |
| `make run` | 用官方 `cargo horizon-mod run` 启动独立的创造模式开发世界 |
| `make test-world` | 直接新建超平坦测试世界，默认以时间命名，草地上站立高度为 Y=69 |
| `CIVILIZATION_JOURNAL_DEBUG=1 make run` | 在三个玩家页签旁加上「完整图鉴」，方便核对全部条目、配方和推演 |
| `make native` | 构建并核对当前游戏版本的开发实例，不进入游戏 |
| `make check` | 检查 API、资源引用及打包规则 |
| `make test` | 运行全套 Rust 测试，含模块、集成与资源检查 |
| `make test-module` | 无界面验证单个玩法模块的连续操作 |
| `make test-integration` | 无界面验证跨模块流程、多人交互与内存重载 |
| `make test-game` | 运行[真实引擎测试](game-testing.md)，覆盖 GameTest、客户端交互和跨进程读档 |
| `make test-multiplayer` | 启动两个本机客户端，检查共享战利品、篮子同步、石核互斥和断线释放 |
| `make test-visual` | 自动检查体感条、火塘和中英文手记的实际渲染画面 |
| `make clippy` | 对全部本地目标执行严格 Clippy 检查 |
| `make install-mutants` | 安装锁定版本的 cargo-mutants |
| `make mutants` | 运行重点玩法规则的[变异测试](mutation-testing.md) |
| `make mutants-all` | 运行全仓变异测试，可用 `MUTANTS_ARGS` 指定文件或分片 |
| `make smoke` | 在六个临时世界中验证手记、合成、狩猎、捕鱼、储物、照明、岩厦、体感、过夜与存档 |
| `make verify` | 依次运行 SDK 检查、Clippy、Rust 测试、真实引擎交互、双客户端并发、渲染检查、打包试装和六组实机回归 |
| `make build` | 输出 `target/horizon-mod/civilization.hmod` |
| `make release` | 在本地准备单模组的发行文件和 Horizon 上架材料，并在临时实例试装 |
| `make pack` | 生成原生模组和 Horizon 整合包，用临时本地注册表验证安装 |
| `make install-pack` | 通过本地注册表在本机 Horizon 中安装独立的 Civilization Pack 实例，保留玩家的授权选择 |

## 本地同步

想试玩最新的 `master` 时，先确认当前分支和本地改动，再拉取一次代码并开测试世界。连续试玩同一版本或调试本地修改时，可以直接运行 Make 目标。

```sh
git pull --ff-only && make test-world
```

[工具链脚本](../scripts/toolchain.py) 按当前检出的 `horizon-mod.toml` 选择 Horizon 的完整提交号，读取对应 SDK 的 Rust 版本。缺少工具时，脚本用 rustup 安装指定版本及 rustfmt、Clippy 和 `wasm32-unknown-unknown`，从同一 Horizon 提交构建 `cargo-horizon-mod`，再由官方工具获取并验证签名 SDK。首次同步需要网络和编译时间。已有匹配缓存时可直接复用。

- CLI 按完整提交保存在 `.horizon/tools/<提交号>/bin/`，当前 SDK 在 `.horizon/sdk/`。Make 只为本次进程及其子进程设置 PATH 和 `RUSTUP_TOOLCHAIN`。切换分支后，下次 Make 自动跟随该分支的版本。直接执行全局 cargo 命令可能使用另一套工具。
- `make doctor` 只检查构建环境，`make sync` 可以提前准备。两者和 `make test` 都无需游戏客户端。同步不会拉取 Git 提交、改写玩家实例或主动追踪新 Nightly。
- 需要游戏的命令按构建号匹配已安装的 Nightly。缺少时优先使用启动器的 `--download-only`，旧版启动器则在隔离目录安装，只移入所需版本。使用默认资源目录时，启动前会按需运行 `horizon-launcher prepare`。这一步需要本机有权使用的游戏资源。已有的 `BASE`、`VERSIONS` 和 `RESOURCES` 覆盖方式仍可使用。

## GitHub Actions

[CI](https://github.com/lunaticabs/civilization/actions/workflows/ci.yml) 在分支推送、PR、`v*` 标签推送、手动运行和每天北京时间 02:00（前一天 18:00 UTC）触发。每日任务读取[官方 Nightly 的 sdk.json](https://github.com/horizon-rust/horizon/releases/download/nightly/sdk.json)。仓库已对齐时跳过三平台重建。

1. 发现新版时，Linux 在临时检出中调用共用脚本和官方 `cargo horizon-mod update`，一起更新 Horizon、Minecraft、Mixins，解析必要的 `Cargo.lock` 变化。记录清单和锁文件的摘要，供所有后续任务核对。
2. Linux、macOS 和 Windows 使用同一份候选文件和同一套同步脚本，验证签名 SDK、资源、原生及 WebAssembly 编译、格式、Clippy 和 Rust 测试。Linux 还运行 `make build`、`python3 scripts/release.py --check-package` 和 `cargo horizon-mod fits`。版本匹配的推送及有更新的每日构建会保留原生源码包和 SHA-256 校验文件 7 天。
3. 只有本仓库 `master` 的定时任务在三平台全部成功后，才进入独立的写入任务。再次核对 Nightly、清单、摘要和远端提交号，只提交已验证的 `horizon-mod.toml` 及有变化的 `Cargo.lock`。如果测试期间上游或 `master` 变化，本轮停止写入。提交信息包含验证记录的链接。
4. 普通推送、PR 和手动运行都无权写入。手动运行可在版本相同时演练候选文件传递。发布标签必须是 `v<模组版本>`，且三个版本字段都已对齐。内容 API 变化或测试失败时查看运行日志，手动完成必要的适配。

工作流不会修改模组自身的版本号、打标签或发布 Release。发布前在有图形设备和游戏资源的机器上执行 `make verify`，补充实机、联机、画面和启动器试装回归。

## 发布单个原生模组

构建使用 `make build`。`make native` 与 `make build` 共用[运行时清单生成脚本](../scripts/native_stage.py)。启动器 0.2.112 会检查开发依赖里的 SDK 特性，直接使用开发清单会因 `testing` 报 `E_NATIVE_FEATURES`。脚本在暂存副本中移除 `[dev-dependencies]`，让 Cargo 离线更新锁文件副本，根目录的开发清单和锁文件保持不变。构建目标先运行 `cargo fetch --locked` 准备缓存。打包和发布检查会对照运行时清单及锁文件核对产物。

运行 `make release`。查看 `target/publish/0.2.0/preview.md`、`release.md` 和 `submission.md`。命令会检查源码、运行全套 Rust 测试、编译原生库、生成单模组索引，并在独立临时目录里创建实例和安装模组。它不会发布、写入日常使用的实例、授予原生代码权限或启动游戏。

公开前核对作者、许可证、资源来源和提交声明。准备公开的代码应与打包时完全一致，包括未跟踪的新文件。按[官方发布指南](https://playhorizon.dev/docs/publish-a-mod)，把 `civilization-0.2.0.hmod` 作为 `v0.2.0` 的 GitHub Release 附件。输出目录下的 `registry/` 仅用于本地试装，只包含本次版本。更新时从 [horizon-rust/horizon-mods](https://github.com/horizon-rust/horizon-mods) 最新的 `main` 分支建立新分支，把生成的 `[[versions]]` 段放在 `mods/civilization.toml` 已有版本之前，原样保留历史记录。按需同步简介和截图，再用 `submission.md` 填写更新 PR，附上公开附件的下载链接。若正式发布时间变化，同步调整条目的 `published` 日期。已公开的版本不能替换文件。

`make release` 使用项目专用的 `cargo-horizon-mod`。提交上架前还可单独对照注册表[指定的审核版本](https://github.com/horizon-rust/horizon-mods/blob/main/.github/horizon-rev)复核。

## 本地整合包测试

Civilization 原生模组采用 [GNU AGPL 3.0](../LICENSE)（`AGPL-3.0-only`）。`.hmod` 随附许可证全文。整合包通过注册表引用该模组。

运行 `make pack`，产物在 `target/modpack/registry/`。本地打包和测试不会发布项目，也不会更改玩家的实例或授权。

| 文件 | 用途 |
| --- | --- |
| `civilization_pack-0.2.0.hpack` | Horizon 格式 1 的整合包，声明原生模组的 ID、版本和 SHA-256。沿用游戏语言设置，不写入 `options.txt` |
| `civilization-0.2.0.hmod` | 被整合包引用的原生模组，包含 Rust 源码、资源和数据 |

[Horizon 的整合包格式](https://github.com/horizon-rust/horizon/blob/main/docs/modding/src/reference/registry-index.md#hpack)要求启动器从注册表获取模组。单独发送 `.hpack` 无法安装未上架的本地模组。启动器 0.2.112 的拖入入口不接受 `.hpack`。原生模组的构建授权由玩家确认。

### 本机试玩

在仓库根目录运行 `make install-pack`。首次安装使用与清单匹配的已安装 Nightly，创建 `pack:civilization_pack`。只有安装命令使用临时注册表，实例会保留下来。再次执行时会核对已有文件，遇到同名但内容不同的整合包会停止，不会覆盖它。

Horizon 0.2.112 中，直接单击左栏的 **Civilization Pack** 会跳到「模组 → 整合包」。要打开这个实例的主页，请右键点击 **Civilization Pack**，选择「启动选项…」，再按 Esc 关闭「实例设置」。无需修改或保存设置。

确认主页标题为 **Civilization Pack**。在「开始游戏」下方找到「世界」左边的「已安装的模组 1」。Civilization 0.2.0 的开关在该行最右侧的「⋮」旁。首次安装时显示「原生 · 关闭」。确认信任该模组后再打开开关，按启动器提示授权并构建。进入主菜单后检查模组已加载，再创建生存世界。

### 验证安装

`scripts/modpack.py` 调用官方 `cargo horizon-mod check` 核对两个文件和依赖关系，再用 [Horizon 的本地测试注册表](https://github.com/horizon-rust/horizon/blob/main/docs/mod-browser.md) 在临时目录执行 `horizon-launcher mods install --source horizon civilization_pack`。测试检查独立配置、模组列表、原生文件内容和语言设置，确认新配置会等待玩家授权。临时索引和测试配置会随测试结束清理，测试不启动游戏。

首发只上架 Civilization 原生模组，玩家安装说明见 [play.txt](play.txt)。本地整合包只用于开发验证。

## 生存体验

26.4.1 使用独立实例 `civilization-2641`。首次运行会开新世界。即使存档同名，命令也不会打开或升级 26.3 实例 `civilization-dev` 的存档。

`make survival` 使用启动器的 `Civilization 2641` 实例目录，默认创建或继续 `Civilization-Survival`。首次进入使用生存模式和正常地形。存档保存在实例的 `saves/` 下，清理项目构建缓存不会删除它。先保存并退出游戏，再用同一命令加载最新代码。想另开世界可用 `make survival WORLD=Survival-02`，选择尚未使用的名字。已有世界保留原来的游戏模式。

## 本机开发

`make run` 使用独立游戏目录 `.horizon/dev/26.4.1/base`，默认进入 `Civilization-Dev`。它会跨重启保留，删除 `.horizon` 前注意备份。还可指定世界和额外客户端参数。

开新测试世界默认用 `make test-world`。也可以用 `make test-world WORLD=Wolf-Test-01` 指定新名字。启动前会读取当前游戏的超平坦预设，增加 129 层石头以沿用测试坐标，关闭结构生成。新生成的区块同样平坦。已有同名存档不会被改写，继续游玩时用 `make run WORLD=Wolf-Test-01`。

```sh
make run WORLD=Kitchen GAME_ARGS="--render-distance 6"
```

修改 Rust 或已打包的资源后退出客户端并重新运行同一条命令。启动器复用预编译游戏和匹配的模组构建。游戏内的 `/reload` 只适合重载数据包。

生存和创造模式默认都按个人发现展示手记。调试开关只影响本次启动的客户端。浏览完整图鉴不会写入进度，实际拿取或制作物品仍会照常记录。退出后重新运行 `make run` 即可恢复默认界面。

## 换一台机器

1. 准备 Git、Make、curl、rsync、rustup 和系统编译工具。安装 Python 3.12，或准备 Python 3 和 uv，由脚本按需安装 Python 3.12。首次运行 `make sync`，再用 `make doctor` 检查。
2. 实机调试还需安装 Horizon 启动器和 CLI。运行 `make prepare` 可提前准备匹配的 Nightly 和游戏资源。只做单模组开发可直接运行 `make run`。
3. 原生代码以当前用户权限运行，先审阅源码。首次使用启动器生存实例时运行 `make setup`，它会创建或复用按游戏版本区分的实例，例如 `Civilization 2641`，并向启动器传入 `--trust-native-code`。之后运行 `make survival`。

如果客户端报 `isn't registered in .../run-leases`，在 `make setup` 后用已登录的官方启动器运行一次基础版本。下面的示例需按当前版本替换实例和 Nightly 名称。命令在主菜单离屏渲染五帧后自动退出，不打开模组世界。随后再用 Make 启动构建版本。

```sh
horizon-launcher play --instance civilization-2641 --version nightly-2027-01-01-0632bb9 --arg=--offscreen --arg=--frames --arg=5
```

默认从 macOS 的 Horizon 版本目录匹配项目提交。可通过 `VERSIONS` 指定版本目录、`BASE` 指定版本名称、`RESOURCES` 指定包含 `horizon-resources.json` 的绝对路径。联调和实机测试需要该版本对应的 `horizon-client` 和 `horizon-ctl`。

## 后续升级

日常更新由定时任务处理。需手动适配时，先核对 [最新 Nightly](https://github.com/horizon-rust/horizon/releases/tag/nightly) 的完整提交号。使用对应版本的官方工具运行 `cargo horizon-mod update --horizon <目标提交号>`，检查 `horizon-mod.toml` 和 `Cargo.lock`，再重新构建。用 `cargo horizon-mod fits target/horizon-mod/civilization.hmod --build <目标提交号>` 核对目标，随后在该版游戏中运行实机测试。

升级时同步检查开发实例、资源和 SDK，重新运行 `make verify`。构建结束后，`scripts/native_version.py` 核对启动器实际选择的客户端、完整提交号和模组清单。如果模组被跳过或版本不一致，命令会在进入世界前终止。已安装的同版本预编译 API 和运行时可供 Cargo 复用。

## 自动化测试

- `make clippy` 把项目警告视为错误。缺少组件时，`make sync` 会自动安装。改动关键规则后可按[变异测试指南](mutation-testing.md)检查新增测试是否能发现故意引入的错误。
- [无界面测试指南](headless-testing.md)说明了 Horizon 提供的测试工具、项目补齐的部分和场景示例。`make test-module` 检查模块内的状态变化，`make test-integration` 检查多个模块如何传递物品与进度。这两个命令都不需要图形会话、游戏资源或存档。
- `make test` 先确认 SDK 已就绪，再执行 `cargo test`。SDK 的 `testing` 特性由开发依赖启用。已有 SDK 时可直接用 `cargo test journal::ui::transfer` 检查自动填充，或用 `cargo test -- --test-threads=1` 串行复查。玩法规则、存档与资源测试的边界见[单元测试评审](unit-test-review.md)。
- `cargo test --lib -- hearth::bundling paleo::basket paleo::kit wildlife::hunt::carcass` 可集中复查物品事务。短操作序列由 `src/lib.rs` 的 `test_sequences` 确定性枚举，断言保留失败输入。手记布局测试按屏幕位置和可见范围检查点击区域，可用 `cargo test journal::ui::tests` 单独运行。
- 添加物品时检查 `src/journal/catalog.rs` 中的 `entries()` 是否已收录，补齐两份语言文件。物品按索引顺序平铺，无需设置分类。调整普通配方时对照 `CRAFTING`，打制次数与烹饪时间由玩法代码直接提供。调整烹饪规则时同步核对[烹饪表](hearth-cooking.md)和 `src/hearth/cooking.rs` 测试中的 `MENU`。
- 玩家可见的文字放在 `assets/civilization/lang/{zh_cn,en_us}.json`。服务端用 `Text::translate` 传递翻译键与参数，客户端按当前语言显示。两份文件的显示条目及占位符应一致。拼音仅供中文搜索使用。
- [真实引擎测试](game-testing.md)使用离屏客户端和独立超平坦存档。`make test-game GAME_TEST=--list` 列出用例，`make test-game GAME_TEST=wood` 只检查柴捆的服务端交互。
- `make test-multiplayer` 需要允许本机回环连接。`make test-visual` 和 `make verify` 默认用 uv 准备 Python 3.12 和 Pillow 12.2.0，也可以通过 `VISUAL_PYTHON` 指定已安装 Pillow 的解释器。[并发与画面测试说明](game-testing.md#双客户端并发)列出了检查项和报告位置。
- `make smoke` 需要图形设备，按顺序启动六次离屏游戏。先运行 `survival`，便于尽早发现启动器的构建和资源注册问题。每次启动都使用独立的临时游戏目录和控制套接字，日志和截图保存在 `target/dev/smoke/`。
- `src/journal/ui.rs` 统一计算手记窗口边界。`ui/grid.rs` 以行为单位记录滚动位置，只绘制可见物品，点击范围与裁切区域一致。搜索框和 `ui/discoveries.rs` 中的详情独立于滚动区域。`ui/tests.rs` 检查三种尺寸下的窗口、滚动边界、拖动、点击区域和返回定位。
- `notes` 关闭调试入口，从空手记开始检查科技树灰色节点、回车和纵向拖动。随后在同一行从燧石切换到植物纤维，返回并查找未知条目，使用已知锤石推演打制，从线索搓绳。在全局图上缩放、拖动、点击搓绳并返回，复位后再进入装柄做法并合成石刀。对照 `notes-pan.png` 和 `notes-map-return.png` 可检查视角是否保留。最后检查火塘推演的食材范围，读取存档，确认只有搓绳和装柄两次实际操作写入做法记录。
- `paleo` 在生存模式下验证三种钩具、选饵、收线时机、钓线遮挡和浅水叉鱼，读取存档确认垂钓与叉捕分别记入手记。对照 `paleo-fishing.png` 和 `paleo-bite.png` 检查浮漂和咬钩提示。还会验证投矛、持刀分割、战利品只取不放、编织篮原格保存、防水胶、行走时的火把照明、油脂灯续燃、雨中过夜和野兽避火。单独运行方法见[旧石器野外指南](hunting.md#本地验收)。
- `wildlife` 在平地测试同一具尸体被抢食与重新打开后的数量、狼群折损、剑齿虎潜行与轻重伤反应、棕熊警告、七种动物的残血避战和退路受阻时的绕行。原牛起初背对玩家，测试检查它能否转身蓄力，并在玩家侧移后保持原来的冲撞朝向和路线。白天还会追赶冲撞后逃开的野猪，并在恐狼和斑鬣狗的轻伤自卫期结束后分别停步、追赶，核对它们是否回身反击。鳄鱼测试记录前 20 刻的游动距离，检查主动上岸、受击后从两格深的水里爬上一格高岸追咬和脱战回水。
- [恐狼](dire-wolf-ai.md)的实机测试会让白天的狼背对玩家出场，检查它能否转身朝向玩家、抬头小步倒退、跟随玩家横移转头，以及见火后加速逃跑。夜间试探时把玩家移到侧墙后，检查狼是否继续前往原目击点。
- 同伴感知测试分别检查白天一只狼受伤后另外两只是否都开始试探，以及夜间只有一只看得见玩家时，墙后的狼是否会靠近报告地点。Rust 测试固定各自的随机输入，验证同一条消息能引出两只进攻、一只撤退的不同决定。
- 跟撤测试只给头狼造成 8 点环境伤害，检查两只满血同伴是否也会撤离。在狼群与玩家之间竖墙，确认头狼停步。撤墙后检查它是否继续跑过 40 格，直到约 128 格时脱离视线。该场景使用 10 区块视距。手动复现可用 `make test-world GAME_ARGS="--render-distance 10"`。
- 三狼场景先检查队形展开、旺火驱赶和封火后仍看得见玩家时的持续逃离。另一场用手持火把把三只狼从不同方向赶开，切到创造模式后检查原来的两只同伴是否主动回到头狼身边。移除头狼后，将幸存者分开 20 格检查接任。再把跟随者打到 7/20 血，检查它能否逃离攻击者、在失去目标后归队，以及绕过挡在它与头狼之间的玩家。
- `python3 scripts/smoke.py /path/to/horizon-ctl river` 单独运行天然河岸测试。它用种子 237 生成世界，保留河道、草丛、碎石和砂砾坡。八条路线用固定站位，第九次在弯岸边退边跳。每次在水里召唤一只鳄鱼，由生存模式的玩家打掉它 1 点生命，验证它离水追上玩家并咬中。各次的坐标和生命值保存在 `target/dev/smoke/river-*.json`。
- `camp` 使用种子 237 的自然地形。在 (151, 116, 121) 检查岩厦净高、顶盖和原生守洞棕熊，确认火塘让同一头熊从洞口撤离，玩家能在原地度过雨夜。再用可控的环境检查减速、雨披、露天湿垫、封火、隔墙、中途熄火、炭火过夜、高处穿毛皮和存档。最后在同一片露天平地切换六个群系，对照 `camp-plains.png`、`camp-forest.png`、`camp-taiga.png`、`camp-snowy_plains.png`、`camp-jungle.png` 和 `camp-desert.png` 的体感读数。
- `camp-settled.png` 在测试角色达到 12 级、经验条部分填充时拍摄。检查画面里没有绿色经验条和等级数字。对照 `camp-cold.png`、`camp-mild.png` 和 `camp-hot.png`，确认横条两端与饱食度图标对齐，数字固定在横条右侧，白线从蓝端经过中点移向红端。
- `run`、`survival` 分别经开发和启动器入口打开调试图鉴，覆盖全量查阅、合成与重载。对照 `run-grid.png`、`run-grid-scroll.png` 和 `run-grid-bottom.png` 检查逐行滚动和拖到底部后搜索框与详情的位置。
- `notes-discovered-cord.png` 和 `notes-discovered-haft.png` 记录首次搓绳和装柄时的节点提示。客户端同步手记时对照前后两次的已掌握节点，仅对新增节点显示通知并播放本地提示音。登录同步、同一节点的其他做法和重复操作由 `progression_tests.rs` 覆盖。
- 中文条目的无声调拼音写在 `zh_cn.json` 的 `journal.civilization.pinyin.*`。搜索框用 Horizon 的 `screen_preedit_pre` 暂存组词，用 `screen_char_typed_pre` 接收上屏字符。控制接口的 `type` 只能覆盖上屏。手测系统输入法时，在完整图鉴中点击搜索框，输入拼音后取消一次，核对原查询不变，再选词上屏并检查结果。
- `run` 组先用英语搜索 `Roasting Spit` 并合成木烤签，再在同一世界切换为简体中文，搜索 `chaihuokun` 验证柴火捆配方。其余各组全程使用简体中文。
- `src/journal/knowledge.rs` 从物品等级与实际操作生成线索和做法。`Guide::contributes_to` 核对上游做法与下游用途，`Skill::ALL` 只决定目录顺序。`ui/tree.rs` 按本领合并做法并保留连线两端的具体记录，`ui/tree/draw.rs` 绘制相邻节点，`ui/field.rs` 绘制两档提示。增加工艺时，先确认哪个成功事件能证明玩家亲手完成，再补齐两种语言的标题、提示、完整做法及科技树短标题。用 `make test` 检查跳步、共享火塘、跨节点返回和窄窗口下的点击区域。
- `ui/tree/layout.rs` 用 `center` 和 `BRANCHES` 固定全图位置与走线。`overlay` 用个人记录给连线着色。灰色节点不含做法索引，详情只读取个人记录。增加本领时，把它放在来源右侧，为每个输入安排独立箭头。`ui/tree/overview.rs` 用同一套坐标变换绘制和判断点击。`ui/tree/tests.rs` 对照完整做法检查连线，覆盖未知节点、连线避让、指针缩放、双轴拖动、滚动条、返回和不同窗口尺寸。
- `src/journal/ui/demo.rs` 控制推演进度，`demo/scene.rs` 调用 Horizon 的 `draw_scene_with_quads`。打制推演复用实际敲击次数和石核变化。钻火推演根据个人发现选择香蒲绒或干草窝，移入火种后切换到 `stage=small`。修改石核或拉弓模型后，运行 `make test` 核对活动部件和资源的尺寸。
- 在 `src/journal/catalog.rs` 按玩家实际操作区分合成格配方与世界交互。前者用 `Method::grid` 展示 2×2 摆法。后者中的 27 条火塘烹饪配方和炭化棒尖使用临时方块实体做推演。绘制回调在手记持锁时执行，勿在回调内重新读取手记界面状态。普通玩家进入推演时，材料和做法切换范围随个人发现确定。只有调试图鉴下的火塘固定列出全部三个场景。
- `src/journal/ui/transfer.rs` 复用 `Method::grid`，在下一帧校验背包、光标与合成格。先匹配当前显示的材料，缺少时按配方顺序从同组中选取替代品。模拟整份配方的移位成功后，通过 Horizon 的 `MenuRef::click` 批量提交。游戏测试检查黑曜石片自动替换、手动选择优先级、光标持物和缺料时背包不变、木棍分格、工具磨损和两堆柴火合并到同一格。
- 测试在生存背包中合成两根烤签，核对石片损耗。重载后用 R、U 打开手记，检查关闭后物品保持原位。退出时读取测试存档，检查已发现的斧坯、已掌握的烤签与未取得的锤石。
