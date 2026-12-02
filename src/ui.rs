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
    layout::{Constraint, Direction, Layout},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Cell, HighlightSpacing, Paragraph, Row, Table, TableState, Wrap},
};

use crate::{
    catalog::{Catalog, Entry, Kind, Rack},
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

struct App<'a> {
    catalog: &'a Catalog,
    rack: Rack,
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

    fn set_rack(&mut self, parsed: Result<Rack>) {
        match parsed {
            Ok(rack) => {
                self.message = None;
                if self.rack.letters() != rack.letters() {
                    self.matches = self.catalog.search(&rack);
                    self.rack = rack;
                    self.refresh();
                }
            }
            Err(error) => self.message = Some(error.to_string()),
        }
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
            Splits::search(&self.rack, &self.matches, self.split_order)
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

    fn visible_words(&self) -> impl Iterator<Item = &'a Entry> + '_ {
        let filter = self.group_kind();
        self.matches
            .iter()
            .copied()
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
            Event::Paste(text) => {
                app.set_rack(Rack::parse(&format!("{}{text}", app.rack.letters())))
            }
            Event::Key(key) if key.kind != KeyEventKind::Release => {
                let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
                let alt = key.modifiers.contains(KeyModifiers::ALT);
                let shift = key.modifiers.contains(KeyModifiers::SHIFT);
                match key.code {
                    KeyCode::Esc => break,
                    KeyCode::F(2) => app.toggle_view(),
                    KeyCode::F(3) => app.toggle_split_order(),
                    KeyCode::Char('c' | 'C') if ctrl => break,
                    KeyCode::Char('u' | 'U') if ctrl => app.set_rack(Ok(Rack::default())),
                    KeyCode::Char(ch) if !ctrl && !alt => {
                        app.set_rack(Rack::parse(&format!("{}{ch}", app.rack.letters())))
                    }
                    KeyCode::Backspace => {
                        let letters = app.rack.letters();
                        app.set_rack(Rack::parse(&letters[..letters.len().saturating_sub(1)]));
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

fn draw(frame: &mut Frame, app: &mut App<'_>) {
    let [input, controls, content, footer] = Layout::vertical([
        Constraint::Length(3),
        Constraint::Length(3),
        Constraint::Min(0),
        Constraint::Length(3),
    ])
    .areas(frame.area());
    let [left, right] = Layout::new(
        if content.width >= 88 {
            Direction::Horizontal
        } else {
            Direction::Vertical
        },
        [Constraint::Percentage(56), Constraint::Percentage(44)],
    )
    .areas(content);

    let rack = app.rack.letters();
    let visible_rack = &rack[rack
        .len()
        .saturating_sub(input.width.saturating_sub(4) as usize)..];
    let input_text = if rack.is_empty() {
        Span::raw("输入 A–Z 或粘贴字母串")
    } else {
        Span::styled(visible_rack, Style::new().add_modifier(Modifier::BOLD))
    };
    frame.render_widget(
        Paragraph::new(Line::from(input_text))
            .block(Block::bordered().title(" Towers of Babble · 字母速查 ")),
        input,
    );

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

    let selected = app.table.selected();
    let (table, detail_title, details) = match app.view {
        View::Words => {
            let detail = selected
                .and_then(|i| app.visible_words().nth(i))
                .map_or_else(
                    || vec![("使用 ↑/↓ 选词查看游戏数据。".into(), Style::default())],
                    |entry| {
                        entry
                            .details()
                            .split('\n')
                            .enumerate()
                            .map(|(i, line)| {
                                (
                                    line.to_owned(),
                                    if i == 0 {
                                        kind_style(entry.kind()).add_modifier(Modifier::BOLD)
                                    } else {
                                        Style::default()
                                    },
                                )
                            })
                            .collect()
                    },
                );
            (word_table(app), " 游戏数据 · 基础值 ", detail)
        }
        View::Splits => (split_table(app), " 拆分详情 ", split_details(app)),
    };
    app.page_size = usize::from(left.height.saturating_sub(3)).max(1);
    frame.render_stateful_widget(table, left, &mut app.table);

    let width = usize::from(right.width.saturating_sub(2)).max(1);
    let mut lines = Vec::new();
    for (text, style) in details {
        lines.extend(
            textwrap::wrap(&text, width)
                .into_iter()
                .map(|line| Line::styled(line.into_owned(), style)),
        );
    }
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
        .block(Block::bordered().title(detail_title)),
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
            Line::raw("Shift+↑↓ 滚详情 · Ctrl+U 清空 · Esc 退出"),
        ]),
        footer,
    );
}

fn categories(app: &App<'_>) -> Line<'static> {
    let mut spans = vec![match app.view {
        View::Words => active(format!(" 全部 {} ", app.matches.len()), app.group == 0),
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
                    app.matches.iter().filter(|e| e.kind() == kind).count()
                ),
                app.group == i + 1,
            ),
            View::Splits => (format!(" {} ", kind.label()), false),
        };
        spans.push(Span::styled(
            label,
            if selected {
                kind_style(kind).add_modifier(Modifier::REVERSED | Modifier::BOLD)
            } else {
                kind_style(kind)
            },
        ));
    }
    Line::from(spans)
}

fn word_table(app: &App<'_>) -> Table<'static> {
    let width = app
        .visible_words()
        .map(|entry| entry.word().len() as u16)
        .max()
        .unwrap_or(0)
        .max(6);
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
        rows.push(Row::new(["", "此分类无匹配词", ""]));
    }
    table(
        rows,
        [
            Constraint::Length(width),
            Constraint::Min(0),
            Constraint::Length(8),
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
            let counts = kind_counts(group);
            let tags = Kind::ALL
                .into_iter()
                .zip(counts)
                .filter(|(_, count)| *count != 0)
                .map(|(kind, count)| {
                    Span::styled(format!("{}{count} ", short_kind(kind)), kind_style(kind))
                })
                .collect::<Vec<_>>();
            Row::new([Cell::from(Line::from(words)), Cell::from(Line::from(tags))])
        })
        .collect();
    if rows.is_empty() && !app.rack.letters().is_empty() {
        let message = if app.splits.end.notice().is_some() {
            "暂未找到，搜索未完成"
        } else {
            "没有用完全部字母的多词拆分"
        };
        rows.push(Row::new([message, ""]));
    }
    table(
        rows,
        [Constraint::Min(0), Constraint::Length(16)],
        ["拆分组合", "类型数"],
        match app.split_order {
            SplitOrder::FewestFirst => " 全牌组合 · 词数少优先 ",
            SplitOrder::MostFirst => " 全牌组合 · 词数多优先 ",
        },
    )
}

fn split_details(app: &App<'_>) -> Vec<(String, Style)> {
    let Some(group) = app.table.selected().and_then(|i| app.splits.groups.get(i)) else {
        return vec![(
            "每组至少两个不同的游戏词，每张牌只用一次。".into(),
            Style::default(),
        )];
    };
    let counts = kind_counts(group);
    let mut details = vec![(
        format!(
            "{} 张牌 · {} 个词 · 剩余 0",
            app.rack.letters().len(),
            group.len()
        ),
        Style::new().add_modifier(Modifier::BOLD),
    )];
    details.extend(
        Kind::ALL
            .into_iter()
            .zip(counts)
            .filter(|(_, count)| *count != 0)
            .map(|(kind, count)| (format!("{} × {count}", kind.label()), kind_style(kind))),
    );
    details.push((String::new(), Style::default()));
    for entry in group {
        details.push((
            format!(
                "{} · {}",
                entry.word().to_ascii_uppercase(),
                entry.kind().label()
            ),
            kind_style(entry.kind()).add_modifier(Modifier::BOLD),
        ));
        details.push((entry.summary(), Style::default()));
        details.push((entry.definition_line(), Style::default()));
        details.push((String::new(), Style::default()));
    }
    details
}

fn kind_counts(group: &[&Entry]) -> [usize; 4] {
    Kind::ALL.map(|kind| group.iter().filter(|entry| entry.kind() == kind).count())
}

fn table<const N: usize>(
    rows: Vec<Row<'static>>,
    widths: [Constraint; N],
    headings: [&'static str; N],
    title: &'static str,
) -> Table<'static> {
    Table::new(rows, widths)
        .header(
            Row::new(headings)
                .style(Style::new().add_modifier(Modifier::BOLD | Modifier::UNDERLINED)),
        )
        .block(Block::bordered().title(title))
        .column_spacing(2)
        .highlight_spacing(HighlightSpacing::Always)
        .highlight_symbol(Span::styled(
            "▸ ",
            Style::new().add_modifier(Modifier::BOLD),
        ))
        .row_highlight_style(Style::new().add_modifier(Modifier::BOLD | Modifier::UNDERLINED))
}

fn kind_style(kind: Kind) -> Style {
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
