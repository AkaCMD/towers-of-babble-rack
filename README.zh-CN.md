# Towers of Babble 字母速查

[English](README.md)

一个用 Rust 和 Ratatui 编写的《Towers of Babble》终端工具。输入牌面即可查游戏词、看效果，或将整副牌拆成多个词。程序界面使用英文。

## 界面预览

### 单词速查

![左侧显示候选单词，右侧显示 AXE 的释义和效果](docs/images/word-search.png)

### 全牌拆分

![全牌拆分列表选中 OXY + EE + JA，右侧显示各词详情](docs/images/full-rack-splits.png)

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
- **F2** 在 **Word search**（单词速查）和 **Full-rack splits**（全牌拆分）之间切换，保留牌面和首字母筛选。单词视图中，**Tab / Shift+Tab** 切换类型。
- **F4** 在 **Rack**（牌面）和 **Initials**（首字母）输入框之间切换。输入 `TH` 后，单词视图显示 T **或** H 开头的词；拆分必须同时有 T 开头**和** H 开头的词，其他词不限。留空表示不限。
- **↑ / ↓** 选择结果。在单词速查中，无论焦点在 **Rack** 还是 **Initials**，都可以按**空格**消费选中词、扣除对应字母，并刷新结果。首项默认是预览（`›`），按 **↑** 确认为选中（`▸`）。每次扣牌后需重新选词；剩余牌顺序和首字母筛选不变。这只在本地模拟，不会改动游戏。
- 按 **F3** 或点击顶部的 **F3** 按钮切换排序。单词速查按类型分组，组内可切换短词或长词优先；全牌拆分可切换词数少或多优先。两种视图各自保留排序。每组必须用完牌面，且至少包含两个不同拼写的词。最多显示 100 组；达到搜索工作量上限时会提示结果可能不完整。
- **F5** 打开 **Level Mods**（关卡规则）。按游戏内本关显示的规则勾选，用 **← / →** 或 **[-] / [+]** 调整门槛。**↑ / ↓** 移动，**空格**勾选，**Enter / F5** 应用，**Esc** 取消。速查结果以及拆分中的每个词都会遵守已应用的规则。
- 窗口太矮、放不下两个面板时，按 **F6** 或点击 **Show details / Show results**，在详情与结果间切换。输入框出现 `‹` 或 `›` 时，按 **← / →** 查看当前框中隐藏的字母，不会改动输入。
- 支持鼠标的终端里，可以点击输入框、视图页签、类型和结果行。列表上的滚轮逐项移动选中项并更新详情；详情上的滚轮滚动文本。点击和滚轮都不会扣牌。
- **PgUp / PgDn** 翻页，**Shift+↑ / Shift+↓** 滚动详情，**Backspace** 删除当前框末尾字母，**Ctrl+U** 清空当前框。关卡规则面板外，**Esc** 或 **Ctrl+C** 退出。

四种类型各有图标和颜色：**▲ Tower**（战斗塔，红）、**◆ Harvester**（采集器，绿）、**▶ Action Mod**（动作模组，蓝）、**✦ Quality Mod**（特性模组，品红）。拆分结果用相同图标标出类型构成。详情分区展示游戏释义和效果；窗口窄但高度足够时，详情会移到表格下方。确认选中的整行使用高对比度文字。

预览使用这组浅色终端配色：背景 `#FDF6E3`、前景 `#334155`、ANSI 红 `#A32329`、绿 `#426300`、蓝 `#165B97`、品红 `#8F2864`、亮黑 `#536771`。若终端用高亮 ANSI 颜色渲染粗体，可将四种类型的高亮色设为相同色值。程序不会修改你的终端主题。

## 游戏数据

程序只读本机游戏的 `units.json`、`definitions.json` 和 `blacklist.txt`，不复制或修改这些文件，不读存档，不需要联网。每种拼写使用游戏选定的释义和类型。Steam build `27074931` 排除黑名单后有 195,358 个词；其他版本可能不同。难度影响哪些规则可能出现，但同难度的关卡可能有不同规则。Level Mods 需要手动勾选，仅筛拼词规则（词长、基础字母分、必含字母、重复字母及首尾元音／辅音），不判断背包、已建的塔或模组、放置限制等实时状态。未勾选任何规则时，查询与原版一致；命令行的 `--query` 和 `--split` 也不应用这些规则。

效果采用游戏英文术语，如 `Crit`、`Shred` 和 `Heal Aura`。数值是游戏数据中的基础值，不等于实际概率或伤害，也不计算牌面升级、模组叠加或遗物等加成。
