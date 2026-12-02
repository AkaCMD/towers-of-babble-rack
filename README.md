# Towers of Babble Rack Assistant

[Simplified Chinese](README.zh-CN.md)

A Rust/Ratatui terminal tool for **Towers of Babble**. Enter the letters on your rack to find game words, check their effects, or split the whole rack into several words.

## Run

Build with Rust on Windows, then point the tool at your game's `StreamingAssets` folder:

```powershell
cargo build --release --locked
$gameData = 'X:\SteamLibrary\steamapps\common\Towers of Babble\TowersOfBabble_Data\StreamingAssets'
.\target\release\towers-of-babble-rack.exe --data-dir $gameData
```

To print one set of results without opening the TUI:

```powershell
.\target\release\towers-of-babble-rack.exe --data-dir $gameData --query 'I N T O N I I T Y E'
.\target\release\towers-of-babble-rack.exe --data-dir $gameData --split 'I N T O N I I T Y E'
```

If you have installed a `tobr` launcher on your `PATH`, you can use `tobr` in place of the executable path.

## Controls

- Type or paste your rack, such as `INTONIITYE`. Case and spaces in pasted letters do not matter. Words may use part of the rack, but cannot use more copies of a letter than you have. Screenshots and wildcards are not supported.
- **F2** switches between **Word search** and **Full-rack splits**, keeping the rack and initials filter. In Word search, **Tab / Shift+Tab** switches type, and longer words appear first within each type.
- **F4** switches between **Rack** and **Initials**. With `TH` as the filter, Word search shows words beginning with T **or** H. A full-rack split must contain at least one T word **and** one H word; the other words can start with any letter. An empty filter matches any initial.
- **↑ / ↓** selects a result. In Word search, while the **Rack** field has focus, press **Space** to spend the selected word's tiles and refresh the results. The top row starts as a preview (`›`); press **↑** to confirm it (`▸`). Select again before spending another word. The remaining rack stays in order and the initials filter stays active. This does not alter the game.
- **F3** switches between fewest and most words first in Full-rack splits. A split uses every tile exactly once and contains at least two distinct words. The tool displays up to 100 combinations and reports when the search limit may have left results incomplete.
- **PgUp / PgDn** pages through results. **Shift+↑ / Shift+↓** scrolls details. **Backspace** removes the last letter in the active field; **Ctrl+U** clears that field. **Esc** or **Ctrl+C** quits.

Each type has both a symbol and a color: **▲ Tower** (red), **◆ Harvester** (green), **▶ Action Mod** (blue), and **✦ Quality Mod** (magenta). Split results use the same symbols to show the type mix. Detail sections show game definitions and effects, and move below the table in narrow terminals.

## Game data

The tool reads the installed game's `units.json`, `definitions.json`, and `blacklist.txt` without copying or changing them. It does not read saves or require a network connection. Each spelling uses the game's chosen definition and type. Steam build `27074931` provided 195,358 words after the blacklist was applied; your installed build may differ. The catalog does not account for which words a particular save or game mode allows.

Effects use the game's English names, such as `Crit`, `Shred`, and `Heal Aura`. The numbers are raw base values from the game data, not computed probabilities, damage, or in-game stats after tile upgrades, stacking, or relics.
