//! Session browser. Draw the same selection with or without the inspector.
use super::{
    catalog::Row,
    cli::Agent,
    picker::{FILTERS, Mode, Picker},
};
use crate::{
    card::{accent_bg, accent_fg, badge},
    paths,
    ui::{self, Accent, clean, fit},
};
use ratatui::{
    Frame,
    layout::Rect,
    style::{Modifier, Style, Stylize},
    text::{Line, Span},
    widgets::{Block, BorderType, Clear, Paragraph, Wrap},
};

type Text = Line<'static>;
fn dim(s: impl Into<String>) -> Span<'static> {
    Span::raw(s.into()).dim()
}
fn color(s: impl Into<String>, a: Accent) -> Span<'static> {
    Span::styled(s.into(), accent_fg(a))
}
fn agent(r: &Row) -> Accent {
    match r.agent() {
        "agy" => ui::AGY,
        "claude" => ui::CLAUDE,
        _ => ui::CODEX,
    }
}
fn age(now: i64, when: i64) -> String {
    if when <= 0 {
        return "—".into();
    }
    let n = now.saturating_sub(when);
    match n {
        ..60 => "now".into(),
        60..3600 => format!("{}m", n / 60),
        3600..86400 => format!("{}h", n / 3600),
        86400..2592000 => format!("{}d", n / 86400),
        _ => format!("{}mo", n / 2592000),
    }
}
fn cell(s: &str, width: usize) -> String {
    let v = fit(s, width);
    format!("{v}{}", " ".repeat(width.saturating_sub(ui::width(&v))))
}
fn at(a: Rect, i: u16) -> Rect {
    Rect::new(a.x, a.y + i, a.width, 1)
}
fn box_area(f: &mut Frame, a: Rect, title: &str) -> Rect {
    let block = Block::bordered()
        .border_type(if ui::mode().unicode {
            BorderType::Rounded
        } else {
            BorderType::Plain
        })
        .border_style(Style::new().dim())
        .title(Span::styled(format!(" {title} "), Style::new().bold().not_dim()));
    let inside = block.inner(a);
    f.render_widget(block, a);
    inside
}
fn details(r: &Row) -> Vec<Text> {
    let date = chrono::DateTime::from_timestamp(r.when, 0)
        .filter(|_| r.when > 0)
        .map(|d| d.with_timezone(&chrono::Local).format("%b %d, %Y  %H:%M").to_string())
        .unwrap_or_default();
    let verdict = match r.result.as_str() {
        "—" => "No note",
        "?" => "Unreadable note",
        v => v,
    };
    let mut lines = vec![
        Line::from(vec![
            badge(r.agent(), agent(r)),
            Span::raw(" "),
            badge(verdict, ui::verdict_accent(verdict)),
        ]),
        Line::raw(r.title.clone()).bold(),
        Line::from(dim(date)),
        Line::default(),
        Line::from(vec![
            color(r.origin().label(), ui::VIOLET),
            dim(if r.prefs.kind.is_some() { "  manual" } else { "" }),
        ]),
        Line::raw(clean(&r.evidence)),
        Line::default(),
        Line::from(dim("WORKING DIRECTORY")),
        Line::raw(clean(&paths::abbrev(&r.cwd))),
        Line::default(),
        Line::from(dim("SESSION")),
        Line::raw(r.id().to_string()),
    ];
    if r.workspaces.len() > 1 {
        lines.push(Line::from(dim("WORKSPACES")));
        for dir in &r.workspaces {
            lines.push(Line::raw(clean(&paths::abbrev(dir))))
        }
    }
    if !r.model.is_empty() {
        lines.push(Line::raw(r.model.clone()));
    }
    if let Some(p) = &r.parent {
        lines.push(Line::from(dim("PARENT")));
        lines.push(Line::raw(clean(p)));
    }
    if r.children > 0 {
        lines.push(Line::from(dim(ui::count(r.children, "linked task", "linked tasks"))));
    }
    if r.prefs.archived {
        lines.push(Line::from(color("Archived in harness", ui::MAGENTA)))
    }
    if let Some(reason) = r.blocked {
        lines.push(Line::from(color(reason, ui::DANGER)))
    }
    lines
}
fn list(f: &mut Frame, p: &Picker, area: Rect) {
    let n = p.visible.len();
    let hidden = p.hidden_count();
    let mut title = format!(
        "Sessions   {} / {n}{}",
        if n == 0 { 0 } else { p.pos + 1 },
        if p.reading() { "   loading..." } else { "" }
    );
    if n > 0 && hidden > 0 && !p.reading() {
        let hint = format!("  {hidden} hidden · Tab to show");
        if ui::width(&title) + ui::width(&hint) + 4 <= area.width as usize {
            title.push_str(&hint);
        } else {
            title = format!("{}/{n}  Tab +{hidden}", p.pos + 1);
        }
    }
    let a = box_area(f, area, &title);
    if n == 0 {
        let other;
        let msg = if p.reading() {
            "Reading local history..."
        } else if hidden > 0 {
            let counts = p
                .hidden
                .iter()
                .zip(&FILTERS[2].1[2..])
                .filter(|(n, _)| **n > 0)
                .map(|(n, label)| format!("{n} {label}"))
                .collect::<Vec<_>>()
                .join(" · ");
            let status = if p.problem().is_some() {
                "Partial history · ? for sources"
            } else {
                "No personal matches."
            };
            other = format!("{status}\nTab to show {hidden} more\n{counts}");
            &other
        } else if p.problem().is_some() {
            "No matches in available history. Press ? for source errors or f to switch agents."
        } else if p.filter().is_some() {
            "No matches. Press f for filters, p for all projects or r to reset."
        } else if p.rows.is_empty() {
            "No local sessions found. Press ? for sources."
        } else {
            "No matches. Try f for filters, p for all projects or r to reset."
        };
        f.render_widget(
            Paragraph::new(msg).centered().wrap(Wrap { trim: true }),
            Rect::new(a.x + 1, a.y + 1, a.width - 2, a.height - 1),
        );
        return;
    }
    let wide = a.width >= 68;
    let extra = if wide { 16 } else { 0 };
    let w = a.width as usize - 26 - extra;
    let col = if wide {
        if p.filters[0] == 0 { "ORIGIN" } else { "PROJECT" }
    } else {
        ""
    };
    f.render_widget(
        Line::raw(format!(
            "   AGENT   VERDICT  {:<5} {}{}",
            "AGE",
            cell(col, extra),
            "TITLE"
        ))
        .dim(),
        at(a, 0),
    );
    let page = a.height as usize - 1;
    let start = p.pos.saturating_sub(page / 2).min(n.saturating_sub(page));
    for (i, &index) in p.visible.iter().enumerate().skip(start).take(page) {
        let r = &p.rows[index];
        let active = i == p.pos;
        let marker = if active {
            ui::mode().pick(" › ", " > ")
        } else if r.prefs.archived {
            " * "
        } else if r.blocked.is_some() {
            " - "
        } else {
            "   "
        };
        let mut parts = vec![
            Span::raw(marker),
            color(format!("{:<8}", r.agent()), agent(r)),
            color(cell(&r.result, 9), ui::verdict_accent(&r.result)),
            dim(format!("{:<6}", age(p.now, r.when))),
        ];
        if wide {
            parts.push(dim(cell(
                if p.filters[0] == 0 {
                    r.origin().label()
                } else {
                    &r.project
                },
                15,
            ) + " "));
        }
        parts.push(Span::raw(cell(&r.title, w)));
        let mut line = Line::from(parts);
        if active {
            line = line.style(accent_bg(ui::ACID).add_modifier(Modifier::BOLD));
            for s in &mut line.spans {
                s.style = Style::default();
            }
        }
        f.render_widget(line, at(a, (i - start + 1) as u16));
    }
}
fn help(p: &Picker) -> Vec<Text> {
    let mut lines = vec![];
    for (k, v) in [
        ("/", "Search title, model, project, path or ID"),
        ("Ctrl+U", "Clear search while editing"),
        ("f", "Combine filters with the arrow keys"),
        ("Tab", "Cycle origin, Shift+Tab goes back"),
        ("p", "Here / anywhere"),
        ("v", "Active / archived / both"),
        ("r", "Reset search and filters"),
        ("i", "Inspect details"),
        ("b", "Select the linked parent when available"),
        ("Space", "All session actions"),
        ("o", "Preview the note and conversation"),
        ("n", "Rename in the Logbook"),
        ("m", "Set a verdict and optional reason"),
        ("a", "Archive / restore in harness only"),
        ("j k", "Move, PgUp/PgDn jump, g/G first/last"),
        ("Enter", "Continue in the saved directory"),
        ("Esc", "Back or exit"),
        ("— / ?", "No note / unreadable note"),
        ("* / -", "Archived / cannot resume directly"),
    ] {
        lines.push(Line::from(vec![color(format!("{k:<10}"), ui::ACID), Span::raw(v)]));
    }
    lines.push(Line::from(dim("SOURCES")));
    for a in Agent::ALL {
        let state = &p.sources[a as usize];
        lines.push(Line::from(vec![
            color(format!("{:<10}", a.name()), ui::ACID),
            Span::raw(state.status().to_owned()),
        ]));
        if let Some(msg) = state.problem() {
            lines.push(Line::raw(clean(msg)));
        }
    }
    for warning in &p.warnings {
        lines.push(Line::raw(clean(warning)));
    }
    lines
}

fn popup(f: &mut Frame, p: &Picker) -> u16 {
    let mut cursor = None;
    let a = f.area();
    let (title, lines, width, hint) = match p.mode {
        Mode::Preview | Mode::Rename | Mode::Reason | Mode::Verdict(_) => {
            let Some(r) = p.current() else { return 0 };
            let width = (a.width - 2).min(82);
            let mut lines = vec![
                Line::from(vec![
                    badge(r.agent(), agent(r)),
                    Span::raw(" "),
                    badge(
                        match r.result.as_str() {
                            "—" => "No note",
                            "?" => "Unreadable note",
                            result => result,
                        },
                        ui::verdict_accent(&r.result),
                    ),
                    dim(format!("  {}", age(p.now, r.when))),
                ]),
                Line::raw(fit(&r.title, width as usize - 3)).bold(),
                Line::default(),
            ];
            let new = r.result == "—";
            match p.mode {
                Mode::Preview => {
                    for (label, text) in &p.preview.sections {
                        lines.push(Line::from(color(*label, ui::VIOLET)).bold());
                        lines.extend(text.lines().map(|l| Line::raw(l.to_owned())));
                        lines.push(Line::default())
                    }
                    let hint = if !super::review::eligible(r) {
                        " j/k scroll   Esc back"
                    } else if width < 51 {
                        " j/k scroll  n name  m mark  Esc"
                    } else {
                        " j/k scroll   n rename   m verdict   Esc back"
                    };
                    ("Preview", lines, width, hint)
                }
                Mode::Verdict(sel) => {
                    for (i, label) in ["s   Success", "f   Failure", "w   Work in progress"]
                        .iter()
                        .enumerate()
                    {
                        lines.push(if i == sel {
                            Line::styled(format!(" › {label:<24}"), accent_bg(ui::ACID)).bold()
                        } else {
                            Line::raw(format!("   {label}"))
                        })
                    }
                    lines.push(Line::default());
                    lines.push(Line::from(dim(match (new, sel == 2) {
                        (true, true) => "Creates a Logbook note",
                        (true, false) => "Creates note and queues summary",
                        (false, true) => "Keeps the note open",
                        (false, false) => "Queues summary on change",
                    })));
                    (
                        "Set verdict",
                        lines,
                        width,
                        if sel == 1 {
                            " Enter add reason   Esc cancel"
                        } else {
                            " Enter save   Esc cancel"
                        },
                    )
                }
                _ => {
                    let rename = p.mode == Mode::Rename;
                    lines.push(Line::from(color(
                        if rename { "NEW TITLE" } else { "WHY  ·  OPTIONAL" },
                        ui::VIOLET,
                    )));
                    let (text, x) = p.edit.window(width as usize - 6);
                    cursor = Some((2 + x as u16, lines.len() as u16));
                    lines.push(Line::from(vec![color("› ", ui::ACID), Span::raw(text)]));
                    lines.push(Line::default());
                    lines.push(Line::from(dim(if new && rename {
                        "Creates a WIP note"
                    } else if rename {
                        "Only the Logbook title changes"
                    } else {
                        "Failure · summary on change"
                    })));

                    (
                        if rename { "Rename session" } else { "Failure reason" },
                        lines,
                        width,
                        " Enter save  Ctrl+U clear  Esc",
                    )
                }
            }
        }
        Mode::Filters(sel) => {
            let mut lines = vec![];
            for (i, (name, options)) in FILTERS.iter().enumerate() {
                let text = format!(
                    " {} {:<9} < {:<12} >  {}/{}",
                    if sel == i { ">" } else { " " },
                    name,
                    p.option(i),
                    p.filters[i] + 1,
                    options.len()
                );
                lines.push(if i == sel {
                    Line::styled(text, accent_bg(ui::ACID)).bold()
                } else {
                    Line::raw(text)
                });
            }
            lines.push(Line::from(dim(format!(
                " {}   r reset",
                ui::count(p.visible.len(), "match", "matches")
            ))));
            ("Filters", lines, 48, " Arrows change   Enter done")
        }
        Mode::Actions(sel) => {
            let lines = p
                .actions()
                .iter()
                .enumerate()
                .map(|(i, s)| {
                    if i == sel {
                        Line::styled(format!(" > {s:<25}"), accent_bg(ui::ACID)).bold()
                    } else {
                        Line::raw(format!("   {s}"))
                    }
                })
                .collect();
            ("Session actions", lines, 40, " Enter choose   Esc back")
        }
        Mode::Help => ("Keyboard & sources", help(p), 62, " j/k scroll   Esc back"),
        Mode::Details => {
            let Some(r) = p.current() else { return 0 };
            ("Session", details(r), 62, " j/k scroll   Esc back")
        }
        Mode::Confirm => {
            let Some(r) = p.current() else { return 0 };
            let mut lines = vec![];
            if p.yolo {
                lines.push(Line::from(color("YOLO · bypass permissions", ui::DANGER)))
            }
            lines.push(Line::raw(format!("Run {} in", r.agent())));
            lines.push(Line::raw(clean(&r.cwd.display().to_string())).bold());
            ("Resume session?", lines, 66, " y continue  j/k scroll  Esc back")
        }
        _ => return 0,
    };
    let width = width.min(a.width - 2);
    let height = match p.mode {
        Mode::Help | Mode::Details | Mode::Confirm | Mode::Preview => a.height.min(26),
        _ => (lines.len() as u16 + 3).min(a.height),
    };
    let area = Rect::new(
        a.x + (a.width - width) / 2,
        a.y + (a.height - height) / 2,
        width,
        height,
    );
    // At minimum size the one-column sliver behind the dialog is just noise.
    if width + 4 >= a.width && height + 2 >= a.height {
        f.render_widget(Clear, a);
    }
    f.render_widget(Clear, area);
    let mut inner = box_area(f, area, title);
    inner.height -= 1;
    f.render_widget(Line::from(dim(hint)), at(inner, inner.height));
    // Wrapping a path at spaces can take more lines than its total width suggests.
    let paragraph = Paragraph::new(lines).wrap(Wrap { trim: false });
    let height = paragraph.line_count(inner.width);
    let offset = p.scroll.min(height.saturating_sub(inner.height as usize) as u16);
    f.render_widget(paragraph.scroll((offset, 0)), inner);
    if let Some((x, y)) = cursor {
        f.set_cursor_position((inner.x + x, inner.y + y));
    }
    offset
}

pub fn draw(f: &mut Frame, p: &Picker) -> u16 {
    let a = f.area();
    if a.width < 38 || a.height < 12 {
        f.render_widget(
            Paragraph::new("Resize to 38 x 12 or press Esc to exit.").wrap(Wrap { trim: true }),
            a,
        );
        return 0;
    }
    let mut head = vec![badge("harness", ui::MAGENTA), Span::raw("  Resume  ").bold()];
    if p.yolo {
        head.push(badge("YOLO", ui::DANGER));
    }
    let scope = if p.filters[0] == 0 {
        clean(&paths::abbrev(&p.here))
    } else {
        "All projects".into()
    };
    head.push(dim(format!("  {scope}")));
    f.render_widget(Line::from(head), at(a, 0));
    let mut chips = vec![];
    for i in [2, 1, 3, 4, 5] {
        if i == 2 || p.filters[i] != 0 || a.width >= 72 {
            chips.push(badge(
                p.option(i),
                if p.filters[i] == 0 { ui::VIOLET } else { ui::ACID },
            ));
            chips.push(Span::raw(" "));
        }
    }
    f.render_widget(Line::from(chips), at(a, 1));
    let (words, x) = p.query.window(a.width as usize - 4);
    let edit = p.mode == Mode::Search;
    let search = if words.is_empty() && !edit {
        dim("Search sessions")
    } else {
        Span::raw(words)
    };
    f.render_widget(Line::from(vec![color(" / ", ui::ACID), search]), at(a, 2));
    if edit {
        f.set_cursor_position((a.x + 3 + x as u16, a.y + 2));
    }
    let mut area = Rect::new(a.x, a.y + 3, a.width, a.height - 5);
    if a.width >= 112
        && a.height >= 22
        && let Some(r) = p.current()
    {
        let w = 40.min(a.width - 72);
        area.width -= w;
        let inspector = box_area(f, Rect::new(area.right(), area.y, w, area.height), "Details   i");
        f.render_widget(Paragraph::new(details(r)).wrap(Wrap { trim: false }), inspector);
    }
    list(f, p, area);
    let hint = if !p.notice.is_empty() {
        color(clean(&p.notice), ui::ACID)
    } else if edit {
        dim(" Enter done   Ctrl+U clear   Esc back")
    } else if let Some(msg) = p.current().and_then(|r| r.blocked) {
        if p.current().is_some_and(|r| r.parent.is_some()) {
            color(format!(" b parent   {msg}"), ui::DANGER)
        } else {
            color(msg, ui::DANGER)
        }
    } else if let Some(msg) = p.problem().or_else(|| p.warnings.first().cloned()) {
        color(format!(" ?  {}", clean(&msg)), ui::DANGER)
    } else if a.width < 78 {
        dim(" o preview  n name  m mark  Space …")
    } else {
        dim(" o preview   n rename   m verdict   i details   Tab origin   v archive")
    };
    f.render_widget(Line::from(hint), at(a, a.height - 2));
    let keys = if a.width < 77 {
        " Enter open  / find  f filter  ? help"
    } else {
        " Enter resume    / search    f filters    Space actions    ? help    Esc exit"
    };
    f.render_widget(Line::from(keys).bold(), at(a, a.height - 1));
    popup(f, p)
}
