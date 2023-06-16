#!/usr/bin/env bash
# End-to-end test of harness with the real Claude Code and Codex CLIs.
#
# Everything runs on temporary configs: a sandbox config, Logbook and state,
# hooks passed by `claude --settings` and `codex -c`, a fresh CODEX_HOME. Your settings, your
# Logbook and your hook trust are not touched. It spends a few cheap model
# calls (claude-haiku-5-5, gpt-6-luna low).
#
#   tests/e2e.sh                      # hooks, threads, the launcher question
#   HARNESS_OPENAI_API_KEY=… tests/e2e.sh   # and the summary through the API
#
# Needs: claude, codex, expect, a built target/debug/harness.

set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
bin=$root/target/debug/harness
sandbox=$(mktemp -d "${TMPDIR:-/tmp}/harness-e2e.XXXXXX")
trap 'rm -rf "$sandbox"' EXIT
work=$sandbox/work
stream=$sandbox/Logbook/1.\ Stream
mkdir -p "$work"

fail() { echo "FAIL: $*" >&2; exit 1; }
ok() { echo "ok - $*"; }

cat >"$sandbox/config.toml" <<EOF
memory = "$sandbox/Logbook"
track_all = false
[summary]
provider = "openai"
effort = "low"
[aliases]
"$work" = "@E2E://work"
EOF
export HARNESS_CONFIG=$sandbox/config.toml HARNESS_STATE=$sandbox/state

# Codex reads hooks and plugins from CODEX_HOME: a fresh one with the user's
# sign-in only, so no hook of an installed harness runs here and the test
# sessions stay out of the user's history.
user_codex=${CODEX_HOME:-$HOME/.codex}
export CODEX_HOME=$sandbox/codex
mkdir -p "$CODEX_HOME"
ln -s "$user_codex/auth.json" "$CODEX_HOME/auth.json"
printf '[features]\nhooks = true\n' >"$CODEX_HOME/config.toml"

hook() { printf '[{"hooks":[{"type":"command","command":"%s hook %s","timeout":10}]}]' "$bin" "$1"; }
cat >"$sandbox/claude.json" <<EOF
{"hooks":{"SessionStart":$(hook claude),"Stop":$(hook claude),"SubagentStart":$(hook claude)}}
EOF
codex_hooks=(
  -c "hooks.SessionStart=[{hooks=[{type=\"command\",command=\"$bin hook codex\",timeout=10}]}]"
  -c "hooks.Stop=[{hooks=[{type=\"command\",command=\"$bin hook codex\",timeout=10}]}]"
)
codex_exec=(codex exec --skip-git-repo-check --dangerously-bypass-hook-trust -m gpt-6-luna
  -c model_reasoning_effort=low "${codex_hooks[@]}" -s read-only)

{
  echo '#!/bin/sh'
  printf '%q ' "${codex_exec[@]}" --ephemeral "Reply with the single word NESTED"
  echo '</dev/null 2>/dev/null | tail -1'
} >"$work/nested.sh"
chmod +x "$work/nested.sh"
cd "$work"

# 0. hooks install and uninstall on files of their own: a reinstall writes
# nothing and keeps a foreign hook where it stands, a symlink stays one.
hooks_env=(env HARNESS_CLAUDE_SETTINGS="$sandbox/hk/claude.json" HARNESS_CODEX_HOOKS="$sandbox/hk/codex-link.json")
mkdir -p "$sandbox/hk"
printf '{"hooks":{"Stop":[{"hooks":[{"type":"command","command":"/x/other"}]}]}}\n' >"$sandbox/hk/codex.json"
ln -s codex.json "$sandbox/hk/codex-link.json"
"${hooks_env[@]}" "$bin" hooks install >/dev/null || fail "hooks install"
first=$(cat "$sandbox/hk/claude.json" "$sandbox/hk/codex.json")
out=$("${hooks_env[@]}" "$bin" hooks install) || fail "hooks install again"
grep -q 'hooks    unchanged  Codex' <<<"$out" || fail "a reinstall is not unchanged"
[ "$(cat "$sandbox/hk/claude.json" "$sandbox/hk/codex.json")" = "$first" ] || fail "a reinstall rewrote a file"
[ -L "$sandbox/hk/codex-link.json" ] || fail "the symlinked settings file became a regular file"
grep -q '"command": "/x/other"' "$sandbox/hk/codex.json" || fail "the foreign hook is gone"
out=$("${hooks_env[@]}" "$bin" hooks status) || fail "hooks status"
grep -q 'codex-link.json: SessionStart, Stop, SubagentStart$' <<<"$out" || fail "hooks status: $out"
"${hooks_env[@]}" "$bin" hooks uninstall >/dev/null || fail "hooks uninstall"
out=$("${hooks_env[@]}" "$bin" hooks status) || fail "hooks status"
[ "$(grep -c ': none$' <<<"$out")" -eq 2 ] || fail "hooks left after uninstall: $out"
ok "hooks install in place, write nothing when unchanged and uninstall cleanly"

# 1. Without a token the hooks do nothing.
claude -p --setting-sources local --settings "$sandbox/claude.json" --model claude-haiku-5-5 \
  "Reply OK" </dev/null >/dev/null
[ ! -d "$sandbox/state/sessions" ] || fail "a session was recorded without a token"
ok "hooks are inert without harness with"

# 2. A Claude root with a subagent and a nested codex exec: one note, two threads.
"$bin" with claude -p --setting-sources local --settings "$sandbox/claude.json" \
  --model claude-haiku-5-5 --dangerously-skip-permissions \
  "Do two things in order. 1) Use the Agent tool to start one general-purpose subagent with the prompt 'Reply with the word SUB'. 2) Run the shell command ./nested.sh. Then answer with one short line." \
  </dev/null >/dev/null
notes=("$stream"/claude-*.md)
[ ${#notes[@]} -eq 1 ] || fail "expected one claude note, got ${#notes[@]}"
note=${notes[0]}
grep -q '^project: "@E2E://work"$' "$note" || fail "project alias"
grep -q '^result: wip$' "$note" || fail "default result"
grep -q '"kind": "subagent"' "$note" || fail "subagent thread"
grep -q '"ref": "codex-' "$note" || fail "nested codex thread"
[ "$(ls "$stream" | wc -l)" -eq 1 ] || fail "a thread got its own note"
ok "root note with a subagent and a nested codex exec in threads"

# 3. A Codex root through a terminal: the launcher asks, failure asks why.
#    TERM=dumb asks by line; the card itself is checked by hand (HRNS-16).
cat >"$sandbox/ask.exp" <<'EOF'
set timeout 180
spawn {*}$argv
expect "Result "
send "f\r"
expect "Why (optional): "
send "wrong answer\r"
expect eof
EOF
TERM=dumb expect "$sandbox/ask.exp" "$bin" with "${codex_exec[@]}" "Reply with the single word ROOT" >/dev/null
cnote=$(ls "$stream"/codex-*.md)
grep -q '^result: failure$' "$cnote" || fail "launcher did not mark failure"
grep -q '"why": "wrong answer"' "$cnote" || fail "why"
grep -q '"marked_by": "human"' "$cnote" || fail "marked_by"
ok "launcher asks after exit and records why"

# 3b. The session field is the way back.
grep -q '^session: harness with codex resume ' "$cnote" || fail "codex resume command in session"
ok "session holds the resume command"

# 4. harness mark and harness wip.
key=$(basename "$note" .md)
"$bin" wip | grep -q "${key:0:15}" || fail "wip does not list the claude session"
"$bin" mark success "${key#claude-}" >/dev/null
grep -q '^result: success$' "$note" || fail "mark"
"$bin" wip | grep -q "${key:0:15}" && fail "wip lists a marked session"
ok "mark by id prefix; wip lists only sessions in progress"

# mark and the launcher have started background summaries; wait for them.
for n in "$note" "$cnote"; do
  for _ in $(seq 60); do grep -q '"status": "\(done\|failed\)"' "$n" && break; sleep 2; done
done

# 5. The summary, when a key is given.
if [ -n "${HARNESS_OPENAI_API_KEY:-}" ]; then
  "$bin" summarize --pending >/dev/null || fail "summarize --pending"
  grep -q '"status": "done"' "$note" || fail "summary status"
  grep -q '"status": "done"' "$cnote" || fail "summary status of the codex note"
  grep -q '^title: .' "$note" || fail "summary title"
  grep -q '^## About$' "$note" || fail "summary sections under the English headings"
  grep -q '^\[\^template\]: \[\[Session v1\]\]$' "$note" || fail "template footnote"
  grep -q '"schema": "harness/session@1"' "$note" || fail "schema @2"
  grep -q '"fingerprint": "sha256:' "$note" || fail "summary fingerprint"
  grep -q '"reasoning": ' "$note" || fail "summary usage"
  grep -q '"contract": "session-summary@1"' "$note" || fail "prompt contract"
  grep -q '^> \[!' "$note" && fail "the pending line stayed in the note"
  ok "summary written through the API, with what it saw, used and cost"
else
  echo "skip - summary (no HARNESS_OPENAI_API_KEY)"
fi

# 6. A session resumed from inside another tracked session becomes its thread:
#    no question about it, and its own note stays as it was.
before=$(shasum "$note")
cat >"$work/resume.sh" <<EOF
#!/bin/sh
claude -p --resume ${key#claude-} --setting-sources local --settings "$sandbox/claude.json" --model claude-haiku-5-5 "Reply RESUMED" </dev/null
EOF
chmod +x "$work/resume.sh"
"$bin" with claude -p --setting-sources local --settings "$sandbox/claude.json" \
  --model claude-haiku-5-5 --dangerously-skip-permissions \
  "Run the shell command ./resume.sh and show its output." </dev/null >/dev/null
[ "$(shasum "$note")" = "$before" ] || fail "the resumed session's note changed"
outer=$(grep -l "\"ref\": \"$key\"" "$stream"/claude-*.md || true)
[ -n "$outer" ] && [ "$outer" != "$note" ] || fail "the resumed session is not a thread of the new root"
launch=$(ls -t "$sandbox/state/launches"/*.json | head -1)
grep -q "$key" "$launch" && fail "the resumed session became a root of the launch"
ok "nested --resume is a thread; its note is not touched"

# 7. Resumed through the command in session: the same note, asked again with
#    its current result as the default; Enter keeps it.
cat >"$sandbox/keep.exp" <<'EOF'
set timeout 180
spawn {*}$argv
expect "Result \\\[success\\\]"
send "\r"
expect eof
EOF
resume=$(sed -n 's/^session: //p' "$note")
case "$resume" in "harness with claude --resume "*) ;; *) fail "session is not a resume command: $resume" ;; esac
TERM=dumb expect "$sandbox/keep.exp" "$bin" with claude -p --resume "${resume##* }" --setting-sources local \
  --settings "$sandbox/claude.json" --model claude-haiku-5-5 "Reply AGAIN" >/dev/null
grep -q '^result: success$' "$note" || fail "the verdict changed on Enter"
[ "$(ls "$stream"/claude-*.md | wc -l)" -eq 2 ] || fail "the resumed session got a note of its own"
ok "a session resumed from its note lands in the same note and keeps its verdict"
