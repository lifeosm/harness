//! Exercise the actual launcher with a pseudo-terminal and isolated agent homes.
use serde_json::json;
use std::{
    fs,
    io::Write,
    os::unix::{fs::PermissionsExt, io::FromRawFd},
    path::Path,
    process::Command,
    time::{Duration, Instant},
};

const BIN: &str = env!("CARGO_BIN_EXE_harness");
const ID: &str = "11111111-2222-4333-8444-555555555555";

fn file(p: impl AsRef<Path>, content: impl AsRef<[u8]>) {
    fs::create_dir_all(p.as_ref().parent().unwrap()).unwrap();
    fs::write(p, content).unwrap();
}
fn driver(home: &Path, agent: &str, script: &str) {
    let path = home.join(agent);
    file(
        &path,
        format!(
            "#!/bin/sh\nset -eu\n{script}\ntest -n \"$HARNESS_TOKEN\"\npwd >\"$HOME/dir\"\nprintf '%s\\n' \"$@\" >\"$HOME/argv\"\nexit 19\n"
        ),
    );
    fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
}
fn browser(home: &Path) -> Command {
    let mut c = Command::new(BIN);
    c.env_clear()
        .current_dir(home)
        .env("HOME", home)
        .env("PATH", format!("{}:/usr/bin:/bin", home.display()))
        .env("TERM", "dumb")
        .env("NO_COLOR", "1")
        .arg("resume");
    c
}

fn run(cmd: &mut Command, keys: &[u8]) -> i32 {
    drive(cmd, keys, "")
}
fn drive(cmd: &mut Command, keys: &[u8], wait_for: &str) -> i32 {
    interact(cmd, &[(wait_for, keys)])
}
fn interact(cmd: &mut Command, steps: &[(&str, &[u8])]) -> i32 {
    capture(cmd, steps).0
}
fn capture(cmd: &mut Command, mut steps: &[(&str, &[u8])]) -> (i32, String) {
    let home = cmd.get_current_dir().unwrap().to_owned();
    let mut interrupted = None;
    let (mut m, mut s) = (0, 0);
    let mut size = libc::winsize {
        ws_row: 24,
        ws_col: 100,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    // SAFETY: openpty initializes two descriptors, each transferred to a File once.
    let (mut master, slave) = unsafe {
        assert_eq!(
            libc::openpty(&mut m, &mut s, std::ptr::null_mut(), std::ptr::null_mut(), &mut size),
            0
        );
        (fs::File::from_raw_fd(m), fs::File::from_raw_fd(s))
    };
    let mut child = cmd.stdin(slave.try_clone().unwrap()).stderr(slave).spawn().unwrap();
    let start = Instant::now();
    let mut offset = 0;
    // Wait for the prompt or a populated frame before driving the terminal.
    let mut bytes = Vec::new();
    while start.elapsed() < Duration::from_secs(8) {
        let mut fds = libc::pollfd {
            fd: m,
            events: libc::POLLIN,
            revents: 0,
        };
        // SAFETY: one initialized pollfd, valid for the duration of poll.
        if unsafe { libc::poll(&mut fds, 1, 30) } > 0 {
            let mut buf = [0; 8192];
            if let Ok(n) = std::io::Read::read(&mut master, &mut buf) {
                bytes.extend_from_slice(&buf[..n]);
            }
        }
        let output = String::from_utf8_lossy(&bytes[offset..]);
        if let Some((&(wait_for, keys), remaining)) = steps.split_first()
            && (if wait_for.is_empty() {
                output.contains("blank to cancel") || output.contains("ManualTitle")
            } else {
                output.contains(wait_for)
            })
        {
            master.write_all(keys).unwrap();
            steps = remaining;
            offset = bytes.len();
        }
        if interrupted.is_none()
            && let Ok(pid) = fs::read_to_string(home.join("interrupt"))
        {
            // SAFETY: signal only the harness process started above.
            assert_eq!(unsafe { libc::kill(child.id() as i32, libc::SIGTERM) }, 0);
            interrupted = Some((Instant::now(), pid.trim().parse::<i32>().unwrap()));
        }
        if let Some(status) = child.try_wait().unwrap() {
            if let Some((began, pid)) = interrupted {
                assert!(began.elapsed() < Duration::from_secs(2));
                // SAFETY: signal zero checks that the fake CLI was reaped.
                assert_eq!(unsafe { libc::kill(pid, 0) }, -1);
            }
            return (status.code().unwrap(), String::from_utf8_lossy(&bytes).into_owned());
        }
    }
    let _ = child.kill();
    let _ = child.wait();
    panic!("browser did not exit: {}", String::from_utf8_lossy(&bytes));
}

fn setup(home: &Path, agent: &str) {
    file(
        home.join(".config/harness/config.toml"),
        "memory = \"~/Logbook\"\n[claude]\ntag = true\n",
    );
    fs::create_dir_all(home.join(".git")).unwrap();
    let dir = home.join("work area");
    fs::create_dir_all(&dir).unwrap();
    let key = format!("{agent}-{ID}");
    let command = match agent {
        "codex" => format!("codex resume {ID}"),
        "agy" => format!("agy --conversation {ID}"),
        _ => format!("claude --resume {ID}"),
    };
    let note =
        format!("---\ntitle: ManualTitle\nsession: harness with {command}\nresult: failure\n---\n\n# ManualTitle\n\n");
    let fence = "\x60\x60\x60";
    file(
        home.join(format!("Logbook/1. Stream/{key}.md")),
        format!(
            "{note}{fence}json\n{}\n{fence}\n",
            json!({"agent":agent,"schema":"harness/session@1","cwd":dir})
        ),
    );
    match agent {
        "codex" => {
            file(home.join("help"), include_str!("fixtures/codex-0.172.0-help.txt"));
            file(
                home.join("page"),
                json!({"id":2,"result":{"data":[{"id":ID,"cwd":dir,"source":"cli","updatedAt":200}],"nextCursor":null}})
                    .to_string() + "\n",
            );
            driver(
                home,
                agent,
                r#"
if [ "$1" = --help ]; then cat "$HOME/help"; exit; fi
if [ "$1" = app-server ]; then
    test -z "${HARNESS_TOKEN:-}"
    read -r init
    echo '{"id":1,"result":{"userAgent":"harness/0.180.0 (Test)"}}'
    read -r done
    read -r list
    echo "$list" | grep -q '"currentAccountOnly":true'
    cat "$HOME/page"
    read -r more || exit 0
    echo '{"id":3,"result":{"data":[]}}'
    exit
fi"#,
            );
        }
        "agy" => {
            let cli = home.join(".gemini/antigravity-cli");
            file(home.join("help"), include_str!("fixtures/agy-1.6.5-help.txt"));
            file(cli.join(format!("conversations/{ID}.db")), "db");
            file(
                cli.join(format!("brain/{ID}/.system_generated/logs/transcript.jsonl")),
                "{}",
            );
            file(cli.join("cache/conversation_metadata.json"),json!({"conversations":{(ID):{"summary":{"ID":ID,"AppDataDir":"antigravity-cli","WorkspaceURIs":[format!("file://{}/work%20area",home.display())]}}}}).to_string());
            driver(
                home,
                agent,
                &format!(
                    r#"
if [ "$1" = --help ]; then cat "$HOME/help" >&2; exit; fi
if [ "$1" = conversations ]; then echo "{ID} 7 KB 2027-01-01 17:00 idle conversation"; exit; fi"#
                ),
            );
        }
        _ => {
            file(
                home.join(format!(".claude/projects/custom/{ID}.jsonl")),
                json!({"sessionId":ID,"cwd":dir,"entrypoint":"cli","type":"ai-title","aiTitle":"AutoTitle"})
                    .to_string(),
            );
            driver(home, agent, r#"if [ "$1" = agents ]; then echo '[]'; exit; fi"#);
        }
    }
}

#[test]
fn resumes_exact_id_in_recorded_directory_and_returns_agent_status() {
    for (agent, option) in [("agy", "--conversation"), ("codex", "resume"), ("claude", "--resume")] {
        let t = tempfile::tempdir().unwrap();
        let h = t.path().canonicalize().unwrap();
        setup(&h, agent);
        assert_eq!(run(&mut browser(&h), b"1\n"), 19, "{agent}");
        assert_eq!(
            fs::read_to_string(h.join("dir")).unwrap().trim(),
            h.join("work area").to_str().unwrap()
        );
        let args = fs::read_to_string(h.join("argv")).unwrap();
        assert!(args.ends_with(&format!("{option}\n{ID}\n")), "{args}");
        assert!(!args.contains("dangerously"));
    }
}

#[test]
fn plain_browser_prints_hidden_count_after_results_before_asking() {
    let t = tempfile::tempdir().unwrap();
    let h = t.path().canonicalize().unwrap();
    setup(&h, "claude");
    let sdk = "22222222-2222-4333-8444-555555555555";
    file(
        h.join(format!(".claude/projects/custom/{sdk}.jsonl")),
        json!({"sessionId":sdk,"cwd":h,"entrypoint":"sdk-cli"}).to_string(),
    );
    let (code, out) = capture(browser(&h).args(["with", "claude"]), &[("blank to cancel", b"\n")]);
    assert_eq!(code, 0);
    let hint = out.find("1 other match").unwrap();
    assert!(out.find("ManualTitle").unwrap() < hint && hint < out.find("blank to cancel").unwrap());
    assert!(!out.contains(sdk));
}

#[test]
fn agy_history_only_promotes_an_independent_conversation_in_the_same_workspace() {
    let tmp = tempfile::tempdir().unwrap();
    let h = tmp.path().canonicalize().unwrap();
    setup(&h, "agy");
    fs::remove_file(h.join(format!("Logbook/1. Stream/agy-{ID}.md"))).unwrap();
    let cli = h.join(".gemini/antigravity-cli");
    let path = cli.join("history.jsonl");
    let input = json!({"conversationId":ID,"workspace":h.join("work area"),"timestamp":1,"display":"private"});
    let choose = || run(browser(&h).args(["with", "agy"]), b"1\n");
    assert_eq!(choose(), 0);
    for (field, value) in [
        ("workspace", json!(h)),
        ("conversationId", json!("aaaaaaaa-2222-4333-8444-555555555555")),
    ] {
        let mut other = input.clone();
        other[field] = value;
        file(&path, other.to_string());
        assert_eq!(choose(), 0);
    }
    file(&path, input.to_string());
    let meta = cli.join("cache/conversation_metadata.json");
    let saved = fs::read(&meta).unwrap();
    let mut data: serde_json::Value = serde_json::from_slice(&saved).unwrap();
    data["conversations"][ID]["summary"]["Headless"] = json!(true);
    file(&meta, data.to_string());
    assert_eq!(choose(), 0);
    data["conversations"][ID]["summary"]["Headless"] = json!(false);
    data["conversations"][ID]["summary"]["WorkspaceURIs"]
        .as_array_mut()
        .unwrap()
        .push(json!("file:///other"));
    file(&meta, data.to_string());
    assert_eq!(choose(), 0);
    file(&meta, saved);
    let parent = "aaaaaaaa-2222-4333-8444-555555555555";
    let linked = h.join(format!(".local/state/harness/sessions/codex-{parent}.json"));
    file(
        &linked,
        json!({
            "key":format!("codex-{parent}"),"id":parent,"agent":"codex","role":"root",
            "started_at":"","cwd":h,"threads":[{"ref":format!("agy-{ID}")}]
        })
        .to_string(),
    );
    assert_eq!(choose(), 0);
    fs::remove_file(linked).unwrap();
    let session = h.join(format!(".local/state/harness/sessions/agy-{ID}.json"));
    let mut record = json!({"key":format!("agy-{ID}"),"id":ID,"agent":"agy","role":"thread",
        "started_at":"","cwd":h.join("work area"),"root":format!("codex-{parent}")});
    file(&session, record.to_string());
    assert_eq!(choose(), 0);
    record["role"] = json!("root");
    record["root"] = json!(null);
    file(&session, record.to_string());
    data["conversations"][ID]["summary"]["WorkspaceURIs"]
        .as_array_mut()
        .unwrap()
        .pop();
    data["conversations"][ID]["summary"]["Title"] = json!("SampleTitle");
    file(&meta, data.to_string());
    let (code, screen) = capture(
        browser(&h).args(["with", "agy"]).env("TERM", "xterm"),
        &[("SampleTitle", b"i"), ("inferred", b"iq")],
    );
    assert_eq!(code, 0);
    assert!(screen.contains("Tracked") && screen.contains("root") && !screen.contains("private"));
    fs::remove_file(session).unwrap();
    let prefs = h.join(format!(".local/state/harness/resume/agy-{ID}.json"));
    file(&prefs, r#"{"archived":true,"kind":null}"#);
    assert_eq!(choose(), 0);
    file(&prefs, r#"{"archived":false,"kind":"Agent"}"#);
    assert_eq!(choose(), 0);
    fs::remove_file(&prefs).unwrap();
    assert!(!h.join("argv").exists());
    assert_eq!(choose(), 19);
    assert_eq!(
        fs::read_to_string(h.join("dir")).unwrap().trim(),
        h.join("work area").to_str().unwrap()
    );
    assert_eq!(fs::read_to_string(path).unwrap(), input.to_string());
    fs::remove_file(cli.join(format!("conversations/{ID}.db"))).unwrap();
    assert_eq!(choose(), 0);
}

#[test]
fn archive_survives_reopening_and_restore_preserves_notes_and_transcripts() {
    let tmp = tempfile::tempdir().unwrap();
    let h = tmp.path().canonicalize().unwrap();
    setup(&h, "claude");
    let note = h.join(format!("Logbook/1. Stream/claude-{ID}.md"));
    let log = h.join(format!(".claude/projects/custom/{ID}.jsonl"));
    let before = (fs::read(&note).unwrap(), fs::read(&log).unwrap());
    assert_eq!(run(browser(&h).env("TERM", "xterm"), b"aq"), 0);
    assert_eq!(run(&mut browser(&h), b"1\n"), 0);
    assert!(!h.join("argv").exists());
    let prefs = h.join(format!(".local/state/harness/resume/claude-{ID}.json"));
    assert!(fs::read_to_string(&prefs).unwrap().contains("true"));
    assert_eq!(drive(browser(&h).env("TERM", "xterm"), b"vaq", "matches"), 0);
    assert!(fs::read_to_string(&prefs).unwrap().contains("false"));
    assert_eq!((fs::read(note).unwrap(), fs::read(log).unwrap()), before);
    assert_eq!(run(browser(&h).env("TERM", "xterm").arg("--yolo"), b"\ry"), 19);
    assert!(
        fs::read_to_string(h.join("argv"))
            .unwrap()
            .contains("--dangerously-skip-permissions")
    );
}

#[test]
fn pipes_and_filter_flags_never_launch() {
    let tmp = tempfile::tempdir().unwrap();
    for args in [vec![], vec!["--kind", "agent"], vec!["with", "agy"]] {
        let out = browser(tmp.path()).args(args).output().unwrap();
        assert!(!out.status.success());
        assert!(out.stdout.is_empty());
    }
}

#[test]
fn termination_reaps_a_slow_catalog_or_preflight_in_both_terminal_modes() {
    for term in ["xterm", "dumb"] {
        for checking in [false, true] {
            let tmp = tempfile::tempdir().unwrap();
            let h = tmp.path().canonicalize().unwrap();
            if checking {
                setup(&h, "claude");
            }
            driver(
                &h,
                if checking { "claude" } else { "codex" },
                r#"
                echo $$ >"$HOME/ready"
                mv "$HOME/ready" "$HOME/interrupt"
                exec sleep 20"#,
            );
            let keys: &[u8] = if term == "dumb" { b"1\n" } else { b"\r" };
            assert_eq!(run(browser(&h).env("TERM", term), keys), 0, "{term} {checking}");
            assert!(h.join("interrupt").exists());
            assert!(!h.join("argv").exists());
        }
    }
}

#[test]
fn an_active_agy_or_claude_session_is_never_launched() {
    for agent in ["agy", "claude"] {
        let tmp = tempfile::tempdir().unwrap();
        let h = tmp.path().canonicalize().unwrap();
        setup(&h, agent);
        let script = if agent == "agy" {
            format!("echo '{ID} 7 KB 2027-01-01 17:00 active idle'\nexit 0")
        } else {
            format!("echo '{}'\nexit 0", json!([{"sessionId":ID}]))
        };
        driver(&h, agent, &script);
        assert_eq!(run(&mut browser(&h), b"1\n"), 1);
        assert!(!h.join("argv").exists());
    }
}

#[test]
fn malformed_browser_commands_fail_before_any_agent_or_config_access() {
    let t = tempfile::tempdir().unwrap();
    let h = t.path().canonicalize().unwrap();
    file(h.join(".config/harness/config.toml"), "invalid[[[");
    for name in ["codex", "agy", "claude"] {
        driver(&h, name, r#"touch "$HOME/ran""#)
    }
    for (args, hint) in [
        ("help private-value", "after help"),
        ("help with private-value", "after help"),
        ("--help private-value", "after help"),
        ("-h private-value", "after help"),
        ("with --help private-value", "after help"),
        ("with --yolo -h private-value", "after help"),
        ("with codex --yolo --resume", "harness with codex resume"),
        ("with codex --help private-value", "harness with codex"),
        ("with", "Missing agent"),
        ("with --yolo", "Missing agent"),
        ("with private-value", "Expected agy"),
        ("codex", "harness resume with codex"),
        ("--yolo with codex", "with --yolo codex"),
        ("--yolo with --yolo codex", "with --yolo codex"),
        ("--yolo --yolo", "only once"),
        ("with --yolo --yolo codex", "once"),
        ("with codex --yolo", "with --yolo codex"),
        ("with codex --", "harness with codex"),
        ("with codex resume --last", "harness with codex resume"),
        (
            "with --yolo claude --resume=private-value",
            "with --yolo claude --resume",
        ),
        ("with claude --resume", "harness with claude --resume"),
        (
            "with agy --conversation private-value",
            "harness with agy --conversation",
        ),
        ("with agy -r private-value", "harness resume with agy"),
        ("with codex --model private-value", "harness with codex"),
        ("with -- codex", "Expected agy"),
        ("with codex -- --resume", "harness with codex"),
        ("with codex --help", "harness resume with --help"),
        ("with agy -h", "harness with agy --help"),
        (
            "with codex 11111111-2222-4333-8444-555555555555",
            "harness resume with codex",
        ),
        ("with claude \x1b[31mprivate-value", "harness resume with claude"),
    ] {
        let out = browser(&h).args(args.split_whitespace()).output().unwrap();
        assert_eq!(out.status.code(), Some(2), "{args}");
        assert!(out.stdout.is_empty());
        let err = String::from_utf8(out.stderr).unwrap();
        assert!(
            err.contains(hint) && !err.contains("private-value") && !err.contains(ID) && !err.contains('\x1b'),
            "{args}: {err}"
        );
    }
    let out = Command::new(BIN)
        .args(["help", "resume", "with", "private-value"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(!String::from_utf8_lossy(&out.stderr).contains("private-value"));
    for help in [
        "--help",
        "with --help",
        "help",
        "help with",
        "--yolo --help",
        "with --yolo --help",
    ] {
        let out = browser(&h).args(help.split_whitespace()).output().unwrap();
        assert!(out.status.success() && out.stderr.is_empty());
        assert!(String::from_utf8_lossy(&out.stdout).contains("harness resume with"));
    }
    assert!(!h.join("ran").exists());
}

#[test]
fn named_browser_loads_one_agent_then_switches_lazily() {
    let tmp = tempfile::tempdir().unwrap();
    let h = tmp.path().canonicalize().unwrap();
    setup(&h, "claude");
    driver(&h, "codex", r#"echo start >>"$HOME/started"; exit 1"#);
    let run_from_claude = |keys: &[u8]| run(browser(&h).args(["with", "claude"]).env("TERM", "xterm"), keys);
    assert_eq!(run_from_claude(b"q"), 0);
    assert!(!h.join("started").exists());
    assert_eq!(run(browser(&h).args(["with", "--yolo", "claude"]), b"1\n"), 19);
    assert!(!h.join("started").exists());
    assert!(
        fs::read_to_string(h.join("argv"))
            .unwrap()
            .starts_with("--dangerously-skip-permissions")
    );
    assert_eq!(
        interact(
            browser(&h).args(["with", "codex"]).env("TERM", "xterm"),
            &[("available", b"fjl\r"), ("ManualTitle", b"\r")]
        ),
        19
    );
    assert_eq!(fs::read_to_string(h.join("started")).unwrap(), "start\n");
    assert_eq!(fs::read_to_string(h.join("argv")).unwrap(), format!("--resume\n{ID}\n"));
    assert_eq!(run(browser(&h).args(["with", "codex"]), b""), 1);
}

#[test]
fn plain_browser_distinguishes_empty_from_all_sources_failed() {
    let t = tempfile::tempdir().unwrap();
    let home = t.path().canonicalize().unwrap();
    driver(&home, "codex", "exit 1");
    assert_eq!(run(&mut browser(&home), b""), 0);
    file(
        home.join(".gemini/antigravity-cli/cache/conversation_metadata.json"),
        "{",
    );
    file(home.join(".claude/projects"), "not a directory");
    assert_eq!(run(&mut browser(&home), b""), 1);
}

fn historical(h: &Path, agent: &str) -> std::path::PathBuf {
    setup(h, agent);
    let logbook = h.join(format!("Logbook/1. Stream/{agent}-{ID}.md"));
    fs::remove_file(&logbook).unwrap();
    let exe = h.join(agent);
    file(&exe, fs::read_to_string(&exe).unwrap().replace("exit 19", "exit 0"));
    let cwd = h.join("work area");
    match agent {
        "agy" => {
            let cli = h.join(".gemini/antigravity-cli");
            file(cli.join(format!("brain/{ID}/.system_generated/logs/transcript.jsonl")),
                json!({"type":"USER_INPUT","source":"USER_EXPLICIT","status":"DONE","content":"<USER_REQUEST>ReviewMe</USER_REQUEST>"}).to_string());
            file(
                cli.join("history.jsonl"),
                json!({"conversationId":ID,"workspace":cwd,"timestamp":1,"display":"ReviewMe"}).to_string(),
            );
        }
        "codex" => {
            let path = h.join(format!(".codex/sessions/rollout-{ID}.jsonl"));
            let meta = json!({"type":"session_meta","payload":{"id":ID,"cwd":cwd}});
            let msg = json!({"type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"ReviewMe"}]}});
            file(&path, format!("{meta}\n{msg}\n"));
            file(h.join("page"),json!({"id":2,"result":{"data":[{"id":ID,"path":path,"source":"cli","cwd":cwd,"updatedAt":200,"name":"AutoTitle"}],"nextCursor":null}}).to_string()+"\n");
            let hooks = h.join(".codex/hooks.json");
            file(
                h.join(".codex/config.toml"),
                ["session_start", "stop", "subagent_start"]
                    .map(|key| {
                        format!(
                            "[hooks.state.\"{}:{key}:0:0\"]\ntrusted_hash = \"sha256:test\"\n",
                            hooks.display()
                        )
                    })
                    .concat(),
            );
        }
        _ => {
            let line =
                json!({"sessionId":ID,"cwd":cwd,"entrypoint":"cli","type":"user","message":{"content":"ReviewMe"}});
            file(
                h.join(format!(".claude/projects/custom/{ID}.jsonl")),
                format!("{line}\n"),
            );
        }
    }
    let hooks = Command::new(BIN)
        .env_clear()
        .env("HOME", h)
        .env("PATH", "/usr/bin:/bin")
        .current_dir(h)
        .args(["hooks", "install"])
        .output()
        .unwrap();
    assert!(hooks.status.success(), "{hooks:?}");
    logbook
}

#[test]
fn successful_explicit_resume_without_hooks_firing_can_mark_once() {
    for agent in ["claude", "agy", "codex"] {
        let t = tempfile::tempdir().unwrap();
        let h = t.path().canonicalize().unwrap();
        let path = historical(&h, agent);
        let (status, output) = capture(
            browser(&h).args(["with", agent]),
            &[("blank to cancel", b"1\n"), ("Result ", b"w\n")],
        );
        assert_eq!(status, 0, "{agent} {output}");
        assert_eq!(output.matches("Result ").count(), 1, "{agent} {output}");
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains("result: wip") && text.contains(ID), "{text}");
        let (status, output) = capture(
            browser(&h).args(["with", agent]),
            &[("blank to cancel", b"1\n"), ("Result ", b"\n")],
        );
        assert_eq!(status, 0);
        assert_eq!(output.matches("Result ").count(), 1, "{agent} {output}");
        assert_eq!(fs::read_to_string(path).unwrap(), text);
    }
}

#[test]
fn browser_reviews_without_launching_and_preserves_the_native_file() {
    let t = tempfile::tempdir().unwrap();
    let h = t.path().canonicalize().unwrap();
    let path = historical(&h, "codex");
    let history = h.join(format!(".codex/sessions/rollout-{ID}.jsonl"));
    let before = fs::read(&history).unwrap();
    let open = || {
        let mut c = browser(&h);
        c.args(["with", "codex"]).env("TERM", "xterm");
        c
    };
    let (code, screen) = capture(
        &mut open(),
        &[("AutoTitle", b"o"), ("ReviewMe", b"n"), ("NEW", b"\x03")],
    );
    assert_eq!(code, 0, "{screen}");
    assert!(!path.exists());
    let (code, screen) = capture(
        &mut open(),
        &[("AutoTitle", b"n"), ("NEW", b"\x15Useful name\r"), ("saved", b"q")],
    );
    assert_eq!(code, 0, "{screen}");
    let note = fs::read_to_string(path).unwrap();
    assert!(note.contains("Useful name") && note.contains("result: wip"), "{note}");
    assert_eq!(fs::read(history).unwrap(), before);
    assert!(!h.join("argv").exists());
}

#[test]
fn explicit_resume_is_cancellable_with_or_without_a_start_hook() {
    for (agent, option) in [("agy", "--conversation"), ("codex", "resume"), ("claude", "--resume")] {
        let t = tempfile::tempdir().unwrap();
        let h = t.path().canonicalize().unwrap();
        let note = historical(&h, agent);
        if agent == "claude" {
            let exe = h.join(agent);
            let script = fs::read_to_string(&exe).unwrap();
            let start = json!({"session_id":ID,"hook_event_name":"SessionStart","source":"resume","cwd":h.join("work area"),"transcript_path":h.join(format!(".claude/projects/custom/{ID}.jsonl"))});
            file(
                &exe,
                script.replace("pwd >", &format!("echo '{start}' | \"{BIN}\" hook claude\npwd >")),
            );
        }
        let mut cmd = Command::new(BIN);
        cmd.env_clear()
            .current_dir(&h)
            .env("HOME", &h)
            .env("PATH", format!("{}:/usr/bin:/bin", h.display()))
            .env("TERM", "dumb")
            .env("NO_COLOR", "1")
            .args(["with", agent, option, ID]);
        let (code, out) = capture(&mut cmd, &[("Result ", b"\x04")]);
        assert_eq!(code, 0, "{out}");
        assert!(out.contains("Result ") && !out.contains("kept"), "{out}");
        assert!(!note.exists());
        if agent == "claude" {
            assert!(
                h.join(format!(".local/state/harness/sessions/claude-{ID}.json"))
                    .exists()
            );
        }
        let (code, out) = capture(cmd.env("HARNESS", "off"), &[]);
        assert_eq!(code, 0);
        assert!(!out.contains("Result ") && !note.exists(), "{out}");
    }
}
