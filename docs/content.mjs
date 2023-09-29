// The words of the page, kept apart from its effects. Everything here is
// either true of Claude Code, Codex and harness v0.2.3 today, or marked as
// planned: v0.2.3 marks sessions, keeps notes and tags Claude sessions with
// the verdict, nothing more.

export const signals = [
  'edit rejected',
  'interrupted: “no, use the other flag”',
  'tests green',
  'commit 4f1c9e2',
  'pull request merged',
  'diff idle for 3 days',
  'error pasted twice',
  'wip by default',
  'cause: rule-missing',
  'AGENTS.md · proposal #12',
  'success rate per cause',
  'session resumed',
]

export const problems = [
  {
    code: 'ERR_SESSION_LOST',
    title: 'Sessions vanish',
    text: 'Claude Code deletes transcripts after 30 days unless told otherwise, and renaming a project folder orphans its sessions. Unfinished work disappears quietly.',
  },
  {
    code: 'ERR_SILENT_SUCCESS',
    title: 'Success is silent',
    text: 'When an agent gets it right, people simply move on. Silence is not a verdict, so nothing ever tells your setup what worked.',
  },
  {
    code: 'ERR_RULES_BY_FEEL',
    title: 'Rules grow by feel',
    text: 'CLAUDE.md and AGENTS.md change after the session that annoyed you most, not after the evidence of a month of work.',
  },
]

export const loop = [
  {
    key: 'work',
    title: 'Work',
    text: 'Start Claude Code or Codex through harness with, flags and all. Their own hooks note the session; nothing else changes in how you work.',
  },
  {
    key: 'mark',
    title: 'Mark',
    text: 'When the agent exits, harness asks in the same terminal: success, failure or wip. Enter keeps the verdict the session has, wip when it is new, so nothing falls through. The session becomes a note in your Logbook.',
  },
  {
    key: 'trace',
    title: 'Trace',
    text: 'Planned. A cause turns a mark into a lesson: a missing or ignored rule, a weak prompt, a skill, a vague spec, the limit of the model.',
  },
  {
    key: 'tune',
    title: 'Tune',
    text: 'Planned. A weekly review groups the failures by cause and proposes a change to CLAUDE.md, AGENTS.md, a skill or a prompt. You approve each one.',
  },
  {
    key: 'measure',
    title: 'Measure',
    text: 'Planned. Every change gets an id. A few weeks later the success rate shows whether it helped, per project and per agent.',
  },
]

export const principles = [
  {
    title: 'Logs stay intact',
    text: 'Transcripts stay as Claude Code and Codex wrote them; harness only appends the session tag to a Claude Code transcript, and one line in the config turns that off. Marks live in notes of their own, one per session, in your Logbook.',
  },
  {
    title: 'One hook, two agents',
    text: 'Both expose SessionStart, Stop and SubagentStart. One command serves them; only the readers of their logs differ.',
  },
  {
    title: 'No questions mid-work',
    text: 'The question comes after the agent exits, never in the middle of work. A verdict is one word, and Esc skips it.',
  },
  {
    title: 'Local first',
    text: 'harness has no server; notes and transcripts stay on your machine. Only the dialogue of a session you marked goes to the OpenAI or Anthropic API for its summary, which they do not train on.',
  },
  {
    title: 'Evidence over vibes',
    text: 'Planned. Git tells silence apart: a commit or a merged pull request is not a diff left alone for days.',
  },
  {
    title: 'You hold the pen',
    text: 'Planned. harness proposes changes to your rules and skills. It never rewrites them on its own.',
  },
]

export const engines = [
  {
    key: 'claude',
    name: 'Claude Code',
    rows: [
      ['sessions', '~/.claude/projects/<path>/<id>.jsonl'],
      ['resume', 'claude --resume <id>'],
      ['hooks', 'SessionStart · Stop · SubagentStart'],
      ['watch out', 'transcripts expire after 30 days by default'],
    ],
  },
  {
    key: 'codex',
    name: 'Codex',
    rows: [
      ['sessions', '~/.codex/sessions/YYYY/MM/DD/rollout-*.jsonl'],
      ['resume', 'codex resume <id>'],
      ['hooks', 'SessionStart · Stop · SubagentStart'],
      ['watch out', 'hooks run only after you trust them in /hooks'],
    ],
  },
]

// A note of v0.2.3, on a made-up session.
export const record = [
  ['session', 'harness with codex resume 019a7f3e-…-e1c4'],
  ['title', 'go.octolab.org hub'],
  ['project', '@Development://hub'],
  ['result', 'failure'],
  ['why', 'the tests were not run'],
  ['threads', '2 · subagent, codex exec'],
  ['summary', 'gpt-6-luna · store: false · 58k in, 1.9k out'],
]

// The command line of v0.2.3, on made-up sessions: what the verdict card
// and the summary leave in the scrollback.
export const terminal = [
  { cmd: 'harness with codex' },
  { out: '… the session, as without harness …' },
  { out: '◢ harness · ✘ failure · go.octolab.org hub · saved', tone: 'warn' },
  { out: '┗ why: the tests were not run', tone: 'warn' },
  { out: 'harness with codex resume 019a7f3e-5c2d-7b41-9e0a-3d6f8b2ce1c4' },
  { out: '◢ harness · ✘ failure · go.octolab.org hub' },
  { out: '┃ summary written in 1:12 · 58k in, 1.9k out', tone: 'ok' },
  { out: '┗ ~/Reflection/Logbook/1. Stream/codex-019a7f3e-5c2d-7b41-9e0a-3d6f8b2ce1c4.md' },
  { cmd: 'harness wip' },
  { out: '2026-11-28 17:10    claude-9b2d41f0  @Development://harness' },
  { out: '2026-11-27 21:42  · codex-01a2c8e7   @Mindset' },
  { cmd: 'harness mark success 9b2d' },
  { out: 'claude-9b2d41f0-…: success', tone: 'ok' },
]

export const phases = [
  { n: '00', title: 'Foundation', text: 'This site and the plan. Do one thing today: raise cleanupPeriodDays, so Claude Code keeps transcripts past 30 days.' },
  { n: '01', title: 'Core', text: 'Shipped in v0.1.0: a note per session in your Logbook, with your verdict, the context a review needs and a short summary.' },
  { n: '02', title: 'Hooks', text: 'Shipped in v0.1.0: one hook for both agents, inert until a session starts through harness with, which asks for the verdict when the agent exits.' },
  { n: '03', title: 'WIP board', text: 'harness wip lists the sessions in progress, and since v0.2.0 every note keeps the command that resumes it. Next: the sessions a renamed folder lost.', state: 'now' },
  { n: '04', title: 'Auto marks', text: 'Layered signals: rejected edits and corrections, git state, then an opt-in daily judge for the rest, with its confidence.' },
  { n: '05', title: 'Review', text: 'A local queue to confirm marks in minutes a week, and the success rate per agent, project and cause.' },
  { n: '06', title: 'Self-improvement', text: 'Failures grouped by cause become proposed edits to rules, skills and prompts, each measured afterwards.' },
]

export const chain = [
  { key: 'lifeos', name: 'LifeOS', href: 'https://lifeos.company/', text: 'Software for the human side: a better place for your digital subconscious.' },
  { key: 'agentos', name: 'AgentOS', href: 'https://github.com/lifeosm/agentos', text: 'An operating system for agents, where you work with them as partners and colleagues. In early design.' },
  { key: 'harness', name: 'harness', href: 'https://github.com/lifeosm/harness', text: 'Where those colleagues learn from practice: real sessions in, better rules out. You are here.' },
]
