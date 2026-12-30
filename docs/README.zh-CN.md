<img src="../icon.png" alt="月夜里的火塘" align="right" width="100">

# Civilization · 史前生存

[English](../README.md) · **简体中文** · [0.2.0 审核指南（英文）](review-0.2.0.md) · [下载测试版](https://github.com/lunaticabs/civilization/releases/tag/v0.2.0)

Civilization 是为 **Minecraft Java 版 26.4.1** 制作的 **Horizon 原生生存模组**。一片燧石能做什么？先打出锋利的石片，再用它割取草茎里的纤维。把纤维搓成绳，给石刃绑上木柄。天黑前，试试用亲手点燃的火塘烤熟一顿晚饭。

**0.2.0 测试版更新**

- **新增狩猎系统**　按住右键蓄力，松开投矛。用石刀分割猎物，取走肉、皮和筋骨。还可以在浅水叉鱼，或用朽木虫、生河蚌挂饵垂钓。
- **新增温度系统**　留意饱食度下方的冷热表。正午太热就去树荫下乘凉。寒夜里，试试用旺火逼退守洞的棕熊，在岩厦里的火塘旁铺好干燥的睡垫。
- **优化《文明手记》**　在「我的发现」中按图标浏览物品，拖动和缩放科技树，点开节点查看材料来源和后续用途。

[旧石器野外指南](hunting.md) · [文明手记图解](field-journal.md)

| 火塘烹饪 | 文明手记 · 石器打制 |
| --- | --- |
| ![烤签上的鱼和鸡肉，灰烬和石板上的食物](images/cooking/after.png) | ![手记用三维推演展示锤石敲击的时机](images/journal/known-hammer.png) |

## 第一天

木质工具配方已禁用。开局先找找地上的碎石堆。

1. **找燧石和锤石。** 空手右击碎石堆，找一块燧石。去河岸捡石英岩卵石，或用玄武岩碎块当锤石。
2. **打制石片。** 拿着燧石潜行右击硬地，空手右击石核切换选型。换上锤石右击开敲，等指针进入绿区时点击。命中金色区域可以提高品质。
3. **翻开手记。** 在生存背包里按 **J**。先读「探索线索」，卡住时再展开完整做法。可以旋转和暂停三维推演。科技树会记录你亲手完成的工艺，单纯阅读不会解锁进度。
4. **生火做饭。** 用四份柴火合成火塘，在水边找香蒲绒当引火物。用火弓钻木，或用燧石和黄铁矿击出火星。把食物埋进灰里、插上木签或摆上石板。看到蒸汽时记得及时收取，以免烤焦。

空手右击林下枯枝或徒手折下两格高的幼树，可得一根柴火。用打制石斧砍下三格高的小树，可得两根柴火。成年树需要更好的斧头。把一根柴火和一件石片或石刀分格放进背包合成栏，就能削出一根木棍。[查看同一片林地的前后对照和采集方法](trees.md)。

[火塘与食材](hearth-cooking.md) · [采集引火物](tinder.md)

## 安装

[0.2.0 测试版](https://github.com/lunaticabs/civilization/releases/tag/v0.2.0) 提供独立原生模组 `civilization-0.2.0.hmod`，无需其他前置模组。

安装前请核对 [Horizon 模组页](https://playhorizon.dev/mods/civilization)上的版本号。官方发布更新后，启动器才会提供 0.2.0。

1. 选择或创建适用于 Minecraft 26.4.1 的 Horizon 实例。请使用最新的 Horizon Nightly。0.2.0 发布时的目标版本为 `nightly-2026-12-29-fbf1ec3`，不保证旧版兼容。
2. 打开「模组」，选择 Horizon 来源，搜索 **Civilization**，核对作者 **lunaticabs** 后安装。在实例主页的「已安装的模组」里确认。
3. 原生 Rust 代码会以你的用户权限运行。先查看[对应版本的源码](https://github.com/lunaticabs/civilization/tree/v0.2.0)，确认信任后再允许构建。
4. 推荐新建生存世界。已有世界请先备份，新地物只会在新生成的区块出现。

联机时，服务端和玩家需要安装相同版本的模组。每位玩家都可以在「选项 → 语言」中独立选择简体中文或 English (US)。[玩家安装步骤](play.txt)

## 开发与审核

[0.2.0 英文审核指南](review-0.2.0.md) 提供送审源码、SDK 版本和发行文件校验值，并说明存档读写及游戏内通信方式。

复现发行包时请使用 [v0.2.0 标签](https://github.com/lunaticabs/civilization/tree/v0.2.0)、Rust 1.99.1、Make 和 [Horizon 官方模组工具](https://playhorizon.dev/docs/make-a-mod)。在仓库根目录执行以下命令。

```sh
make check test build
cargo horizon-mod check target/horizon-mod/civilization.hmod
```

输出文件为 `target/horizon-mod/civilization.hmod`。打包时会包含 README，默认分支上的文档改动会改变文件校验值。[开发说明](develop.md)

## 署名与许可

本项目使用了 AI 辅助开发和编写文档。游玩时无需 AI 服务。

© 2026 lunaticabs · [AGPL-3.0-only](../LICENSE)
