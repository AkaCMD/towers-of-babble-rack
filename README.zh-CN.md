# Towers of Babble 字母速查

[English](README.md)

一个用 Rust 和 Ratatui 编写的《Towers of Babble》终端工具。输入牌面即可查游戏词、看效果，或将整副牌拆成多个词。程序界面使用英文。

## 运行

在 Windows 上用 Rust 构建，并指定本机游戏的 `StreamingAssets` 目录：

```powershell
cargo build --release --locked
$gameData = 'X:\SteamLibrary\steamapps\common\Towers of Babble\TowersOfBabble_Data\StreamingAssets'
.\target\release\towers-of-babble-rack.exe --data-dir $gameData
```

也可以不打开界面，直接输出一次查询结果：

```powershell
.\target\release\towers-of-babble-rack.exe --data-dir $gameData --query 'I N T O N I I T Y E'
.\target\release\towers-of-babble-rack.exe --data-dir $gameData --split 'I N T O N I I T Y E'
```

如果已将 `tobr` 启动命令加进 `PATH`，可以用 `tobr` 代替可执行文件路径。

## 操作

- 直接键入或粘贴牌面，例如 `INTONIITYE`。不区分大小写，粘贴内容中的空格可忽略。单词可以只使用部分牌，重复字母不能超出牌面数量。不支持截图识别或通配符。
- **F2** 在 **Word search**（单词速查）和 **Full-rack splits**（全牌拆分）之间切换，保留牌面和首字母筛选。单词视图中，**Tab / Shift+Tab** 切换类型，组内长词优先。
- **F4** 在 **Rack**（牌面）和 **Initials**（首字母）输入框之间切换。输入 `TH` 后，单词视图显示 T **或** H 开头的词；拆分必须同时有 T 开头**和** H 开头的词，其他词不限。留空表示不限。
- **↑ / ↓** 选择结果。在单词速查中，焦点位于 **Rack** 时按**空格**消费选中词、扣除对应字母，并刷新结果。首项默认是预览（`›`），按 **↑** 确认为选中（`▸`）。每次扣牌后需重新选词；剩余牌顺序和首字母筛选不变。这只在本地模拟，不会改动游戏。
- 在全牌拆分中按 **F3** 切换词数少或多优先。每组必须用完牌面，且至少包含两个不同拼写的词。最多显示 100 组；达到搜索工作量上限时会提示结果可能不完整。
- **PgUp / PgDn** 翻页，**Shift+↑ / Shift+↓** 滚动详情，**Backspace** 删除当前框末尾字母，**Ctrl+U** 清空当前框，**Esc** 或 **Ctrl+C** 退出。

四种类型各有图标和颜色：**▲ Tower**（战斗塔，红）、**◆ Harvester**（采集器，绿）、**▶ Action Mod**（动作模组，蓝）、**✦ Quality Mod**（特性模组，品红）。拆分结果用相同图标标出类型构成。详情分区展示游戏释义和效果，窄窗口中会移到表格下方。

## 游戏数据

程序只读本机游戏的 `units.json`、`definitions.json` 和 `blacklist.txt`，不复制或修改这些文件，不读存档，不需要联网。每种拼写使用游戏选定的释义和类型。Steam build `27074931` 排除黑名单后有 195,358 个词；其他版本可能不同。候选不代表特定存档或模式中一定可用。

效果采用游戏英文术语，如 `Crit`、`Shred` 和 `Heal Aura`。数值是游戏数据中的基础值，不等于实际概率或伤害，也不计算牌面升级、模组叠加或遗物等加成。
