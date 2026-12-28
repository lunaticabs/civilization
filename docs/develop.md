# Civilization 开发

开发基线为 Minecraft 26.4.1 和 Horizon `nightly-2026-12-25-0342a42`，完整提交号见 [horizon-mod.toml](../horizon-mod.toml)。在仓库根目录运行。打开背包按 **J** 查阅[文明手记](field-journal.md)。启动和打包只使用 Civilization，保留原版配方书。

| 命令 | 用途 |
| --- | --- |
| `make survival` | 启动器按当前源码构建，进入持久生存存档 |
| `make run` | 用官方 `cargo horizon-mod run` 启动独立的创造模式开发世界 |
| `CIVILIZATION_JOURNAL_DEBUG=1 make run` | 在三个玩家页签旁加上「完整图鉴」，方便核对全部条目、配方和推演 |
| `make native` | 构建并核对 26.4.1 开发实例，不进入游戏 |
| `make check` | 检查 API、资源引用及打包规则 |
| `make test` | 运行 Rust 测试，核对手记、物品和配方 |
| `make smoke` | 在四个临时世界中验证手记、合成、狩猎、储物、营地照明、过夜与存档 |
| `make verify` | 完成检查、单元测试、打包和游戏测试 |
| `make build` | 输出 `target/horizon-mod/civilization.hmod` |
| `make release` | 在本地准备单模组的发行文件和 Horizon 上架材料，并在临时实例试装 |
| `make pack` | 生成原生模组和 Horizon 整合包，用临时本地注册表验证安装 |
| `make install-pack` | 通过本地注册表在本机 Horizon 中安装独立的 Civilization Pack 实例，保留玩家的授权选择 |

## 发布单个原生模组

运行 `make release`。查看 `target/publish/0.1.0/preview.md`、`release.md` 和 `submission.md`。命令会检查源码、运行单元测试、编译原生库、生成单模组索引，并在独立临时目录里创建实例和安装模组。它不会发布、写入日常使用的实例、授予原生代码权限或启动游戏。

公开前核对作者、许可证、资源来源和提交声明。准备公开的代码应与打包时完全一致，包括未跟踪的新文件。按[官方发布指南](https://playhorizon.dev/docs/publish-a-mod)，把 `civilization-0.1.0.hmod` 作为 `v0.1.0` 的 GitHub Release 附件。仅将输出目录下 `registry/` 里的内容按原路径加入 [horizon-rust/horizon-mods](https://github.com/horizon-rust/horizon-mods)，用 `submission.md` 填写审核申请。若正式发布时间变化，同步调整条目的 `published` 日期。已公开的版本不能替换文件。

本地审核使用 PATH 中的 `cargo-horizon-mod`。复核时可把注册表 [指定版本](https://github.com/horizon-rust/horizon-mods/blob/main/.github/horizon-rev) 的工具目录放在 PATH 最前面。检查器的版本和模组编译使用的游戏 SDK 分别管理。首次提交只包含一个项目，模组更新时在原注册表条目上追加新版本，保留已有记录。

## 本地整合包测试

Civilization 原生模组采用 [GNU AGPL 3.0](../LICENSE)（`AGPL-3.0-only`）。`.hmod` 随附许可证全文。整合包通过注册表引用该模组。

运行 `make pack`，产物在 `target/modpack/registry/`。本地打包和测试不会发布项目，也不会更改玩家的实例或授权。

| 文件 | 用途 |
| --- | --- |
| `civilization_pack-0.1.0.hpack` | Horizon 格式 1 的整合包，声明原生模组的 ID、版本和 SHA-256。沿用游戏语言设置，不写入 `options.txt` |
| `civilization-0.1.0.hmod` | 被整合包引用的原生模组，包含 Rust 源码、资源和数据 |

[Horizon 的整合包格式](https://github.com/horizon-rust/horizon/blob/main/docs/modding/src/reference/registry-index.md#hpack)要求启动器从注册表获取模组。单独发送 `.hpack` 无法安装未上架的本地模组。启动器 0.2.112 的拖入入口不接受 `.hpack`。原生模组的构建授权由玩家确认。

### 本机试玩

在仓库根目录运行 `make install-pack`。首次安装使用已安装的 `nightly-2026-12-25-0342a42`，创建 `pack:civilization_pack`。只有安装命令使用临时注册表，实例会保留下来。再次执行时会核对已有文件，遇到同名但内容不同的整合包会停止，不会覆盖它。

Horizon 0.2.112 中，直接单击左栏的 **Civilization Pack** 会跳到「模组 → 整合包」。要打开这个实例的主页，请右键点击 **Civilization Pack**，选择「启动选项…」，再按 Esc 关闭「实例设置」。无需修改或保存设置。

确认主页标题为 **Civilization Pack**。在「开始游戏」下方找到「世界」左边的「已安装的模组 1」。Civilization 0.1.0 的开关在该行最右侧的「⋮」旁。首次安装时显示「原生 · 关闭」。确认信任该模组后再打开开关，按启动器提示授权并构建。进入主菜单后检查模组已加载，再创建生存世界。

### 验证安装

`scripts/modpack.py` 调用官方 `cargo horizon-mod check` 核对两个文件和依赖关系，再用 [Horizon 的本地测试注册表](https://github.com/horizon-rust/horizon/blob/main/docs/mod-browser.md) 在临时目录执行 `horizon-launcher mods install --source horizon civilization_pack`。测试检查独立配置、模组列表、原生文件内容和语言设置，确认新配置会等待玩家授权。临时索引和测试配置会随测试结束清理，测试不启动游戏。

首发只上架 Civilization 原生模组，玩家安装说明见 [play.txt](play.txt)。本地整合包只用于开发验证。

## 生存体验

26.4.1 使用独立实例 `civilization-2641`。首次运行会开新世界。即使存档同名，命令也不会打开或升级 26.3 实例 `civilization-dev` 的存档。

`make survival` 使用启动器的 `Civilization 2641` 实例目录，默认创建或继续 `Civilization-Survival`。首次进入使用生存模式和正常地形。存档保存在实例的 `saves/` 下，清理项目构建缓存不会删除它。先保存并退出游戏，再用同一命令加载最新代码。想另开世界可用 `make survival WORLD=Survival-02`，选择尚未使用的名字。已有世界保留原来的游戏模式。

## 本机开发

`make run` 使用独立游戏目录 `.horizon/dev/26.4.1/base`，默认进入 `Civilization-Dev`。它会跨重启保留，删除 `.horizon` 前注意备份。还可指定世界和额外客户端参数。

```sh
make run WORLD=Kitchen GAME_ARGS="--render-distance 6"
```

修改 Rust 或已打包的资源后退出客户端并重新运行同一条命令。启动器复用预编译游戏和匹配的模组构建。游戏内的 `/reload` 只适合重载数据包。

生存和创造模式默认都按个人发现展示手记。调试开关只影响本次启动的客户端。浏览完整图鉴不会写入进度，实际拿取或制作物品仍会照常记录。退出后重新运行 `make run` 即可恢复默认界面。

## 换一台机器

1. 安装 Horizon 启动器及 CLI、Rust 和官方 [cargo-horizon-mod](https://github.com/horizon-rust/horizon/blob/main/docs/modding/src/start/first-mod.md)。准备好 `horizon-mod.toml` 锁定的 Nightly 和 Minecraft 26.4.1 资源。开发命令还使用 Make、Python 3 和 rsync。
2. 运行 `rustup toolchain install 1.99.1 --profile minimal --target wasm32-unknown-unknown`。该版打包工具会按版本名查找 Rust。然后运行 `make check` 获取 SDK。只做单模组开发可直接运行 `make run`。
3. 运行前先审阅原生模组源码。首次运行 `make setup` 会创建或复用 `Civilization 2641` 并向启动器传入 `--trust-native-code`。原生模组以当前用户权限运行，启动器会记住信任。之后运行 `make survival` 即可。

如果刚安装 Nightly，运行 `make prepare` 准备资源。如果客户端报 `isn't registered in .../run-leases`，在 `make setup` 后用下面的官方命令启动一次基础版本，停在主菜单并正常退出，随后再用 Make 启动构建版本。不要在基础版本打开模组世界。

```sh
horizon-launcher play --instance civilization-2641 --version nightly-2026-12-25-0342a42
```

默认从 macOS 的 Horizon 版本目录匹配项目提交。可通过 `VERSIONS` 指定版本目录、`BASE` 指定版本名称、`RESOURCES` 指定包含 `horizon-resources.json` 的绝对路径。联调和自动化测试需要该版本对应的 `horizon-client` 和 `horizon-ctl`。

## 后续升级

保留旧包，在修改版本前运行 `cargo horizon-mod fits target/horizon-mod/civilization.hmod --build <目标提交号>`。启动器依据包内 `uses.json` 判断是否能沿用旧包。26.3 到 26.4.1 时，检查标记了 `src/hearth/bundling.rs` 中本地的 `Recipe` 和 `src/rubble.rs` 中对 `DatapackValue::Text` 的匹配。启动器跳过了旧包。按新 SDK 重新编译后两处代码都能直接使用。

升级时同步检查开发实例、资源和 SDK，重新运行 `make verify`。构建结束后，`scripts/native_version.py` 核对启动器实际选择的客户端、完整提交号和模组清单。如果模组被跳过或版本不一致，命令会在进入世界前终止。已安装的同版本预编译 API 和运行时可供 Cargo 复用。

## 自动化测试

- `make test` 仅为测试进程打开 SDK 的 `testing` 特性。添加物品时同步补充 `src/journal/catalog.rs` 的章节索引和两份语言文件。调整普通配方时对照 `CRAFTING`，打制次数与烹饪时间由玩法代码直接提供。
- 玩家可见的文字放在 `assets/civilization/lang/{zh_cn,en_us}.json`。服务端用 `Text::translate` 传递翻译键与参数，客户端按当前语言显示。两份文件的显示条目及占位符应一致。拼音仅供中文搜索使用。
- `make smoke` 需要图形会话，按顺序启动四次游戏。测试期间让窗口保持可见，避免手动操作。每次启动都使用独立的临时游戏目录和控制套接字，日志和截图保存在 `target/dev/smoke/`。
- `notes` 关闭调试入口，从空手记开始，查找未知条目，使用已知锤石推演打制，从线索搓绳，再从科技树进入装柄做法并合成石刀。最后检查火塘推演的食材范围，读取存档，确认只有搓绳和装柄两次实际操作写入做法记录。
- `paleo` 在生存模式下验证投矛、持刀分割和战利品只能取出，检查编织篮打掉再放下后物品是否留在原格。还会测试防水胶、行走时的火把照明、油脂灯续燃、雨中过夜和野兽避火。单独运行方法见[狩猎与营地](hunting.md)。
- `run`、`survival` 分别经开发和启动器入口打开调试图鉴，覆盖全量查阅、合成与重载。
- `notes-discovered-cord.png` 和 `notes-discovered-haft.png` 记录首次搓绳和装柄时的节点提示。客户端同步手记时对照前后两次的已掌握节点，仅对新增节点显示通知并播放本地提示音。登录同步、同一节点的其他做法和重复操作由 `progression_tests.rs` 覆盖。
- 中文条目的无声调拼音写在 `zh_cn.json` 的 `journal.civilization.pinyin.*`。搜索框用 Horizon 的 `screen_preedit_pre` 暂存组词，用 `screen_char_typed_pre` 接收上屏字符。控制接口的 `type` 只能覆盖上屏。手测系统输入法时，在完整图鉴中点击搜索框，输入拼音后取消一次，核对原查询不变，再选词上屏并检查结果。
- `run` 组先用英语搜索 `Roasting Spit` 并合成木烤签，再在同一世界切换为简体中文，搜索 `chaihuokun` 验证柴火捆配方。其余两组全程使用简体中文。
- `src/journal/knowledge.rs` 从物品等级与实际操作生成问题和已掌握做法。`src/journal/ui/field.rs` 绘制两档提示，`tree.rs` 将同类做法归入一个节点。增加工艺时，先确认哪个成功事件能证明玩家亲手完成，再补两种语言的标题、默认提示与完整做法。检查只得到成品、只阅读答案、在共享火塘完成烹饪这几种情况。
- `src/journal/ui/demo.rs` 控制推演进度，`demo/scene.rs` 调用 Horizon 的 `draw_scene_with_quads`。打制推演复用实际敲击次数和石核变化。钻火推演根据个人发现选择香蒲绒或干草窝，移入火种后切换到 `stage=small`。修改石核或拉弓模型后，运行 `make test` 核对活动部件和资源的尺寸。
- 在 `src/journal/catalog.rs` 按玩家实际操作区分合成格配方与世界交互。前者用 `Method::grid` 展示 2×2 摆法。后者中的 27 条火塘烹饪配方和炭化棒尖使用临时方块实体做推演。绘制回调在手记持锁时执行，勿在回调内重新读取手记界面状态。普通玩家进入推演时，材料和做法切换范围随个人发现确定。只有调试图鉴下的火塘固定列出全部三个场景。
- `src/journal/ui/transfer.rs` 复用 `Method::grid`，在下一帧校验背包、光标与合成格。先匹配当前显示的材料，缺少时按配方顺序从同组中选取替代品。模拟整份配方的移位成功后，通过 Horizon 的 `MenuRef::click` 批量提交。游戏测试检查黑曜石片自动替换、手动选择优先级、光标持物和缺料时背包不变、木棍分格、工具磨损和两堆柴火合并到同一格。
- 测试在生存背包中合成两根烤签，核对石片损耗。重载后用 R、U 打开手记，检查关闭后物品保持原位。退出时读取测试存档，检查已发现的斧坯、已掌握的烤签与未取得的锤石。
