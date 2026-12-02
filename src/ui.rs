use std::io;

use anyhow::Result;
use ratatui::{
    DefaultTerminal, Frame,
    crossterm::{
        event::{
            self, DisableBracketedPaste, EnableBracketedPaste, Event, KeyCode, KeyEventKind,
            KeyModifiers,
        },
        execute,
    },
    layout::{Constraint, Layout},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Cell, HighlightSpacing, Paragraph, Row, Table, TableState, Wrap},
};

use crate::{
    catalog::{Catalog, Entry, Initials, Kind, Rack},
    split::{SplitOrder, Splits},
};

pub fn start(catalog: &Catalog) -> Result<()> {
    let mut terminal = ratatui::try_init()?;
    let result = (|| -> Result<()> {
        execute!(io::stdout(), EnableBracketedPaste)?;
        run(&mut terminal, App::new(catalog))
    })();
    let disable_paste = execute!(io::stdout(), DisableBracketedPaste);
    let restore = ratatui::try_restore();
    result?;
    disable_paste?;
    restore?;
    Ok(())
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum View {
    Words,
    Splits,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum InputFocus {
    Rack,
    Initials,
}

struct App<'a> {
    catalog: &'a Catalog,
    rack: Rack,
    initials: Initials,
    focus: InputFocus,
    view: View,
    matches: Vec<&'a Entry>,
    splits: Splits<'a>,
    split_order: SplitOrder,
    group: usize,
    table: TableState,
    detail_scroll: usize,
    detail_max: usize,
    page_size: usize,
    message: Option<String>,
}

impl<'a> App<'a> {
    fn new(catalog: &'a Catalog) -> Self {
        Self {
            catalog,
            rack: Rack::default(),
            initials: Initials::default(),
            focus: InputFocus::Rack,
            view: View::Words,
            matches: Vec::new(),
            splits: Splits::default(),
            split_order: SplitOrder::default(),
            group: 0,
            table: TableState::default(),
            detail_scroll: 0,
            detail_max: 0,
            page_size: 1,
            message: None,
        }
    }

    fn input_text(&self) -> &str {
        match self.focus {
            InputFocus::Rack => self.rack.letters(),
            InputFocus::Initials => self.initials.letters(),
        }
    }

    fn toggle_focus(&mut self) {
        self.focus = match self.focus {
            InputFocus::Rack => InputFocus::Initials,
            InputFocus::Initials => InputFocus::Rack,
        };
        self.message = None;
    }

    fn set_input(&mut self, text: &str) {
        let changed = match self.focus {
            InputFocus::Rack => Rack::parse(text).map(|rack| {
                if self.rack.letters() == rack.letters() {
                    return false;
                }
                self.matches = self.catalog.search(&rack);
                self.rack = rack;
                true
            }),
            InputFocus::Initials => Initials::parse(text).map(|initials| {
                let changed = self.initials.mask() != initials.mask();
                self.initials = initials;
                changed
            }),
        };
        self.message = match changed {
            Ok(changed) => {
                if changed {
                    self.refresh();
                }
                None
            }
            Err(error) => Some(error.to_string()),
        };
    }

    fn toggle_view(&mut self) {
        self.view = if self.view == View::Words {
            View::Splits
        } else {
            View::Words
        };
        self.refresh();
    }

    fn toggle_split_order(&mut self) {
        if self.view == View::Splits {
            self.split_order = match self.split_order {
                SplitOrder::FewestFirst => SplitOrder::MostFirst,
                SplitOrder::MostFirst => SplitOrder::FewestFirst,
            };
            self.refresh();
        }
    }

    fn refresh(&mut self) {
        self.splits = if self.view == View::Splits {
            Splits::search(&self.rack, &self.matches, self.split_order, &self.initials)
        } else {
            Splits::default()
        };
        self.reset_selection();
    }

    fn cycle_group(&mut self, backwards: bool) {
        if self.view != View::Words {
            return;
        }
        let groups = Kind::ALL.len() + 1;
        let step = if backwards { groups - 1 } else { 1 };
        self.group = (self.group + step) % groups;
        self.reset_selection();
    }

    fn group_kind(&self) -> Option<Kind> {
        self.group.checked_sub(1).map(|i| Kind::ALL[i])
    }

    fn initial_matches(&self) -> impl Iterator<Item = &'a Entry> + '_ {
        self.matches
            .iter()
            .copied()
            .filter(|entry| self.initials.matches(entry))
    }

    fn visible_words(&self) -> impl Iterator<Item = &'a Entry> + '_ {
        let filter = self.group_kind();
        self.initial_matches()
            .filter(move |entry| filter.is_none_or(|kind| entry.kind() == kind))
    }

    fn result_count(&self) -> usize {
        match self.view {
            View::Words => self.visible_words().count(),
            View::Splits => self.splits.groups.len(),
        }
    }

    fn reset_selection(&mut self) {
        self.table = TableState::default().with_selected((self.result_count() != 0).then_some(0));
        self.detail_scroll = 0;
    }

    fn move_selection(&mut self, delta: isize) {
        let Some(current) = self.table.selected() else {
            return;
        };
        let next = current
            .saturating_add_signed(delta)
            .min(self.result_count().saturating_sub(1));
        if next != current {
            self.table.select(Some(next));
            self.detail_scroll = 0;
        }
    }
}

fn run(terminal: &mut DefaultTerminal, mut app: App<'_>) -> Result<()> {
    loop {
        terminal.draw(|frame| draw(frame, &mut app))?;
        match event::read()? {
            Event::Paste(text) => app.set_input(&format!("{}{text}", app.input_text())),
            Event::Key(key) if key.kind != KeyEventKind::Release => {
                let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
                let alt = key.modifiers.contains(KeyModifiers::ALT);
                let shift = key.modifiers.contains(KeyModifiers::SHIFT);
                match key.code {
                    KeyCode::Esc => break,
                    KeyCode::F(2) => app.toggle_view(),
                    KeyCode::F(3) => app.toggle_split_order(),
                    KeyCode::F(4) => app.toggle_focus(),
                    KeyCode::Char('c' | 'C') if ctrl => break,
                    KeyCode::Char('u' | 'U') if ctrl => app.set_input(""),
                    KeyCode::Char(ch) if !ctrl && !alt => {
                        app.set_input(&format!("{}{ch}", app.input_text()))
                    }
                    KeyCode::Backspace => {
                        let mut letters = app.input_text().to_owned();
                        letters.pop();
                        app.set_input(&letters);
                    }
                    KeyCode::Tab | KeyCode::BackTab => {
                        app.cycle_group(shift || key.code == KeyCode::BackTab)
                    }
                    KeyCode::Down if shift => {
                        app.detail_scroll = (app.detail_scroll + 1).min(app.detail_max)
                    }
                    KeyCode::Up if shift => app.detail_scroll = app.detail_scroll.saturating_sub(1),
                    KeyCode::Down => app.move_selection(1),
                    KeyCode::Up => app.move_selection(-1),
                    KeyCode::PageDown => app.move_selection(app.page_size as isize),
                    KeyCode::PageUp => app.move_selection(-(app.page_size as isize)),
                    _ => {}
                }
            }
            _ => {}
        }
    }
    Ok(())
}

// Two borders, a two-cell selection marker, and two two-cell column gaps.
const TABLE_CHROME: u16 = 8;
const DETAIL_MIN: u16 = 36;
const DETAIL_MAX: u16 = 86;
const EFFECT_WIDTH: u16 = 33;
const KIND_WIDTH: u16 = 8;
const WORD_COUNT_WIDTH: u16 = 4;
const KIND_COUNT_WIDTH: u16 = 16;

fn draw(frame: &mut Frame, app: &mut App<'_>) {
    let (primary_width, table_width) = match app.view {
        View::Words => {
            let width = app
                .visible_words()
                .map(|entry| entry.word().len())
                .max()
                .unwrap_or(0)
                .clamp(6, 18) as u16;
            (width, width + EFFECT_WIDTH + KIND_WIDTH + TABLE_CHROME)
        }
        View::Splits => {
            let separators = app
                .splits
                .groups
                .iter()
                .map(Vec::len)
                .max()
                .unwrap_or(0)
                .saturating_sub(1);
            let width = (app.rack.letters().len() + separators * 3).clamp(28, 44) as u16;
            (
                width,
                width + WORD_COUNT_WIDTH + KIND_COUNT_WIDTH + TABLE_CHROME,
            )
        }
    };
    let mut area = frame.area();
    area.width = area.width.min(table_width + 1 + DETAIL_MAX);
    let [input, controls, content, footer] = Layout::vertical([
        Constraint::Length(3),
        Constraint::Length(3),
        Constraint::Min(0),
        Constraint::Length(3),
    ])
    .areas(area);
    let (mut left, right) = if content.width >= table_width + 1 + DETAIL_MIN {
        let [left, _, right] = Layout::horizontal([
            Constraint::Length(table_width),
            Constraint::Length(1),
            Constraint::Min(0),
        ])
        .areas(content);
        (left, right)
    } else {
        let [left, right] =
            Layout::vertical([Constraint::Percentage(52), Constraint::Percentage(48)])
                .areas(content);
        (left, right)
    };
    left.width = left.width.min(table_width);

    let rack = app.rack.letters();
    let initials_width = (input.width / 3).clamp(18, 32).min(input.width / 2);
    let [rack_area, _, initials_area] = Layout::horizontal([
        Constraint::Min(0),
        Constraint::Length(1),
        Constraint::Length(initials_width),
    ])
    .areas(input);
    for (area, field, title, text, hint) in [
        (
            rack_area,
            InputFocus::Rack,
            " Towers of Babble · 牌面 ",
            rack,
            "输入或粘贴字母",
        ),
        (
            initials_area,
            InputFocus::Initials,
            " 首字母 · F4 ",
            app.initials.letters(),
            "不限（例如 TH）",
        ),
    ] {
        let text = if text.is_empty() {
            Span::raw(hint)
        } else {
            let end = usize::from(area.width.saturating_sub(2));
            Span::styled(
                &text[text.len().saturating_sub(end)..],
                Style::new().add_modifier(Modifier::BOLD),
            )
        };
        let outline = section(title).title_style(if app.focus == field {
            Style::new().add_modifier(Modifier::REVERSED | Modifier::BOLD)
        } else {
            Style::default()
        });
        frame.render_widget(Paragraph::new(Line::from(text)).block(outline), area);
    }

    frame.render_widget(
        Paragraph::new(vec![
            Line::from(vec![
                active(" 单词速查 ", app.view == View::Words),
                Span::raw(" │ "),
                active(" 全牌拆分 ", app.view == View::Splits),
                Span::raw("  F2 切换"),
            ]),
            categories(app),
        ])
        .wrap(Wrap { trim: true }),
        controls,
    );

    let width = usize::from(right.width.saturating_sub(2)).max(1);
    let (table, detail_title, lines) = match app.view {
        View::Words => (
            word_table(app, primary_width),
            " 单词详情 ",
            word_details(app, width),
        ),
        View::Splits => (split_table(app), " 拆分详情 ", split_details(app, width)),
    };
    app.page_size = usize::from(left.height.saturating_sub(3)).max(1);
    frame.render_stateful_widget(table, left, &mut app.table);
    app.detail_max = lines
        .len()
        .saturating_sub(usize::from(right.height.saturating_sub(2)));
    app.detail_scroll = app.detail_scroll.min(app.detail_max);
    frame.render_widget(
        Paragraph::new(
            lines
                .into_iter()
                .skip(app.detail_scroll)
                .collect::<Vec<_>>(),
        )
        .block(section(detail_title)),
        right,
    );

    let status = if let Some(message) = &app.message {
        Line::styled(
            message,
            Style::new().fg(Color::Red).add_modifier(Modifier::BOLD),
        )
    } else if let Some(notice) = app.splits.end.notice() {
        Line::styled(
            notice,
            Style::new().fg(Color::Magenta).add_modifier(Modifier::BOLD),
        )
    } else {
        Line::raw(format!(
            "游戏词库：{} 词 · 牌面：{} 张",
            app.catalog.len(),
            rack.len()
        ))
    };
    let guide = if app.view == View::Words {
        "Tab/Shift+Tab 分类 · ↑↓ 选词 · PgUp/PgDn 翻页"
    } else {
        "↑↓ 选组合 · PgUp/PgDn 翻页 · F3 切换词数排序"
    };
    frame.render_widget(
        Paragraph::new(vec![
            status,
            Line::raw(guide),
            Line::raw("Shift+↑↓ 滚详情 · F4 切换输入 · Ctrl+U 清空当前框 · Esc 退出"),
        ]),
        footer,
    );
}

fn categories(app: &App<'_>) -> Line<'static> {
    let mut spans = vec![match app.view {
        View::Words => active(
            format!(" 全部 {} ", app.initial_matches().count()),
            app.group == 0,
        ),
        View::Splits => Span::styled(
            format!(" {} 组 · 用完全部字母 ", app.splits.groups.len()),
            Style::new().add_modifier(Modifier::BOLD),
        ),
    }];
    for (i, kind) in Kind::ALL.into_iter().enumerate() {
        let (label, selected) = match app.view {
            View::Words => (
                format!(
                    " {} {} ",
                    kind.label(),
                    app.initial_matches().filter(|e| e.kind() == kind).count()
                ),
                app.group == i + 1,
            ),
            View::Splits => (format!(" {} ", kind.label()), false),
        };
        spans.push(Span::styled(
            label,
            if selected {
                kind_style(kind).add_modifier(Modifier::REVERSED)
            } else {
                kind_style(kind)
            },
        ));
    }
    Line::from(spans)
}

fn word_table(app: &App<'_>, width: u16) -> Table<'static> {
    let mut rows: Vec<_> = app
        .visible_words()
        .map(|entry| {
            Row::new([
                Cell::from(entry.word().to_ascii_uppercase())
                    .style(Style::new().add_modifier(Modifier::BOLD)),
                Cell::from(entry.summary()),
                Cell::from(entry.kind().label()).style(kind_style(entry.kind())),
            ])
        })
        .collect();
    if rows.is_empty() && !app.rack.letters().is_empty() {
        rows.push(Row::new(["", "当前筛选无匹配词", ""]));
    }
    table(
        rows,
        [
            Constraint::Length(width),
            Constraint::Min(0),
            Constraint::Length(KIND_WIDTH),
        ],
        ["单词", "效果", "类型"],
        " 候选词 ",
    )
}

fn split_table(app: &App<'_>) -> Table<'static> {
    let mut rows: Vec<_> = app
        .splits
        .groups
        .iter()
        .map(|group| {
            let mut words = Vec::new();
            for entry in group {
                if !words.is_empty() {
                    words.push(Span::raw(" + "));
                }
                words.push(Span::styled(
                    entry.word().to_ascii_uppercase(),
                    kind_style(entry.kind()),
                ));
            }
            Row::new([
                Cell::from(Line::from(words)),
                Cell::from(group.len().to_string()),
                Cell::from(type_tags(group)),
            ])
        })
        .collect();
    if rows.is_empty() && !app.rack.letters().is_empty() {
        let message = if app.splits.end.notice().is_some() {
            "暂未找到，搜索未完成"
        } else if !app.initials.letters().is_empty() {
            "没有符合筛选的全牌拆分"
        } else {
            "没有用完全部字母的多词拆分"
        };
        rows.push(Row::new([message, "", ""]));
    }
    table(
        rows,
        [
            Constraint::Min(0),
            Constraint::Length(WORD_COUNT_WIDTH),
            Constraint::Length(KIND_COUNT_WIDTH),
        ],
        ["拆分组合", "词数", "类型数"],
        match app.split_order {
            SplitOrder::FewestFirst => " 全牌组合 · 词数少优先 ",
            SplitOrder::MostFirst => " 全牌组合 · 词数多优先 ",
        },
    )
}

fn word_details(app: &App<'_>, width: usize) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    let Some(entry) = app
        .table
        .selected()
        .and_then(|i| app.visible_words().nth(i))
    else {
        append_wrapped(&mut lines, "使用 ↑/↓ 选词查看游戏数据。", width);
        return lines;
    };
    append_heading(&mut lines, word_heading(entry), width);
    append_wrapped(&mut lines, &entry.definition_line(), width);

    let effects = entry.effect_lines();
    if !effects.is_empty() {
        let title = match entry.kind() {
            Kind::Tower => "特殊效果",
            Kind::Harvester => "采集与效果",
            Kind::ModifierAction | Kind::ModifierQuality => "模组效果",
        };
        append_heading(&mut lines, Span::raw(title), width);
        for effect in effects {
            append_wrapped(&mut lines, &effect, width);
        }
    }
    append_heading(&mut lines, Span::raw("基础属性"), width);
    for stat in entry.base_lines() {
        append_wrapped(&mut lines, &stat, width);
    }
    lines
}

fn split_details(app: &App<'_>, width: usize) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    let Some(group) = app.table.selected().and_then(|i| app.splits.groups.get(i)) else {
        append_wrapped(
            &mut lines,
            "每组至少两个不同的游戏词，每张牌只用一次。",
            width,
        );
        return lines;
    };
    append_heading(&mut lines, Span::raw("组合总览"), width);
    append_wrapped(
        &mut lines,
        &format!(
            "{} 张牌 · {} 个词 · 剩余 0",
            app.rack.letters().len(),
            group.len()
        ),
        width,
    );
    let mut composition = type_tags(group);
    composition.spans.insert(0, Span::raw("类型  "));
    lines.push(composition);

    for entry in group {
        append_heading(&mut lines, word_heading(entry), width);
        let effect = entry.summary();
        if !effect.is_empty() {
            append_wrapped(&mut lines, &format!("效果  {effect}"), width);
        }
        append_wrapped(&mut lines, &entry.definition_line(), width);
    }
    lines
}

fn word_heading(entry: &Entry) -> Span<'static> {
    Span::styled(
        format!(
            "{} · {}",
            entry.word().to_ascii_uppercase(),
            entry.kind().label()
        ),
        kind_style(entry.kind()),
    )
}

fn append_heading(lines: &mut Vec<Line<'static>>, title: Span<'static>, width: usize) {
    if !lines.is_empty() {
        lines.push(Line::default());
    }
    let rule_width = width.saturating_sub(title.width() + 1);
    let mut heading = Line::from(title);
    if rule_width != 0 {
        heading.spans.push(Span::raw(" "));
        heading.spans.push(Span::styled(
            "─".repeat(rule_width),
            Style::new().fg(Color::DarkGray),
        ));
    }
    lines.push(heading);
}

fn append_wrapped(lines: &mut Vec<Line<'static>>, text: &str, width: usize) {
    lines.extend(
        textwrap::wrap(text, width)
            .into_iter()
            .map(|line| Line::raw(line.into_owned())),
    );
}

fn type_tags(group: &[&Entry]) -> Line<'static> {
    let tags = Kind::ALL.into_iter().filter_map(|kind| {
        let count = group.iter().filter(|entry| entry.kind() == kind).count();
        (count != 0)
            .then(|| Span::styled(format!("{}{count} ", short_kind(kind)), kind_style(kind)))
    });
    Line::from(tags.collect::<Vec<_>>())
}

fn section(title: &'static str) -> Block<'static> {
    Block::bordered()
        .border_style(Style::new().fg(Color::DarkGray))
        .title(title)
}

fn table<const N: usize>(
    rows: Vec<Row<'static>>,
    widths: [Constraint; N],
    headings: [&'static str; N],
    title: &'static str,
) -> Table<'static> {
    Table::new(rows, widths)
        .header(Row::new(headings).style(Style::new().add_modifier(Modifier::BOLD)))
        .block(section(title))
        .column_spacing(2)
        .highlight_spacing(HighlightSpacing::Always)
        .highlight_symbol(Span::styled(
            "▸ ",
            Style::new().add_modifier(Modifier::BOLD),
        ))
}

fn kind_style(kind: Kind) -> Style {
    // Keep semantic colors at normal intensity: some themes map bold ANSI colors to different hues.
    Style::new().fg(match kind {
        Kind::Tower => Color::Red,
        Kind::Harvester => Color::Green,
        Kind::ModifierAction => Color::Blue,
        Kind::ModifierQuality => Color::Magenta,
    })
}

fn short_kind(kind: Kind) -> &'static str {
    match kind {
        Kind::Tower => "塔",
        Kind::Harvester => "采",
        Kind::ModifierAction => "动",
        Kind::ModifierQuality => "特",
    }
}

fn active(label: impl Into<String>, active: bool) -> Span<'static> {
    Span::styled(
        label.into(),
        if active {
            Style::new().add_modifier(Modifier::REVERSED | Modifier::BOLD)
        } else {
            Style::default()
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::{Terminal, backend::TestBackend};

    #[test]
    fn selected_combination_and_its_detail_keep_the_base_type_palette() {
        let catalog = crate::catalog::tests::fixture();
        let mut app = App::new(&catalog);
        app.set_input("TINTNET");
        app.toggle_view();
        let selected = app
            .splits
            .groups
            .iter()
            .position(|group| group.iter().map(|entry| entry.word()).eq(["tint", "net"]))
            .expect("fixture should allow TINT + NET");
        app.table.select(Some(selected));

        let mut terminal = Terminal::new(TestBackend::new(120, 30)).unwrap();
        terminal.draw(|frame| draw(frame, &mut app)).unwrap();
        let buffer = terminal.backend().buffer();
        let mut net_labels = 0;
        let mut selected_marker = false;
        for y in 6..buffer.area.height {
            selected_marker |= (0..buffer.area.width).any(|x| buffer[(x, y)].symbol() == "▸");
            for x in 0..buffer.area.width - 2 {
                if [
                    buffer[(x, y)].symbol(),
                    buffer[(x + 1, y)].symbol(),
                    buffer[(x + 2, y)].symbol(),
                ] != ["N", "E", "T"]
                {
                    continue;
                }
                net_labels += 1;
                for offset in 0..3 {
                    let cell = &buffer[(x + offset, y)];
                    assert_eq!(cell.fg, Color::Green);
                    assert!(
                        !cell.modifier.contains(Modifier::BOLD),
                        "bold changes ANSI palette entries in some terminals"
                    );
                }
            }
        }
        assert!(net_labels >= 2, "show NET in both the list and detail");
        assert!(selected_marker);
    }
}
