# Towers of Babble 字母速查

独立的 Rust / Ratatui 终端工具。输入牌面字母，可以速查单词和效果，也可以查将整副牌拆成多个游戏词的组合。

## 运行

在本机 Windows Terminal / PowerShell 中输入 `tobr`。也可以直接运行 `D:\git-repos\towers-of-babble-rack\target\release\towers-of-babble-rack.exe`。

从源码构建：`cargo build --release --locked`。如果游戏不在默认位置，传入实际的 `StreamingAssets`：

```powershell
tobr --data-dir 'X:\SteamLibrary\steamapps\common\Towers of Babble\TowersOfBabble_Data\StreamingAssets'
```

也可以输出一次性查询结果：

```powershell
tobr --query 'I N T O N I I T Y E'
tobr --split 'I N T O N I I T Y E'
```

## 操作

- 直接键入或用终端的粘贴快捷键粘贴字母，例如 `INTONIITYE`。不区分大小写，忽略 ASCII 空白。可以只用一部分牌，重复字母不能超出牌面数量。不识别截图或通配符。
- `F2` 在**单词速查**和**全牌拆分**之间切换，保留当前牌面和首字母筛选。单词视图的单词、效果、类型分列对齐；`Tab` / `Shift+Tab` 切换分类。类型颜色与文字同时展示，全部视图中每类长词优先，同长度按字母顺序。
- `F4` 在牌面和首字母框之间切换。输入 `T H`（或 `TH`），单词视图显示 T 或 H 开头的词；拆分视图要求组合同时有 T 开头与 H 开头的词，其他词的首字母不限。空白表示不限，重复首字母只算一次。
- 全牌拆分每组至少两个拼写不同的词，每张牌只用一次，必须用完；不额外限制一组的词数。默认词数少优先，按 `F3` 在少优先和多优先之间切换，重新搜索并按当前排序最多展示 100 组。表格相邻三列显示组合、词数和各类型的数量。如果搜索达到工作量上限，会提示结果可能不完整。
- 详情用标题和细分隔线区分内容。单词详情分开显示词名与英文释义、游戏效果、基础属性；拆分详情先显示组合总览，再逐词展示效果和释义。窗口过窄时，详情移到表格下方。
- `↑` / `↓` 选词或组合；`PgUp` / `PgDn` 翻页；`Shift+↑` / `Shift+↓` 滚动详情；`Backspace` 删除当前输入框的末尾字母；`Ctrl+U` 清空当前框；`Esc` 或 `Ctrl+C` 退出。

## 数据范围

只读本机游戏的 `units.json`、`definitions.json`、`blacklist.txt`，不复制词库、不联网、不读存档。每种拼写只有一个候选，使用游戏选定的释义和分类。按本机测试的 Steam build `27074931`，排除黑名单后有 195,358 条；这不是当前存档或玩法模式的可用词清单。

效果优先显示游戏英文术语（如 `Crit`、`Shred`、`Heal Aura`），详情附中英文简释。数值保留游戏文件中的基础值；不会把基础点数直接当成概率或伤害，也不计算牌面升级、模组叠加、遗物等对局内加成。
