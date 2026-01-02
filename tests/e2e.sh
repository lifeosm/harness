#!/usr/bin/env bash
# End-to-end test of harness with the real Antigravity, Codex and Claude Code CLIs.
#
# Everything runs on temporary configs: a sandbox config, Logbook and state,
# workspace hooks for agy, hooks passed by `claude --settings` and `codex -c`, a fresh CODEX_HOME. Your settings, your
# Logbook and your hook trust are not touched. It spends a few cheap model
# calls (the default agy model, claude-haiku-5-5, gpt-6-luna low).
#
#   tests/e2e.sh                      # hooks, threads, the launcher question
#   HARNESS_OPENAI_API_KEY=… tests/e2e.sh   # and the summary through the API
#
# Needs: signed-in agy, claude, codex, expect, a built target/debug/harness.

set -euo pipefail
unset HARNESS_TOKEN HARNESS_PARENT CLAUDE_CODE_SESSION_ID CODEX_THREAD_ID CODEX_SESSION_ID
unset ANTIGRAVITY_CONVERSATION_ID ANTIGRAVITY_ROOT_CONVERSATION_ID
agy login --status >/dev/null || { echo "Sign in to agy before testing." >&2; exit 1; }
printf 'agy %s, %s, %s\n' "$(agy --version)" "$(codex --version)" "$(claude --version)"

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

# The tags of a Claude note's transcript, one per line, as harness appended them.
tags() {
  local t
  t=$(sed -n 's/^  "transcript": "\(.*\)",*$/\1/p' "$1" | head -1)
  grep '"type":"tag"' "${t/#\~/$HOME}" | sed 's/.*"tag":"\([^"]*\)".*/\1/'
}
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

# 0. hooks install and uninstall on files of their own: an install keeps the
# harness handler where it stands and a foreign hook after it, a reinstall
# writes nothing, a symlink stays one.
hk=$sandbox/hk
hooks_env=(env HARNESS_AGY_HOOKS="$hk/agy.json" HARNESS_STATE="$hk/state" HARNESS_CLAUDE_SETTINGS="$hk/claude.json" HARNESS_CODEX_HOOKS="$hk/codex-link.json")
mkdir -p "$hk"
printf '{"hooks":{"Stop":[{"hooks":[{"type":"command","command":"%s hook codex","timeout":10,"statusMessage":"LifeOS Harness"}]},{"hooks":[{"type":"command","command":"/x/other"}]}]}}\n' "$bin" >"$hk/codex.json"
ln -s codex.json "$hk/codex-link.json"
"${hooks_env[@]}" "$bin" hooks install >/dev/null || fail "hooks install"
first=$(cat "$hk/agy.json" "$hk/claude.json" "$hk/codex.json")
mkdir -p "$work/.agents"
cp "$hk/agy.json" "$work/.agents/hooks.json"
copies=$(ls "$hk/state/backups" | wc -l)
out=$("${hooks_env[@]}" "$bin" hooks install) || fail "hooks install again"
grep -q 'hooks    unchanged  Codex' <<<"$out" || fail "a reinstall is not unchanged"
[ "$(cat "$hk/agy.json" "$hk/claude.json" "$hk/codex.json")" = "$first" ] || fail "a reinstall rewrote a file"
[ "$(ls "$hk/state/backups" | wc -l)" -eq "$copies" ] || fail "a reinstall made a backup"
[ -L "$hk/codex-link.json" ] || fail "the symlinked settings file became a regular file"
python3 - "$hk/codex.json" "$bin hook codex" <<'EOP' || fail "a hook moved"
import json, sys
stop = json.load(open(sys.argv[1]))["hooks"]["Stop"]
assert stop[0]["hooks"][0]["command"] == sys.argv[2], stop
assert stop[1]["hooks"][0]["command"] == "/x/other", stop
EOP
out=$("${hooks_env[@]}" "$bin" hooks status) || fail "hooks status"
grep -q 'codex-link.json: SessionStart, Stop, SubagentStart$' <<<"$out" || fail "hooks status: $out"
"${hooks_env[@]}" "$bin" hooks uninstall >/dev/null || fail "hooks uninstall"
out=$("${hooks_env[@]}" "$bin" hooks status) || fail "hooks status"
[ "$(grep -c ': none$' <<<"$out")" -eq 3 ] || fail "hooks left after uninstall: $out"
# A reader that is gone ends the output quietly, as for any Unix tool.
python3 - "$bin" <<'EOP' || fail "a closed pipe is not a quiet end"
import os, signal, subprocess, sys
r, w = os.pipe()
os.close(r)
p = subprocess.run([sys.argv[1], "hooks", "status"], stdout=w, stderr=subprocess.PIPE)
assert p.returncode == -signal.SIGPIPE and not p.stderr, (p.returncode, p.stderr)
EOP
ok "hooks install in place, write nothing when unchanged and uninstall cleanly"

# 0b. A SIGTERM at the question ends harness with the agent's exit code and
# leaves the note as it was; a stand-in agent calls the hooks.
mkdir -p "$sandbox/fake"
cat >"$sandbox/fake/claude" <<EOF
#!/bin/sh
id=0b0b0b0b-1111-2222-3333-444444444444
t=$sandbox/fake/\$id.jsonl
printf '%s\n' '{"type":"user","message":{"role":"user","content":"hi"}}' >"\$t"
printf '{"session_id":"%s","hook_event_name":"SessionStart","source":"startup","cwd":"%s","transcript_path":"%s"}' "\$id" "\$PWD" "\$t" | "$bin" hook claude
printf '{"session_id":"%s","hook_event_name":"Stop","cwd":"%s","transcript_path":"%s"}' "\$id" "\$PWD" "\$t" | "$bin" hook claude
exit 7
EOF
chmod +x "$sandbox/fake/claude"
cat >"$sandbox/term.exp" <<'EOF'
set timeout 30
spawn {*}$argv
expect "Result "
exec kill -TERM [exp_pid]
expect eof
lassign [wait] pid spawnid os_error value
exit $value
EOF
code=0
(cd "$work" && HARNESS_STATE="$sandbox/state-0b" PATH="$sandbox/fake:$PATH" TERM=dumb expect "$sandbox/term.exp" "$bin" with claude >"$sandbox/tty") || code=$?
[ "$(grep -c 'Time to declaude.*https://harness.octolab.org/declaude/' "$sandbox/tty")" -eq 1 ] || fail "TTY warning"
[ "$code" -eq 7 ] || fail "SIGTERM at the question: exit $code, not the agent's 7"
grep -q '"marked_at": null' "$stream"/claude-0b0b0b0b-*.md || fail "SIGTERM at the question changed the note"
rm -f "$stream"/claude-0b0b0b0b-*.md
ok "a SIGTERM at the question keeps the agent's exit code and the note"

# 0c. A launch whose agent has no harness hooks says why it recorded nothing,
# and keeps the agent's exit code.
err=$(HARNESS_STATE="$sandbox/state-0c" HARNESS_CLAUDE_SETTINGS="$sandbox/no-hooks.json" "$bin" with claude -p \
  --setting-sources local --model claude-haiku-5-5 "Reply OK" </dev/null 2>&1 >/dev/null) || fail "a launch without hooks failed"
[ "$(grep -c 'Time to declaude.*https://harness.octolab.org/declaude/' <<<"$err")" -eq 1 ] || fail "print warning"
grep -q 'no session linked to this launch of Claude Code: the hooks of Claude Code are not installed' <<<"$err" ||
  fail "no line for a launch without hooks: $err"
ok "a launch without hooks says why it recorded no session"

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
[ "$(tags "$note")" = wip ] || fail "no card, yet the tag follows the note: got '$(tags "$note")'"
ok "the launcher tags the Claude session with its verdict"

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
grep -q "${key:0:15}" <<<"$("$bin" wip)" || fail "wip does not list the claude session"
"$bin" mark success "${key#claude-}" >/dev/null
grep -q '^result: success$' "$note" || fail "mark"
[ "$(tags "$note" | tail -1)" = success ] || fail "mark did not replace harness's own tag"
grep -q "${key:0:15}" <<<"$("$bin" wip)" && fail "wip lists a marked session"
ok "mark by id prefix; wip lists only sessions in progress"

# mark and the launcher have started background summaries; wait for them.
for n in "$note" "$cnote"; do
  for _ in $(seq 60); do grep -q '"status": "\(done\|failed\)"' "$n" && break; sleep 2; done
done

# 5. The summary, when a key is given.
if "$bin" key status | grep -E '^openai: (keychain|environment)$' >/dev/null; then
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
  echo "skip - summary (no OpenAI key)"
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
# A resumed Claude stamps the tag it adopted again; only the last one counts.
[ "$(tags "$note" | tail -1)" = success ] || fail "the tag is not the verdict kept"
[ "$(ls "$stream"/claude-*.md | wc -l)" -eq 2 ] || fail "the resumed session got a note of its own"
ok "a session resumed from its note lands in the same note and keeps its verdict"

# 8. agy reads workspace hooks in this directory only. Keep the real sign-in
# and set trust for this invocation alone. Its own conversation history, like
# Claude's, remains available for resume.
agy_args=(--settings "{\"trustedWorkspaces\":[\"$(pwd -P)\"]}" --print-timeout 90s)
printf 'Answer briefly.\n' >"$work/GEMINI.md"
"$bin" with agy "${agy_args[@]}" --output-format json -p "Reply only LIME" </dev/null >"$sandbox/agy.out" 2>"$sandbox/agy.err" || fail "agy print"
[ ! -s "$sandbox/agy.err" ] || fail "unexpected stderr from agy: $(cat "$sandbox/agy.err")"
id=$(python3 -c 'import json,sys; print(json.load(sys.stdin)["conversation_id"])' <"$sandbox/agy.out")
anote="$stream/agy-$id.md"
grep -q "^session: harness with agy --conversation $id$" "$anote" || fail "agy resume command"
grep -q '^result: wip' "$anote" || fail "agy default verdict"
grep -q 'GEMINI.md": "sha256:' "$anote" || fail "agy rules"
grep -q '"model": ".' "$anote" || fail "agy model"
grep -q "agy-${id:0:8}" <<<"$("$bin" wip)" || fail "agy wip"
uid=$(grep '^uid:' "$anote")
TERM=dumb expect "$sandbox/ask.exp" "$bin" with agy "${agy_args[@]}" --conversation "$id" -p "Reply only MINT" >"$sandbox/agy.tty"
grep -q '^result: failure' "$anote" && grep -q '"why": "wrong answer"' "$anote" || fail "agy failure"
[ "$(grep '^uid:' "$anote")" = "$uid" ] && [ "$(ls "$stream"/agy-*.md | wc -l)" -eq 1 ] || fail "agy resume created a new note"
"$bin" mark wip "agy -r $id" >/dev/null
"$bin" mark success "agy --resume $id" >/dev/null
grep -q '^result: success' "$anote" || fail "agy mark"
if "$bin" key status | grep -E '^openai: (keychain|environment)$' >/dev/null; then
  for _ in $(seq 60); do grep -q '"status": "done"' "$anote" && break; sleep 2; done
  grep -q '"status": "done"' "$anote" && grep -q '"turns": 4' "$anote" || fail "agy summary"
fi
ok "Antigravity print, workspace rules, resume, failure reason, mark by alias and summary when configured"
