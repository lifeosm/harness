// Gate validation and owner commands from octomation/brew-action v0.3.0
// (scripts/gate.mjs). Keep them in sync with the pin in cd.yml.

export const VARIABLE = 'PUB_BREW'

// FORM is the form of the gate, as the messages name it.
export const FORM = '{"<repository id>": "owner/repo"}'

const ID = /^[1-9][0-9]*$/
const OWNER_REPO = /^[A-Za-z0-9_.-]+\/[A-Za-z0-9_.-]+$/

// isId tells whether a key of the gate is a repository id: decimal, no
// leading zero, a safe integer.
export const isId = (key) => ID.test(key) && Number.isSafeInteger(Number(key))

// registryOf parses the value of the variable: { registry } or { error }.
// It fails closed: anything but an object of id to owner/repo is an error.
export function registryOf(value) {
  // the messages are fixed: a parser message, a key or a value from the
  // registry would reach the public log
  let registry
  try {
    registry = JSON.parse(value)
  } catch {
    return { error: `${VARIABLE} is not valid JSON` }
  }
  if (!registry || typeof registry !== 'object' || Array.isArray(registry)) return { error: `${VARIABLE} is not a JSON object; the gate is ${FORM}` }
  // the keys first: a gate of the earlier form, package name to id, fails here
  if (!Object.keys(registry).every(isId)) return { error: `${VARIABLE}: a key is not a repository id; the gate is ${FORM}` }
  if (!Object.values(registry).every((v) => typeof v === 'string' && OWNER_REPO.test(v))) {
    return { error: `${VARIABLE}: a value is not an owner/repo string; the gate is ${FORM}` }
  }
  return { registry }
}

// decide answers from the registry: { admitted }, and stale when the value
// of the key does not name the repository as it is now. Only the id decides.
export function decide(registry, { repositoryId, repository }) {
  const key = String(repositoryId)
  if (!Object.hasOwn(registry, key)) return { admitted: false }
  return { admitted: true, stale: registry[key].toLowerCase() !== String(repository).toLowerCase() }
}

// registration is the command that admits a repository: read the registry,
// add the pair id → owner/repo, write the value back, and read it again to
// show the key is there after the write. Run for a repository that is
// admitted already, it brings the value up to date. The read-back does not
// make two edits at once safe: GitHub has no conditional write, so one owner
// edits the registry at a time. Every step must succeed before the next: an
// empty read never overwrites the registry, and the write changes the value
// alone, so the taps the variable is shared with stay as they are. first
// creates the variable with the pair, shared with this tap, and only when
// the organization has none, which only a 404 tells: it never overwrites one
// the tap can't see, nor one a failed read hid.
// FORM_GUARD is the jq condition the value must meet before a command edits
// it: an object of repository id to a string. A value of another form, the
// earlier one of names included, or null, stops the command before the write.
export const FORM_GUARD = 'type == "object" and (keys | all(test("^[1-9][0-9]*$"))) and all(.[]; type == "string")'
export const FORM_ERROR = `error("${VARIABLE} is not in the form {\\"<repository id>\\": \\"owner/repo\\"}")`

export function registration({ catalog, repository, first = false }) {
  const [org, repo] = catalog.split('/')
  const id = `id="$(gh api repos/${repository} -q .id)"`
  const check = `gh variable get ${VARIABLE} --org ${org} | jq -e --arg id "$id" '.[$id] != null'`
  if (first) {
    return (
      `gh api orgs/${org}/actions/variables/${VARIABLE} 2>&1 >/dev/null | grep -q 'HTTP 404' && ${id} ` +
      `&& v="$(jq -cn --arg id "$id" --arg r ${repository} '{($id): $r}')" ` +
      `&& gh variable set ${VARIABLE} --org ${org} --visibility selected --repos ${repo} --body "$v" && ${check}`
    )
  }
  return (
    `${id} && v="$(gh variable get ${VARIABLE} --org ${org})" ` +
    `&& v="$(printf '%s' "$v" | jq -ce --arg id "$id" --arg r ${repository} 'if ${FORM_GUARD} then . + {($id): $r} else ${FORM_ERROR} end')" ` +
    `&& gh api -X PATCH orgs/${org}/actions/variables/${VARIABLE} -f value="$v" >/dev/null && ${check}`
  )
}

// sharing is the command that shares the organization's variable with one
// more tap, when its visibility is selected.
export function sharing({ catalog }) {
  const org = catalog.split('/')[0]
  return `gh api -X PUT orgs/${org}/actions/variables/${VARIABLE}/repositories/$(gh api repos/${catalog} -q .id)`
}
