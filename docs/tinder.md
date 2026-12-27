# 引火物实机对比

同一测试存档、同一机位，左列为旧版，右列为新版。第一人称画面下方可以对照物品栏图标。

| 物品 | 旧版 | 新版 |
| --- | --- | --- |
| 树干上的火绒菌 | ![原菌旧版](images/tinder/old-cap.png) | ![原菌新版](images/tinder/cap.png) |
| 干朽木 | ![干朽木旧版](images/tinder/old-punkwood.png) | ![干朽木新版](images/tinder/punkwood.png) |
| 火绒菌 | ![火绒菌旧版](images/tinder/old-tinder_fungus.png) | ![火绒菌新版](images/tinder/tinder_fungus.png) |
| 火绒菌肉 | ![菌肉旧版](images/tinder/old-fungus_flesh.png) | ![菌肉新版](images/tinder/fungus_flesh.png) |
| 阿玛杜 | ![阿玛杜旧版](images/tinder/old-amadou.png) | ![阿玛杜新版](images/tinder/amadou.png) |

新版参考了 [Naturalis 的火绒菌图鉴](https://mushrooms.linnaeus.naturalis.nl/linnaeus_ng/app/views/species/taxon.php?id=100737)中的蹄形轮廓和同心生长带，以及[干朽木实物](https://survival-kompass.de/en/what-is-punkwood/)的浅色木芯与破碎边缘。

## 生存模式验证

指令用于搭建场景、给物品和设置临近转换的火候。用粗制燧石斧右键横放的橡木原木后，斧头耐久从 32 降至 31，背包没有增加柴火。现场出现 4 个单根掉落物，靠近后背包收到 4 根。相邻掉落物可能自动合堆。

[劈开原木时弹出四根柴火的早期测试截图](images/tinder/firewood.png)记录了掉落行为。当前造型见[背包图标](images/firewood-inventory.png)和[手持与地面散柴](images/firewood-placed.png)。

火绒菌在下方原木被劈开后仍附着在侧面的朽木节上。移除支撑它的朽木节，菌随之脱落。空手右键采下可获得一朵。

火塘从微火自动转旺火，再从旺火转稳定炭火。给稳定炭火添空松果后仍是炭火，添柴后立即恢复旺火。
