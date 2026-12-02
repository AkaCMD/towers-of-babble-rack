use std::io;

use anyhow::Result;
use ratatui::{
    DefaultTerminal, Frame,
    crossterm::{
        event::{
            self, DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste,
            EnableMouseCapture, Event, KeyCode, KeyEventKind, KeyModifiers, MouseButton,
            MouseEvent, MouseEventKind,
        },
        execute,
    },
    layout::{Constraint, Layout, Position, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Cell, HighlightSpacing, Paragraph, Row, Table, TableState, Wrap},
};

use crate::{
    catalog::{Catalog, Entry, Initials, Kind, Rack},
    level_mods::{LevelMods, Rule},
    split::{SplitOrder, Splits},
};

pub fn start(catalog: &Catalog) -> Result<()> {
    let mut terminal = ratatui::try_init()?;
    let result = (|| -> Result<()> {
        execute!(io::stdout(), EnableBracketedPaste, EnableMouseCapture)?;
        run(&mut terminal, App::new(catalog))
    })();
    let disable_mouse = execute!(io::stdout(), DisableMouseCapture);
    let disable_paste = execute!(io::stdout(), DisableBracketedPaste);
    let restore = ratatui::try_restore();
    result?;
    disable_mouse?;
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

enum Notice {
    Error(String),
    Info(String),
}

#[derive(Clone, Copy)]
enum Click {
    Focus(InputFocus),
    View(View),
    Group(usize),
    Sort,
    OpenMods,
    CloseMods,
    ClearMods,
    SelectRule(usize),
    ToggleRule(usize),
    AdjustRule(usize, isize),
}

#[derive(Default)]
struct HitAreas {
    buttons: Vec<(Rect, Click)>,
    rows: Rect,
    details: Rect,
}

impl HitAreas {
    fn button(&mut self, area: Rect, click: Click) {
        if !area.is_empty() {
            self.buttons.push((area, click));
        }
    }
}

#[derive(Default)]
struct ModsPanel {
    draft: LevelMods,
    selected: usize,
    offset: usize,
}

struct App<'a> {
    catalog: &'a Catalog,
    rack: Rack,
    initials: Initials,
    focus: InputFocus,
    view: View,
    matches: Vec<&'a Entry>,
    level_mods: LevelMods,
    mods_panel: Option<ModsPanel>,
    hits: HitAreas,
    splits: Splits<'a>,
    short_words_first: bool,
    split_order: SplitOrder,
    group: usize,
    table: TableState,
    selection_confirmed: bool,
    detail_scroll: usize,
    detail_max: usize,
    page_size: usize,
    message: Option<Notice>,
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
            level_mods: LevelMods::default(),
            mods_panel: None,
            hits: HitAreas::default(),
            splits: Splits::default(),
            short_words_first: false,
            split_order: SplitOrder::default(),
            group: 0,
            table: TableState::default(),
            selection_confirmed: false,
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
        self.focus_input(match self.focus {
            InputFocus::Rack => InputFocus::Initials,
            InputFocus::Initials => InputFocus::Rack,
        });
    }

    fn focus_input(&mut self, focus: InputFocus) {
        if self.focus != focus {
            self.focus = focus;
            self.message = None;
        }
    }

    fn set_input(&mut self, text: &str) {
        let changed = match self.focus {
            InputFocus::Rack => Rack::parse(text).map(|rack| self.replace_rack(rack)),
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
            Err(error) => Some(Notice::Error(error.to_string())),
        };
    }

    fn replace_rack(&mut self, rack: Rack) -> bool {
        if self.rack.letters() == rack.letters() {
            return false;
        }
        self.rack = rack;
        self.search_rack();
        true
    }

    fn search_rack(&mut self) {
        self.matches = self.catalog.search(&self.rack);
        self.matches.retain(|entry| self.level_mods.matches(entry));
        if self.short_words_first {
            self.sort_word_matches();
        }
    }

    fn sort_word_matches(&mut self) {
        self.matches.sort_by(|a, b| {
            let length = a.word().len().cmp(&b.word().len());
            a.kind().cmp(&b.kind()).then(if self.short_words_first {
                length
            } else {
                length.reverse()
            })
        });
    }

    fn open_mods(&mut self) {
        self.mods_panel = Some(ModsPanel {
            draft: self.level_mods.clone(),
            ..ModsPanel::default()
        });
    }

    fn apply_mods(&mut self) {
        if let Some(panel) = self.mods_panel.take()
            && self.level_mods != panel.draft
        {
            self.level_mods = panel.draft;
            self.search_rack();
            self.refresh();
            self.message = None;
        }
    }

    fn consume_selected(&mut self) {
        if self.view != View::Words || !self.selection_confirmed {
            return;
        }
        let Some(entry) = self.selected_word() else {
            return;
        };
        let Some(remaining) = self.rack.consume(entry) else {
            return;
        };
        self.replace_rack(remaining);
        self.refresh();
        self.message = Some(Notice::Info(format!(
            "Consumed {} · Tiles left: {}",
            entry.word().to_ascii_uppercase(),
            self.rack.letters().len()
        )));
    }

    fn toggle_view(&mut self) {
        self.set_view(if self.view == View::Words {
            View::Splits
        } else {
            View::Words
        });
    }

    fn set_view(&mut self, view: View) {
        if self.view != view {
            self.view = view;
            self.message = None;
            self.refresh();
        }
    }

    fn toggle_sort(&mut self) {
        match self.view {
            View::Words => {
                self.short_words_first = !self.short_words_first;
                self.sort_word_matches();
                self.reset_selection();
            }
            View::Splits => {
                self.split_order = match self.split_order {
                    SplitOrder::FewestFirst => SplitOrder::MostFirst,
                    SplitOrder::MostFirst => SplitOrder::FewestFirst,
                };
                self.refresh();
            }
        }
    }

    fn sort_label(&self) -> &'static str {
        match self.view {
            View::Words if self.short_words_first => "Shortest",
            View::Words => "Longest",
            View::Splits if self.split_order == SplitOrder::MostFirst => "Most",
            View::Splits => "Fewest",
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
        self.set_group((self.group + step) % groups);
    }

    fn set_group(&mut self, group: usize) {
        if self.view == View::Words && self.group != group {
            self.group = group;
            self.reset_selection();
        }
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

    fn selected_word(&self) -> Option<&'a Entry> {
        self.table
            .selected()
            .and_then(|i| self.visible_words().nth(i))
    }

    fn result_count(&self) -> usize {
        match self.view {
            View::Words => self.visible_words().count(),
            View::Splits => self.splits.groups.len(),
        }
    }

    fn reset_selection(&mut self) {
        self.table = TableState::default().with_selected((self.result_count() != 0).then_some(0));
        // On some Windows terminals, pasted spaces arrive as ordinary keypresses.
        self.selection_confirmed = false;
        self.detail_scroll = 0;
    }

    fn move_selection(&mut self, delta: isize) {
        let Some(current) = self.table.selected() else {
            return;
        };
        self.select_result(
            current
                .saturating_add_signed(delta)
                .min(self.result_count() - 1),
        );
    }

    fn select_result(&mut self, index: usize) {
        if index < self.result_count() {
            self.selection_confirmed = true;
            if self.table.selected() != Some(index) {
                self.table.select(Some(index));
                self.detail_scroll = 0;
            }
        }
    }

    fn scroll_details(&mut self, delta: isize) {
        self.detail_scroll = self
            .detail_scroll
            .saturating_add_signed(delta)
            .min(self.detail_max);
    }

    fn click(&mut self, action: Click) {
        match action {
            Click::Focus(focus) => self.focus_input(focus),
            Click::View(view) => self.set_view(view),
            Click::Group(group) => self.set_group(group),
            Click::Sort => self.toggle_sort(),
            Click::OpenMods => self.open_mods(),
            Click::CloseMods => self.apply_mods(),
            Click::ClearMods => {
                if let Some(panel) = &mut self.mods_panel {
                    panel.draft = LevelMods::default();
                }
            }
            Click::SelectRule(i) | Click::ToggleRule(i) | Click::AdjustRule(i, _) => {
                if let Some(panel) = &mut self.mods_panel {
                    panel.selected = i;
                    match action {
                        Click::ToggleRule(_) => panel.draft.toggle(i),
                        Click::AdjustRule(_, delta) => panel.draft.adjust(i, delta),
                        _ => {}
                    }
                }
            }
        }
    }

    fn mouse(&mut self, event: MouseEvent) {
        let pos = Position::new(event.column, event.row);
        match event.kind {
            MouseEventKind::Down(MouseButton::Left) => {
                if let Some((_, action)) = self
                    .hits
                    .buttons
                    .iter()
                    .find(|(area, _)| area.contains(pos))
                {
                    self.click(*action);
                } else if self.hits.rows.contains(pos) {
                    let index = self.table.offset() + usize::from(pos.y - self.hits.rows.y);
                    self.select_result(index);
                }
            }
            MouseEventKind::ScrollUp | MouseEventKind::ScrollDown => {
                let step = if event.kind == MouseEventKind::ScrollUp {
                    -1
                } else {
                    1
                };
                if let Some(panel) = &mut self.mods_panel {
                    panel.move_selection(step);
                } else if self.hits.details.contains(pos) {
                    self.scroll_details(3 * step);
                } else if self.hits.rows.contains(pos) {
                    let selected = self.table.selected();
                    let confirmed = self.selection_confirmed;
                    self.move_selection(step);
                    self.selection_confirmed = confirmed && self.table.selected() == selected;
                }
            }
            _ => {}
        }
    }
}

impl ModsPanel {
    fn move_selection(&mut self, delta: isize) {
        self.selected = self
            .selected
            .saturating_add_signed(delta)
            .min(Rule::ALL.len() - 1);
    }

    fn key(&mut self, code: KeyCode) {
        match code {
            KeyCode::Up => self.move_selection(-1),
            KeyCode::Down => self.move_selection(1),
            KeyCode::Char(' ') => self.draft.toggle(self.selected),
            KeyCode::Left | KeyCode::Char('-') => self.draft.adjust(self.selected, -1),
            KeyCode::Right | KeyCode::Char('+') => self.draft.adjust(self.selected, 1),
            _ => {}
        }
    }
}

fn run(terminal: &mut DefaultTerminal, mut app: App<'_>) -> Result<()> {
    loop {
        terminal.draw(|frame| draw(frame, &mut app))?;
        match event::read()? {
            Event::Mouse(mouse) => app.mouse(mouse),
            Event::Paste(text) if app.mods_panel.is_none() => {
                app.set_input(&format!("{}{text}", app.input_text()));
            }
            Event::Key(key) if key.kind != KeyEventKind::Release => {
                let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
                let alt = key.modifiers.contains(KeyModifiers::ALT);
                let shift = key.modifiers.contains(KeyModifiers::SHIFT);
                if ctrl && matches!(key.code, KeyCode::Char('c' | 'C')) {
                    break;
                }
                if let Some(panel) = &mut app.mods_panel {
                    match key.code {
                        KeyCode::Enter | KeyCode::F(5) => app.apply_mods(),
                        KeyCode::Esc => app.mods_panel = None,
                        KeyCode::Char('u' | 'U') if ctrl => panel.draft = LevelMods::default(),
                        code if !ctrl && !alt => panel.key(code),
                        _ => {}
                    }
                    continue;
                }
                match key.code {
                    KeyCode::Esc => break,
                    KeyCode::F(2) => app.toggle_view(),
                    KeyCode::F(3) => app.toggle_sort(),
                    KeyCode::F(4) => app.toggle_focus(),
                    KeyCode::F(5) => app.open_mods(),
                    KeyCode::Char('u' | 'U') if ctrl => app.set_input(""),
                    KeyCode::Char(' ') if !ctrl && !alt => {
                        if key.kind == KeyEventKind::Press {
                            app.consume_selected();
                        }
                    }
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
                    KeyCode::Down if shift => app.scroll_details(1),
                    KeyCode::Up if shift => app.scroll_details(-1),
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
const KIND_WIDTH: u16 = 14;
const WORD_COUNT_WIDTH: u16 = 5;
const KIND_COUNT_WIDTH: u16 = 16;

fn draw(frame: &mut Frame, app: &mut App<'_>) {
    app.hits = HitAreas::default();
    if let Some(panel) = &mut app.mods_panel {
        draw_mods(frame, panel, &mut app.hits);
        return;
    }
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
    let [controls, content, footer, input] = Layout::vertical([
        Constraint::Length(3),
        Constraint::Min(0),
        Constraint::Length(3),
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
            " Towers of Babble · Rack ",
            rack,
            "Type or paste letters",
        ),
        (
            initials_area,
            InputFocus::Initials,
            " Initials · F4 ",
            app.initials.letters(),
            "Any (e.g. TH)",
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
        app.hits.button(area, Click::Focus(field));
    }

    let [tabs, types] =
        Layout::vertical([Constraint::Length(1), Constraint::Min(0)]).areas(controls);
    let tab_items = [
        (
            active(" Word search ", app.view == View::Words),
            Some(Click::View(View::Words)),
        ),
        (
            active(" Full-rack splits ", app.view == View::Splits),
            Some(Click::View(View::Splits)),
        ),
        (
            Span::styled(
                format!(" [F3 {}] ", app.sort_label()),
                Style::new().add_modifier(Modifier::BOLD),
            ),
            Some(Click::Sort),
        ),
        (
            active(
                format!(" Level Mods ({}), F5 ", app.level_mods.count()),
                app.level_mods.count() != 0,
            ),
            Some(Click::OpenMods),
        ),
    ];
    draw_buttons(frame, &mut app.hits, tabs, tab_items);
    let view = app.view;
    let type_items = categories(app)
        .spans
        .into_iter()
        .enumerate()
        .map(|(i, span)| (span, (view == View::Words).then_some(Click::Group(i))));
    draw_buttons(frame, &mut app.hits, types, type_items);

    let width = usize::from(right.width.saturating_sub(2)).max(1);
    let (table, detail_title, lines) = match app.view {
        View::Words => (
            word_table(app, primary_width),
            " Word details ",
            word_details(app, width),
        ),
        View::Splits => (
            split_table(app),
            " Split details ",
            split_details(app, width),
        ),
    };
    app.hits.rows = Rect::new(
        left.x.saturating_add(1),
        left.y.saturating_add(2),
        left.width.saturating_sub(2),
        left.height.saturating_sub(3),
    );
    app.hits.details = right;
    app.page_size = usize::from(app.hits.rows.height).max(1);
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
        match message {
            Notice::Error(text) => Line::styled(
                text,
                Style::new().fg(Color::Red).add_modifier(Modifier::BOLD),
            ),
            Notice::Info(text) => Line::raw(text),
        }
    } else if let Some(notice) = app.splits.end.notice() {
        Line::styled(
            notice,
            Style::new().fg(Color::Magenta).add_modifier(Modifier::BOLD),
        )
    } else {
        Line::raw(format!(
            "Catalog: {} words · Rack tiles: {}",
            app.catalog.len(),
            rack.len()
        ))
    };
    let guide = match app.view {
        View::Words if app.selection_confirmed => {
            "Space Consume · Tab Types · ↑/↓ Select · PgUp/PgDn Page"
        }
        View::Words => "↑/↓ Select, then Space to consume · Tab Types · PgUp/PgDn Page",
        View::Splits => "↑/↓ Select · PgUp/PgDn Page",
    };
    frame.render_widget(
        Paragraph::new(vec![
            status,
            Line::raw(guide),
            Line::raw("Shift+↑/↓ Scroll details · F4 Input · Ctrl+U Clear · Esc Quit"),
        ]),
        footer,
    );
}

fn draw_buttons<'a>(
    frame: &mut Frame,
    hits: &mut HitAreas,
    area: Rect,
    items: impl IntoIterator<Item = (Span<'a>, Option<Click>)>,
) {
    let mut x = area.x;
    let mut y = area.y;
    for (item, action) in items {
        let width = u16::try_from(item.width())
            .unwrap_or(u16::MAX)
            .min(area.width);
        if area.height > 1 && x != area.x && x.saturating_add(width) > area.right() {
            x = area.x;
            y += 1;
        }
        if y >= area.bottom() || x >= area.right() {
            break;
        }
        let rect = Rect::new(x, y, width.min(area.right() - x), 1);
        frame.render_widget(Paragraph::new(Line::from(item)), rect);
        if let Some(action) = action {
            hits.button(rect, action);
        }
        x = rect.right();
    }
}

fn draw_mods(frame: &mut Frame, panel: &mut ModsPanel, hits: &mut HitAreas) {
    let mut area = frame.area();
    area.width = area.width.min(76);
    let block = section(" Level Mods · Match your current level ");
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let [intro, actions, list, footer] = Layout::vertical([
        Constraint::Length(2),
        Constraint::Length(1),
        Constraint::Min(0),
        Constraint::Length(2),
    ])
    .areas(inner);
    frame.render_widget(
        Paragraph::new(
            "Check the spelling rules shown in-game. Difficulty alone does not select the rules.",
        )
        .wrap(Wrap { trim: true }),
        intro,
    );
    draw_buttons(
        frame,
        hits,
        actions,
        [
            (active(" Apply (Enter) ", true), Some(Click::CloseMods)),
            (Span::raw(" Clear all "), Some(Click::ClearMods)),
        ],
    );
    let visible = usize::from(list.height);
    if visible != 0 {
        panel.offset = panel
            .offset
            .min(panel.selected)
            .max((panel.selected + 1).saturating_sub(visible));
        for (line, (i, rule)) in Rule::ALL
            .into_iter()
            .enumerate()
            .skip(panel.offset)
            .take(visible)
            .enumerate()
        {
            let row = Rect::new(list.x, list.y + line as u16, list.width, 1);
            let value = panel.draft.value_label(i);
            let [check, label, adjust] = Layout::horizontal([
                Constraint::Length(5),
                Constraint::Min(0),
                Constraint::Length(if value.is_some() { 10 } else { 0 }),
            ])
            .areas(row);
            let checked = if panel.draft.enabled(i) { "[x]" } else { "[ ]" };
            frame.render_widget(
                Paragraph::new(Line::from(active(
                    format!("{checked} "),
                    panel.selected == i,
                ))),
                check,
            );
            hits.button(check, Click::ToggleRule(i));
            frame.render_widget(
                Paragraph::new(Line::from(active(rule.label(), panel.selected == i))),
                label,
            );
            hits.button(label, Click::ToggleRule(i));
            if let Some(value) = value {
                draw_buttons(
                    frame,
                    hits,
                    adjust,
                    [
                        (Span::raw("[-]"), Some(Click::AdjustRule(i, -1))),
                        (
                            Span::raw(format!(" {value:>2} ")),
                            Some(Click::SelectRule(i)),
                        ),
                        (Span::raw("[+]"), Some(Click::AdjustRule(i, 1))),
                    ],
                );
            }
        }
    }
    frame.render_widget(
        Paragraph::new(vec![
            Line::raw(format!(
                "Rule {}/{} · ↑/↓ Move · Space Toggle · ←/→ Value",
                panel.selected + 1,
                Rule::ALL.len()
            )),
            Line::raw("Enter/F5 Apply · Esc Cancel · Ctrl+U Clear all"),
        ]),
        footer,
    );
}

fn categories(app: &App<'_>) -> Line<'static> {
    let mut spans = vec![match app.view {
        View::Words => active(
            format!(" All {} ", app.initial_matches().count()),
            app.group == 0,
        ),
        View::Splits => Span::styled(
            format!(" Splits: {} · All tiles ", app.splits.groups.len()),
            Style::new().add_modifier(Modifier::BOLD),
        ),
    }];
    for (i, kind) in Kind::ALL.into_iter().enumerate() {
        let (label, selected) = match app.view {
            View::Words => (
                format!(
                    " {} {} ",
                    kind_label(kind),
                    app.initial_matches().filter(|e| e.kind() == kind).count()
                ),
                app.group == i + 1,
            ),
            View::Splits => (format!(" {} ", kind_label(kind)), false),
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
                Cell::from(kind_label(entry.kind())).style(kind_style(entry.kind())),
            ])
        })
        .collect();
    if rows.is_empty() && !app.rack.letters().is_empty() {
        rows.push(Row::new(["", "No matching words", ""]));
    }
    table(
        app,
        rows,
        [
            Constraint::Length(width),
            Constraint::Min(0),
            Constraint::Length(KIND_WIDTH),
        ],
        ["Word", "Effect", "Type"],
        " Candidates ",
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
            "No match yet; search limited"
        } else if !app.initials.letters().is_empty() || app.level_mods.count() != 0 {
            "No split matches the filters"
        } else {
            "No full-rack split"
        };
        rows.push(Row::new([message, "", ""]));
    }
    table(
        app,
        rows,
        [
            Constraint::Min(0),
            Constraint::Length(WORD_COUNT_WIDTH),
            Constraint::Length(KIND_COUNT_WIDTH),
        ],
        ["Combination", "Words", "Type mix"],
        match app.split_order {
            SplitOrder::FewestFirst => " Full-rack splits · Fewest words first ",
            SplitOrder::MostFirst => " Full-rack splits · Most words first ",
        },
    )
}

fn word_details(app: &App<'_>, width: usize) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    let Some(entry) = app.selected_word() else {
        append_wrapped(&mut lines, "Use ↑/↓ to select a word.", width);
        return lines;
    };
    append_heading(&mut lines, word_heading(entry), width);
    append_wrapped(&mut lines, &entry.definition_line(), width);

    let effects = entry.effect_lines();
    if !effects.is_empty() {
        let title = match entry.kind() {
            Kind::Tower => "Special effects",
            Kind::Harvester => "Harvesting and effects",
            Kind::ModifierAction | Kind::ModifierQuality => "Mod effects",
        };
        append_heading(&mut lines, Span::raw(title), width);
        for effect in effects {
            append_wrapped(&mut lines, &effect, width);
        }
    }
    append_heading(&mut lines, Span::raw("Base stats"), width);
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
            "A split uses every tile exactly once and contains at least two distinct words.",
            width,
        );
        return lines;
    };
    append_heading(&mut lines, Span::raw("Overview"), width);
    append_wrapped(
        &mut lines,
        &format!(
            "{} tiles · {} words · 0 left",
            app.rack.letters().len(),
            group.len()
        ),
        width,
    );
    let mut composition = type_tags(group);
    composition.spans.insert(0, Span::raw("Types  "));
    lines.push(composition);

    for entry in group {
        append_heading(&mut lines, word_heading(entry), width);
        let effect = entry.summary();
        if !effect.is_empty() {
            append_wrapped(&mut lines, &format!("Effect: {effect}"), width);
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
            kind_label(entry.kind())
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
        (count != 0).then(|| Span::styled(format!("{}{count} ", kind_icon(kind)), kind_style(kind)))
    });
    Line::from(tags.collect::<Vec<_>>())
}

fn section(title: &'static str) -> Block<'static> {
    Block::bordered()
        .border_style(Style::new().fg(Color::DarkGray))
        .title(title)
}

const SELECTED_BG: Color = Color::Rgb(202, 215, 228);
const SELECTED_FG: Color = Color::Rgb(37, 52, 66);

fn table<const N: usize>(
    app: &App<'_>,
    rows: Vec<Row<'static>>,
    widths: [Constraint; N],
    headings: [&'static str; N],
    title: &'static str,
) -> Table<'static> {
    let confirmed = app.selection_confirmed;
    let selected = app.table.selected();
    // A row style supplies the default text color without overriding type-colored cells.
    let rows = rows.into_iter().enumerate().map(|(i, row)| {
        if confirmed && selected == Some(i) {
            row.style(Style::new().bg(SELECTED_BG).fg(SELECTED_FG))
        } else {
            row
        }
    });
    Table::new(rows, widths)
        .header(Row::new(headings).style(Style::new().add_modifier(Modifier::BOLD)))
        .block(section(title))
        .column_spacing(2)
        .highlight_spacing(HighlightSpacing::Always)
        .highlight_symbol(if confirmed { "▸ " } else { "› " })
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

fn kind_icon(kind: Kind) -> &'static str {
    match kind {
        Kind::Tower => "▲",
        Kind::Harvester => "◆",
        Kind::ModifierAction => "▶",
        Kind::ModifierQuality => "✦",
    }
}

fn kind_label(kind: Kind) -> String {
    format!("{} {}", kind_icon(kind), kind.label())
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
    fn consumption_works_with_initials_focused_but_not_in_split_view() {
        let catalog = crate::catalog::tests::fixture();
        let mut app = App::new(&catalog);
        app.set_input("TIENTNIT");
        app.consume_selected(); // Auto-preview is not an explicit selection.
        assert_eq!(app.rack.letters(), "TIENTNIT");
        app.toggle_view();
        app.select_result(0);
        assert!(app.selection_confirmed);
        app.consume_selected();
        assert_eq!(app.rack.letters(), "TIENTNIT");
        app.toggle_view();
        app.toggle_focus();
        app.set_input("T");
        app.consume_selected(); // An initials filter still does not confirm a result.
        assert_eq!(app.rack.letters(), "TIENTNIT");
        let tint = app
            .visible_words()
            .position(|entry| entry.word() == "tint")
            .unwrap();
        assert_ne!(tint, 0);
        app.move_selection(tint as isize);
        app.consume_selected();
        assert_eq!(app.rack.letters(), "ENIT");
        assert!(app.focus == InputFocus::Initials);
        assert_eq!(app.initials.letters(), "T");
        assert!(app.visible_words().map(Entry::word).eq(["tin", "tie"]));
        assert_eq!(app.selected_word().map(Entry::word), Some("tin"));
        assert!(!app.selection_confirmed);
        app.consume_selected(); // No consecutive consumption without a new selection.
        assert_eq!(app.rack.letters(), "ENIT");
    }

    fn click_area(app: &mut App<'_>, area: Rect) {
        app.mouse(MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: area.x,
            row: area.y,
            modifiers: KeyModifiers::NONE,
        });
    }

    fn button(app: &App<'_>, matches: impl Fn(Click) -> bool) -> Rect {
        app.hits
            .buttons
            .iter()
            .find(|(_, action)| matches(*action))
            .unwrap()
            .0
    }

    #[test]
    fn word_sort_preserves_type_groups_and_applies_to_new_rack_input() {
        let catalog = crate::catalog::tests::fixture();
        let mut app = App::new(&catalog);
        app.set_input("INTONIITYE");
        assert!(
            app.visible_words()
                .map(Entry::word)
                .eq(["tent", "tint", "tin", "it", "net", "tie", "tini",])
        );
        app.select_result(1);
        app.toggle_sort();
        assert!(!app.selection_confirmed);
        assert!(
            app.visible_words()
                .map(Entry::word)
                .eq(["it", "tin", "tent", "tint", "net", "tie", "tini",])
        );
        app.set_input("INTIT");
        assert!(
            app.visible_words()
                .map(Entry::word)
                .eq(["it", "tin", "tint", "tini"])
        );
    }

    #[test]
    fn one_mouse_button_sorts_both_views_independently() {
        let catalog = crate::catalog::tests::words_fixture(&["abcd", "ef", "ab", "cd"]);
        let mut app = App::new(&catalog);
        let mut terminal = Terminal::new(TestBackend::new(68, 30)).unwrap();
        app.set_input("ABCDEF");
        terminal.draw(|frame| draw(frame, &mut app)).unwrap();
        let words_button = button(&app, |c| matches!(c, Click::Sort));
        click_area(&mut app, words_button);
        assert_eq!(app.sort_label(), "Shortest");
        assert_eq!(app.selected_word().map(|entry| entry.word().len()), Some(2));
        app.toggle_view();
        assert!(app.splits.groups.iter().map(Vec::len).eq([2, 3]));
        terminal.draw(|frame| draw(frame, &mut app)).unwrap();
        let splits_button = button(&app, |c| matches!(c, Click::Sort));
        assert_eq!(
            (words_button.x, words_button.y),
            (splits_button.x, splits_button.y)
        );
        click_area(&mut app, splits_button);
        assert_eq!(app.sort_label(), "Most");
        assert!(app.splits.groups.iter().map(Vec::len).eq([3, 2]));
        app.toggle_view();
        assert_eq!(app.sort_label(), "Shortest");
        app.toggle_sort();
        assert_eq!(app.selected_word().map(Entry::word), Some("abcd"));
        app.toggle_view();
        assert_eq!(app.sort_label(), "Most");
    }

    #[test]
    fn mouse_focus_selection_and_mods_work_in_both_views() {
        for width in [68, 120] {
            let catalog = crate::catalog::tests::fixture();
            let mut app = App::new(&catalog);
            app.set_input("TINTNET");
            let mut terminal = Terminal::new(TestBackend::new(width, 30)).unwrap();
            terminal.draw(|frame| draw(frame, &mut app)).unwrap();

            let rack = button(&app, |c| matches!(c, Click::Focus(InputFocus::Rack)));
            let initials = button(&app, |c| matches!(c, Click::Focus(InputFocus::Initials)));
            let bottom = terminal.backend().buffer().area.bottom();
            assert_eq!(rack.bottom(), bottom);
            assert_eq!(initials.bottom(), bottom);
            click_area(&mut app, initials);
            app.set_input("T");
            assert_eq!(app.initials.letters(), "T");
            let rows = app.hits.rows;
            click_area(&mut app, Rect::new(rows.x, rows.y + 1, 1, 1));
            assert_eq!(app.table.selected(), Some(1));
            assert!(app.selection_confirmed);

            let mods = button(&app, |c| matches!(c, Click::OpenMods));
            click_area(&mut app, mods);
            terminal.draw(|frame| draw(frame, &mut app)).unwrap();
            let min_length_plus = button(&app, |c| matches!(c, Click::AdjustRule(0, 1)));
            click_area(&mut app, min_length_plus);
            assert_eq!(
                app.mods_panel
                    .as_ref()
                    .unwrap()
                    .draft
                    .value_label(0)
                    .as_deref(),
                Some("4")
            );
            click_area(&mut app, min_length_plus); // 5+ letters
            let apply = button(&app, |c| matches!(c, Click::CloseMods));
            click_area(&mut app, apply);
            assert_eq!(app.level_mods.count(), 1);
            assert!(!app.selection_confirmed);
            assert!(!app.visible_words().any(|entry| entry.word() == "tint"));

            terminal.draw(|frame| draw(frame, &mut app)).unwrap();
            let splits = button(&app, |c| matches!(c, Click::View(View::Splits)));
            click_area(&mut app, splits);
            assert!(app.splits.groups.is_empty());
            app.open_mods();
            terminal.draw(|frame| draw(frame, &mut app)).unwrap();
            let clear = button(&app, |c| matches!(c, Click::ClearMods));
            click_area(&mut app, clear);
            assert_eq!(
                app.level_mods.count(),
                1,
                "clear must not affect results until applied"
            );
            click_area(&mut app, apply);
            assert!(
                app.splits
                    .groups
                    .iter()
                    .any(|group| group.iter().map(|e| e.word()).eq(["tint", "net"]))
            );
        }
    }

    #[test]
    fn clicking_a_scrolled_table_uses_the_visible_result_offset() {
        let catalog = crate::catalog::tests::fixture();
        let mut app = App::new(&catalog);
        app.set_input("INTONIITYE");
        let mut terminal = Terminal::new(TestBackend::new(120, 14)).unwrap();
        app.move_selection(5);
        terminal.draw(|frame| draw(frame, &mut app)).unwrap();
        let offset = app.table.offset();
        assert!(offset > 0);
        let rows = app.hits.rows;
        click_area(&mut app, rows);
        assert_eq!(app.table.selected(), Some(offset));
    }

    #[test]
    fn only_confirmed_results_get_a_full_row_background() {
        let catalog = crate::catalog::tests::fixture();
        let mut app = App::new(&catalog);
        app.set_input("TIENTNIT");
        let mut terminal = Terminal::new(TestBackend::new(120, 30)).unwrap();
        terminal.draw(|frame| draw(frame, &mut app)).unwrap();
        let rows = app.hits.rows;
        let buffer = terminal.backend().buffer();
        assert_eq!(buffer[(rows.x, rows.y)].symbol(), "›");
        assert_eq!(buffer[(rows.x, rows.y)].bg, Color::Reset);

        click_area(&mut app, rows);
        terminal.draw(|frame| draw(frame, &mut app)).unwrap();
        let buffer = terminal.backend().buffer();
        assert_eq!(buffer[(rows.x, rows.y)].symbol(), "▸");
        assert!((rows.x..rows.right()).all(|x| buffer[(x, rows.y)].bg == SELECTED_BG));
        assert!((rows.x..rows.right()).any(|x| buffer[(x, rows.y)].fg == Color::Red));
        assert_eq!(buffer[(rows.x, rows.y + 1)].bg, Color::Reset);

        app.mouse(MouseEvent {
            kind: MouseEventKind::ScrollDown,
            column: rows.x,
            row: rows.y,
            modifiers: KeyModifiers::NONE,
        });
        terminal.draw(|frame| draw(frame, &mut app)).unwrap();
        let buffer = terminal.backend().buffer();
        assert_eq!(buffer[(rows.x, rows.y)].bg, Color::Reset);
        assert_eq!(buffer[(rows.x, rows.y + 1)].symbol(), "›");
        assert_eq!(buffer[(rows.x, rows.y + 1)].bg, Color::Reset);
    }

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
        app.select_result(selected);

        let mut terminal = Terminal::new(TestBackend::new(120, 30)).unwrap();
        terminal.draw(|frame| draw(frame, &mut app)).unwrap();
        let buffer = terminal.backend().buffer();
        let mut net_labels = 0;
        let mut harvester_icons = 0;
        let mut selected_marker = false;
        for y in app.hits.rows.y..app.hits.details.bottom() {
            for x in 0..buffer.area.width {
                let cell = &buffer[(x, y)];
                if cell.symbol() == "▸" {
                    assert_eq!(cell.bg, SELECTED_BG);
                    assert_eq!(cell.fg, SELECTED_FG);
                    selected_marker = true;
                }
                if cell.symbol() == "◆" {
                    assert_eq!(cell.fg, Color::Green);
                    assert!(!cell.modifier.contains(Modifier::BOLD));
                    harvester_icons += 1;
                }
            }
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
        assert!(harvester_icons >= 2, "show harvester icons in both panes");
        for kind in Kind::ALL {
            assert!(Span::raw(kind_label(kind)).width() <= usize::from(KIND_WIDTH));
        }
        assert!(selected_marker);
    }
}
