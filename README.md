# Towers of Babble Rack Assistant

[Simplified Chinese](README.zh-CN.md)

A Rust/Ratatui terminal tool for **Towers of Babble**. Enter the letters on your rack to find game words, check their effects, or split the whole rack into several words.

## Interface preview

### Word search

![Word search with matching words on the left and details for AXE on the right](docs/images/word-search.png)

### Full-rack splits

![Full-rack split results with OXY + EE + JA selected and word details on the right](docs/images/full-rack-splits.png)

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
- **F2** switches between **Word search** and **Full-rack splits**, keeping the rack and initials filter. In Word search, **Tab / Shift+Tab** switches type.
- **F4** switches between **Rack** and **Initials**. With `TH` as the filter, Word search shows words beginning with T **or** H. A full-rack split must contain at least one T word **and** one H word; the other words can start with any letter. An empty filter matches any initial.
- **↑ / ↓** selects a result. In Word search, press **Space** to spend the selected word's tiles and refresh the results, whether **Rack** or **Initials** has focus. The top row starts as a preview (`›`); press **↑** to confirm it (`▸`). Select again before spending another word. The remaining rack stays in order and the initials filter stays active. This does not alter the game.
- Press **F3** or click the **F3** button at the top to change the sort order. Word search switches between shortest and longest within each type; Full-rack splits switches between fewest and most words. Each view keeps its own sort order. A split uses every tile exactly once and contains at least two distinct words. The tool displays up to 100 combinations and reports when the search limit may have left results incomplete.
- **F5** opens **Level Mods**. Check the spelling rules shown for your current level and set any threshold with **← / →** or the **[-] / [+]** buttons. **↑ / ↓** moves between rules, **Space** toggles the check, **Enter / F5** applies changes, and **Esc** cancels. Both word search and every word in a split follow the applied rules.
- When the window is too short for both panes, use **F6** or the **Show details / Show results** button to switch panes. If letters are clipped (`‹` or `›`), use **← / →** to inspect the active field without editing it.
- In a terminal with mouse support, click a field to focus it, or click view tabs, types, or result rows. The wheel moves the selection and updates details over the list; over the details pane, it scrolls the text. Mouse clicks and wheel movement never spend tiles.
- **PgUp / PgDn** pages through results. **Shift+↑ / Shift+↓** scrolls details. **Backspace** removes the last letter in the active field; **Ctrl+U** clears that field. Outside the Level Mods panel, **Esc** or **Ctrl+C** quits.

Each type has both a symbol and a color: **▲ Tower** (red), **◆ Harvester** (green), **▶ Action Mod** (blue), and **✦ Quality Mod** (magenta). Split results use the same symbols to show the type mix. Detail sections show game definitions and effects, and stack below the table when the window is narrow but tall enough. The confirmed result uses a high-contrast foreground for the entire row.

The previews use this light terminal palette: background `#FDF6E3`, foreground `#334155`, ANSI red `#A32329`, green `#426300`, blue `#165B97`, magenta `#8F2864`, and bright black `#536771`. If your terminal renders bold text with bright ANSI colors, use the same values for the bright variants of those four type colors. The app does not change your terminal theme.

## Game data

The tool reads the installed game's `units.json`, `definitions.json`, and `blacklist.txt` without copying or changing them. It does not read saves or require a network connection. Each spelling uses the game's chosen definition and type. Steam build `27074931` provided 195,358 words after the blacklist was applied; your installed build may differ. Difficulty affects which mods can appear, but levels of the same difficulty can have different mods. Level Mods is a manual filter for spelling rules (length, base letter points, required letters, repetition, and vowel/consonant endpoints). It does not check your loadout, existing buildings or mods, placement, or other live game state. With no rules selected, the original catalog lookup is unchanged; `--query` and `--split` also use the unfiltered catalog.

Effects use the game's English names, such as `Crit`, `Shred`, and `Heal Aura`. The numbers are raw base values from the game data, not computed probabilities, damage, or in-game stats after tile upgrades, stacking, or relics.
