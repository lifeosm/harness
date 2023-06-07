// The words of the page, kept apart from its effects. Everything here is
// either true of Claude Code and Codex today or marked as planned: the CLI
// does not exist yet, so the page never tells anyone to install it.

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
    text: 'Run Claude Code or Codex as you always do. harness listens through their own hooks and changes nothing in how you work.',
  },
  {
    key: 'mark',
    title: 'Mark',
    text: 'Each session gets a status — done, wip or abandoned — and an outcome: success, partial or fail. No mark means wip, so nothing falls through.',
  },
  {
    key: 'trace',
    title: 'Trace',
    text: 'A cause turns a mark into a lesson: a missing or ignored rule, a weak prompt, a skill, a vague spec, the limit of the model.',
  },
  {
    key: 'tune',
    title: 'Tune',
    text: 'A weekly review groups the failures by cause and proposes a change to CLAUDE.md, AGENTS.md, a skill or a prompt. You approve each one.',
  },
  {
    key: 'measure',
    title: 'Measure',
    text: 'Every change gets an id. A few weeks later the success rate shows whether it helped, per project and per agent.',
  },
]

export const principles = [
  {
    title: 'Logs stay untouched',
    text: 'Transcripts stay exactly as Claude Code and Codex wrote them. Marks live in a store of their own, keyed by session.',
  },
  {
    title: 'One hook, two agents',
    text: 'Both expose SessionStart, Stop and SessionEnd. One command serves them; only the readers of their logs differ.',
  },
  {
    title: 'No questions mid-work',
    text: 'The end of a session never blocks. A verdict is one word, given when you choose to give it.',
  },
  {
    title: 'Local first',
    text: 'harness has no server. Marks and transcripts stay on your machine; a judge, if you want one, runs through an agent you already use.',
  },
  {
    title: 'Evidence over vibes',
    text: 'Git tells silence apart: a commit or a merged pull request is not a diff left alone for days.',
  },
  {
    title: 'You hold the pen',
    text: 'harness proposes changes to your rules and skills. It never rewrites them on its own.',
  },
]

export const engines = [
  {
    key: 'claude',
    name: 'Claude Code',
    rows: [
      ['sessions', '~/.claude/projects/<path>/<id>.jsonl'],
      ['resume', 'claude --resume <id>'],
      ['hooks', 'SessionStart · Stop · SessionEnd'],
      ['watch out', 'transcripts expire after 30 days by default'],
    ],
  },
  {
    key: 'codex',
    name: 'Codex',
    rows: [
      ['sessions', '~/.codex/sessions/YYYY/MM/DD/rollout-*.jsonl'],
      ['resume', 'codex resume <id>'],
      ['hooks', 'SessionStart · Stop · SessionEnd'],
      ['watch out', 'hooks run only after you trust them in /hooks'],
    ],
  },
]

export const record = [
  ['agent', 'codex'],
  ['session', '019a7f3e-…-e1c4'],
  ['task', 'landing · harness.octolab.org'],
  ['status', 'done'],
  ['outcome', 'partial'],
  ['cause', 'rule-ignored → AGENTS.md §2'],
  ['source', 'human · confidence 1.0'],
]

// A sketch of the planned command line, on made-up sessions.
export const terminal = [
  { cmd: 'harness wip' },
  { out: 'maintainer  release notes  2d  claude -r 4f1c' },
  { out: 'indexit     forum topics   5h  codex resume 019a' },
  { out: 'harness     landing page   1h  claude -r 9b2d' },
  { cmd: 'harness label 9b2d done success' },
  { out: '✓ landing page · done · success', tone: 'ok' },
  { cmd: 'harness review --week' },
  { out: '12 sessions · 7 success · 3 partial · 2 fail' },
  { out: 'rule-missing ×2 → AGENTS.md:', tone: 'warn' },
  { out: '  “run the tests before saying done”', tone: 'warn' },
  { out: 'accept? [y/N] y', tone: 'ok' },
]

export const phases = [
  { n: '00', title: 'Foundation', text: 'This site and the plan. Do one thing today: raise cleanupPeriodDays, so Claude Code keeps transcripts past 30 days.', state: 'now' },
  { n: '01', title: 'Core', text: 'A store of marks and readers for both logs: one list of the sessions of Claude Code and Codex.' },
  { n: '02', title: 'Hooks', text: 'One hook for both agents: wip by default at the end, a name on resume, a one-word verdict on request.' },
  { n: '03', title: 'WIP board', text: 'Every unfinished session across both agents, with its resume command — and the sessions a renamed folder lost.' },
  { n: '04', title: 'Auto marks', text: 'Layered signals: rejected edits and corrections, git state, then an opt-in daily judge for the rest, with its confidence.' },
  { n: '05', title: 'Review', text: 'A local queue to confirm marks in minutes a week, and the success rate per agent, project and cause.' },
  { n: '06', title: 'Self-improvement', text: 'Failures grouped by cause become proposed edits to rules, skills and prompts, each measured afterwards.' },
]

export const chain = [
  { key: 'lifeos', name: 'LifeOS', href: 'https://lifeos.company/', text: 'Software for the human side: a better place for your digital subconscious.' },
  { key: 'agentos', name: 'AgentOS', href: 'https://github.com/lifeosm/agentos', text: 'An operating system for agents, where you work with them as partners and colleagues. In early design.' },
  { key: 'harness', name: 'harness', href: 'https://github.com/lifeosm/harness', text: 'Where those colleagues learn from practice: real sessions in, better rules out. You are here.' },
]
