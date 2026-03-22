use super::catalog::{Kind, Row, project_root};
use super::picker::{Effect, Mode, Picker};
use super::view;
use crate::config::Config;
use crossterm::event::KeyCode::*;
use ratatui::{Terminal, backend::TestBackend};
use std::path::Path;

fn item(agent: &str, n: i64, kind: Kind) -> Row {
    let title = format!("Fix search {n}");
    Row {
        key: format!("{agent}-{n:08}-1111-1111-1111-111111111111"),
        kind,
        root: "/repo".into(),
        cwd: "/repo/src".into(),
        when: n,
        result: "wip".into(),
        search: format!("{agent} {}", title.to_lowercase()),
        title,
        ..Row::default()
    }
}
fn picker() -> Picker {
    let mut p = Picker::new("/repo".into(), 1000, false, None);
    let mut elsewhere = item("codex", 500, Kind::Personal);
    elsewhere.root = "/other".into();
    let mut archived = item("claude", 800, Kind::Personal);
    archived.prefs.archived = true;
    p.extend(vec![
        item("agy", 300, Kind::Unknown),
        item("claude", 400, Kind::Agent),
        item("codex", 950, Kind::Personal),
        item("codex", 600, Kind::Batch),
        elsewhere,
        archived,
    ]);
    p
}

#[test]
fn filters_intersect_and_search_never_submits() {
    let mut p = picker();
    assert_eq!(p.visible.len(), 1);
    p.update(Tab.into(), 10);
    assert_eq!(p.visible.len(), 4);
    p.update(Char('p').into(), 10);
    assert_eq!(p.visible.len(), 5);
    p.update(Char('f').into(), 10);
    p.update(Down.into(), 10);
    p.update(Left.into(), 10);
    assert_eq!(p.option(1), "claude");
    assert_eq!(p.visible.len(), 1);
    assert!(matches!(p.update(Enter.into(), 10), Effect::None));
    p.update(Char('/').into(), 10);
    p.paste("SEARCH\n 400");
    assert_eq!(p.visible.len(), 1);
    p.paste("zero");
    assert!(p.visible.is_empty());
    assert!(matches!(p.update(Enter.into(), 10), Effect::None));
    p.update(Char('r').into(), 10);
    assert_eq!(p.visible.len(), 1);
    assert!(matches!(p.update(Enter.into(), 10), Effect::Launch));
}

#[test]
fn updates_keep_the_selected_key_and_confirmation_cannot_follow_a_new_arrival() {
    let mut p = picker();
    p.update(Char('p').into(), 10);
    p.update(End.into(), 10);
    assert!(matches!(p.update(Enter.into(), 10), Effect::None));
    assert_eq!(p.mode, Mode::Confirm);
    p.extend(vec![item("agy", 990, Kind::Personal)]);
    assert_eq!(p.current().unwrap().when, 500);
    assert!(matches!(p.update(Char('y').into(), 10), Effect::Launch));
    p.update(Esc.into(), 10);
    p.update(Home.into(), 10);
    p.yolo = true;
    assert!(matches!(p.update(Enter.into(), 10), Effect::None));
    assert_eq!(p.mode, Mode::Confirm);
    assert!(matches!(p.update(Esc.into(), 10), Effect::None));
    assert!(matches!(p.update(Esc.into(), 10), Effect::Quit));
}

#[test]
fn archive_restore_and_manual_origin_do_not_change_detection() {
    let mut p = picker();
    let Effect::Save(prefs) = p.update(Char('a').into(), 10) else {
        panic!()
    };
    assert!(prefs.archived);
    let i = p.visible[0];
    p.rows[i].prefs = prefs;
    p.saved("Saved");
    assert!(p.visible.is_empty());
    p.update(Char('v').into(), 10);
    assert_eq!(p.visible.len(), 2);
    assert!(matches!(p.update(Char('a').into(),10),Effect::Save(prefs) if !prefs.archived));
    p.update(Char(' ').into(), 10);
    for _ in 0..3 {
        p.update(Down.into(), 10);
    }
    assert!(matches!(p.update(Enter.into(),10),Effect::Save(v) if v.kind==Some(Kind::Agent)));
    assert_eq!(p.rows[i].kind, Kind::Personal);
}

fn screen(p: &Picker, w: u16, h: u16) -> String {
    let mut t = Terminal::new(TestBackend::new(w, h)).unwrap();
    t.draw(|f| {
        view::draw(f, p);
    })
    .unwrap();
    let b = t.backend().buffer();
    b.content
        .chunks(w as usize)
        .map(|row| {
            row.iter()
                .map(|c| c.symbol())
                .collect::<String>()
                .trim_end()
                .to_string()
        })
        .collect::<Vec<_>>()
        .join("\n")
}
#[test]
fn browser_layout_and_overlay_snapshots() {
    crate::ui::plain_for_tests();
    let mut p = picker();
    let s = screen(&p, 120, 26);
    assert!(
        s.contains("Details") && s.contains("Fix search 950") && s.contains("WORKING DIRECTORY"),
        "{s}"
    );
    assert_eq!(
        s.lines().nth(1).unwrap(),
        "[Personal] [All agents] [Any verdict] [Any time] [Active]"
    );
    p.update(Char('f').into(), 10);
    let compact = screen(&p, 38, 12);
    assert!(
        compact.contains("Origin    < Personal     >  1/5") && compact.contains("Enter done"),
        "{compact}"
    );
    for mode in [
        Mode::Browse,
        Mode::Help,
        Mode::Details,
        Mode::Filters(4),
        Mode::Actions(0),
        Mode::Search,
        Mode::Confirm,
    ] {
        p.mode = mode;
        for w in [10, 38, 40, 70, 112, 150] {
            let _ = screen(&p, w, 12);
        }
    }
}

#[test]
fn tab_count_is_exact_for_the_current_search_scope_and_archive() {
    let mut p = picker();
    assert_eq!(p.hidden, [1, 1, 1]);
    assert!(screen(&p, 80, 16).contains("3 hidden · Tab to show"));
    assert!(screen(&p, 38, 12).contains("Tab +3"));
    p.update(Char('/').into(), 4);
    p.paste("agy");
    assert!(p.visible.is_empty());
    assert_eq!(p.hidden, [0, 0, 1]);
    let s = screen(&p, 38, 12);
    assert!(s.contains("Tab to show 1 more") && s.contains("1 Unknown"), "{s}");
    assert!(matches!(p.update(Tab.into(), 4), Effect::None));
    assert_eq!(p.mode, Mode::Browse);
    assert_eq!(p.visible.len(), 1);
    assert_eq!(p.current().unwrap().agent(), "agy");
    assert_eq!(p.hidden_count(), 0);
    p.update(Char('r').into(), 4);
    p.update(Char('v').into(), 4);
    assert_eq!(p.hidden_count(), 0);
    p.update(Char('r').into(), 4);
    p.filters[1] = super::cli::Agent::Codex.filter();
    p.filters[3] = 1;
    p.filters[4] = 1;
    p.extend(vec![item("codex", -100_000, Kind::Agent)]);
    assert_eq!(p.hidden, [0, 1, 0]);
    let mut extra = item("codex", 100, Kind::Batch);
    extra.root = "/other".into();
    let mut success = item("codex", 120, Kind::Batch);
    success.result = "success".into();
    p.extend(vec![extra, success]);
    assert_eq!(p.hidden_count(), 1);
    p.update(Char('p').into(), 4);
    let total = p.visible.len() + p.hidden_count();
    assert_eq!(total, 4);
    p.update(Tab.into(), 4);
    assert_eq!(p.visible.len(), total);
}

#[test]
fn partial_history_keeps_both_the_warning_and_the_way_to_hidden_rows() {
    use super::{
        catalog::{Source, Update},
        cli::Agent,
    };
    let mut p = Picker::new("/repo".into(), 1000, true, Some(Agent::Agy));
    p.needed();
    p.extend(vec![item("agy", 90, Kind::Unknown)]);
    assert!(screen(&p, 38, 12).contains("Reading local history"));
    p.receive(Update::Finished(Agent::Agy, Source::Partial("missing data".into())));
    let s = screen(&p, 38, 12);
    assert!(
        s.contains("Partial history") && s.contains("Tab to show 1 more") && s.contains("missing data"),
        "{s}"
    );
    p.update(Tab.into(), 4);
    assert!(p.current().is_some());
    assert!(matches!(p.update(Enter.into(), 4), Effect::None));
    assert_eq!(p.mode, Mode::Confirm);
}

#[test]
fn worktrees_and_nested_repositories_have_separate_roots() {
    let home = tempfile::tempdir().unwrap();
    let repo = home.path().canonicalize().unwrap();
    std::fs::create_dir(repo.join(".git")).unwrap();
    std::fs::create_dir_all(repo.join("nested/src")).unwrap();
    let cfg = Config::default();
    assert_eq!(project_root(&cfg, &repo.join("nested/src")), repo);
    std::fs::write(repo.join("nested/.git"), "gitdir: elsewhere").unwrap();
    assert_eq!(
        project_root(&cfg, &repo.join("nested/src")),
        repo.join(Path::new("nested"))
    );
}

#[test]
fn repeated_cursor_items_are_unique_even_when_updated_between_requests() {
    let mut p = picker();
    let mut changed = p.current().unwrap().clone();
    changed.when = 10;
    p.extend(vec![changed.clone()]);
    assert_eq!(p.rows.len(), 6);
    assert_eq!(p.current().unwrap().when, 950);
    changed.when = 990;
    p.extend(vec![changed]);
    assert_eq!(p.rows.len(), 6);
    assert_eq!(p.current().unwrap().when, 990);
}

#[test]
fn parent_shortcut_selects_a_linked_row_without_starting_it() {
    let mut p = picker();
    let parent = p.current().unwrap().key.clone();
    let mut child = item("claude", 990, Kind::Agent);
    child.parent = Some(parent.clone());
    child.blocked = Some("Nested");
    p.extend(vec![child]);
    p.update(Tab.into(), 10);
    p.update(Tab.into(), 10);
    assert!(matches!(p.update(Enter.into(), 10), Effect::None));
    assert!(matches!(p.update(Char('b').into(), 10), Effect::None));
    assert_eq!(p.current().unwrap().key, parent);
}

#[test]
fn preset_is_restored_by_reset_and_other_sources_are_read_once() {
    use super::{
        catalog::{Source, Update},
        cli::Agent,
    };
    let mut p = Picker::new("/repo".into(), 500, true, Some(Agent::Codex));
    assert_eq!(p.needed(), vec![Agent::Codex]);
    p.receive(Update::Finished(Agent::Codex, Source::Failed("offline".into())));
    assert!(p.problem().unwrap().contains("offline"));
    p.update(Char('f').into(), 10);
    p.update(Down.into(), 10);
    p.update(Right.into(), 10);
    assert_eq!(p.needed(), vec![Agent::Claude]);
    assert!(p.problem().is_none());
    p.receive(Update::Rows(vec![item("claude", 400, Kind::Personal)]));
    p.receive(Update::Finished(Agent::Claude, Source::Ready));
    p.update(Enter.into(), 10);
    assert!(matches!(p.update(Enter.into(), 10), Effect::None));
    assert_eq!(p.mode, Mode::Confirm);
    assert!(screen(&p, 80, 20).contains("Run claude"));
    p.update(Esc.into(), 10);
    p.update(Char('r').into(), 10);
    assert_eq!(p.filter(), Some(Agent::Codex));
    assert!(p.needed().is_empty());
    assert!(p.visible.is_empty());
    assert!(p.yolo);
}

#[test]
fn a_parent_in_an_unloaded_source_is_selected_only_if_still_requested() {
    use super::{
        catalog::{Source, Update},
        cli::Agent,
    };
    for cancel in [true, false] {
        let mut p = Picker::new("/repo".into(), 500, false, Some(Agent::Agy));
        assert_eq!(p.needed(), vec![Agent::Agy]);
        let parent = item("codex", 400, Kind::Personal);
        let mut child = item("agy", 200, Kind::Agent);
        child.parent = Some(parent.key.clone());
        p.extend(vec![child]);
        p.receive(Update::Finished(Agent::Agy, Source::Ready));
        assert!(!p.reading());
        p.update(Tab.into(), 10);
        p.update(Char('b').into(), 10);
        assert_eq!(p.needed(), vec![Agent::Codex]);
        assert!(p.reading());
        if cancel {
            p.update(Char('r').into(), 10);
            assert!(!p.reading());
        }
        p.receive(Update::Rows(vec![parent]));
        p.receive(Update::Finished(Agent::Codex, Source::Ready));
        assert_eq!(p.filter(), Some(if cancel { Agent::Agy } else { Agent::Codex }));
        assert!(p.needed().is_empty());
    }
}

#[test]
fn guide_screens_match_the_browser() {
    crate::ui::plain_for_tests();
    let now = 90_000_000;
    let mut p = Picker::new("/repo".into(), now, false, None);
    let mut rows = Vec::new();
    for (agent, elapsed, title, result) in [
        ("codex", 180, "Restore saved filters", "wip"),
        ("agy", 7200, "Fix the mobile menu", "success"),
        ("claude", 86400, "Investigate a flaky test", "failure"),
        ("codex", 172800, "Sketch the settings page", "—"),
        ("agy", 259200, "Translate the welcome screen", "success"),
    ] {
        let mut row = item(agent, now - elapsed, Kind::Personal);
        row.title = title.into();
        row.search = title.to_lowercase();
        row.result = result.into();
        rows.push(row);
    }
    rows.last_mut().unwrap().prefs.archived = true;
    let mut child = item("codex", now - 120, Kind::Agent);
    child.title = "Review filter persistence".into();
    child.search = child.title.to_lowercase();
    child.result = "—".into();
    child.parent = Some(rows[0].key.clone());
    child.blocked = Some("Nested task · resume its parent");
    rows.push(child);
    p.extend(rows);
    let render = |p: &Picker| serde_json::json!({ "wide": screen(p, 80, 12), "compact": screen(p, 44, 12) });
    let sessions = render(&p);
    p.update(Char('o').into(), 4);
    p.preview.sections = vec![
        ("FIRST REQUEST", "Keep filters when I reopen the list.".into()),
        ("LATEST REPLY", "Saved filters now survive a restart.".into()),
    ];
    let preview = render(&p);
    p.update(Char('n').into(), 4);
    let rename = render(&p);
    p.update(Esc.into(), 4);
    p.update(Char('m').into(), 4);
    p.update(Char('s').into(), 4);
    let verdict = render(&p);
    p.update(Esc.into(), 4);
    p.update(Char('/').into(), 4);
    p.paste("review");
    p.update(Enter.into(), 4);
    let hidden = render(&p);
    p.update(Char('r').into(), 4);
    p.update(Char('f').into(), 4);
    for _ in 0..3 {
        p.update(Down.into(), 4);
    }
    p.update(Right.into(), 4);
    let filters = render(&p);
    p.update(Enter.into(), 4);
    p.update(Char('r').into(), 4);
    p.update(Tab.into(), 4);
    p.update(Tab.into(), 4);
    let agent = render(&p);
    p.update(Char('r').into(), 4);
    p.update(Char('v').into(), 4);
    let archive = render(&p);
    let screens = serde_json::json!({ "preview": preview, "rename": rename, "verdict": verdict, "sessions": sessions, "hidden": hidden, "filters": filters, "agent": agent, "archive": archive });
    let path = "docs/app/resume/screens.json";
    if std::env::var_os("UPDATE_RESUME_SCREENS").is_some() {
        std::fs::write(path, serde_json::to_string_pretty(&screens).unwrap() + "\n").unwrap();
    }
    let published: serde_json::Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(published, screens);
}

#[test]
fn confirmation_keeps_permission_mode_visible_and_long_paths_scrollable() {
    let mut p = picker();
    p.yolo = true;
    p.rows[p.visible[0]].cwd = format!("/{}destination", "Directory_component_1 ".repeat(22)).into();
    p.update(Enter.into(), 4);
    let s = screen(&p, 38, 12);
    assert!(
        s.contains("YOLO · bypass permissions") && s.contains("Run codex in"),
        "{s}"
    );
    for _ in 0..24 {
        p.update(Down.into(), 4);
    }
    let s = screen(&p, 38, 12);
    assert!(s.contains("destination"), "{s}");
    assert_eq!(p.mode, Mode::Confirm);
    assert!(matches!(p.update(Esc.into(), 4), Effect::None));
}

#[test]
fn review_edits_are_explicit_and_unreadable_notes_cannot_be_overwritten() {
    let mut p = picker();
    p.update(Char('m').into(), 4);
    p.update(Char('а').into(), 4);
    p.update(Enter.into(), 4);
    assert_eq!(p.mode, Mode::Reason);
    p.paste("one\ntwo");
    assert_eq!(p.edit.text, "one two");
    assert!(matches!(p.update(Enter.into(), 4), Effect::Commit));
    p.update(Esc.into(), 4);
    assert_eq!(p.mode, Mode::Verdict(1));
    p.update(Esc.into(), 4);
    let i = p.visible[p.pos];
    p.rows[i].result = "?".into();
    p.update(Char('n').into(), 4);
    assert_eq!(p.mode, Mode::Browse);
    p.update(Char('o').into(), 4);
    assert!(screen(&p, 38, 12).contains("Unreadable note"));
}
