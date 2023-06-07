# shellcheck source=../git/core.bash  # @root
# shellcheck source=../utils/npm.bash # @consistent @lock

# Example: run docs npm ci
# Example: run docs npm i next@latest
#
# Example: run docs install|dev|build|start|publish|serve
# Example: run docs npm ci -- build -- start
# Example: run docs publish -- serve
docs() {
  pushd "$(@root)/docs" >/dev/null || exit 1
  trap 'popd >/dev/null' ERR

  if [[ ${#@} -eq 0 ]]; then
    set -- install -- publish -- serve
  fi

  local arg args=()
  for arg in "${@}"; do
    shift

    if [[ ${#args[@]} -eq 0 ]]; then
      case "${arg}" in
      install) if ! @consistent; then npm ci && @lock; fi ;;
      dev) npx --no-install next dev ;;
      build) npx --no-install next build ;;
      start) npx --no-install next start ;;
      # the static export Pages serves, for the public origin unless SITE_URL says otherwise
      publish) rm -rf dist/ && TARGET=static SITE_URL="${SITE_URL:-https://harness.octolab.org/}" npx --no-install next build ;;
      # dist/ as GitHub Pages answers it, at http://localhost:4173/
      serve) node "$(@root)/.github/scripts/site.mjs" serve dist ;;
      --) continue ;;
      *) args+=("${arg}") ;;
      esac
      continue
    fi

    if [[ "${arg}" == '--' ]]; then
      "${args[@]}"
      args=()
      continue
    fi
    args+=("${arg}")
  done
  if [[ ${#args[@]} -gt 0 ]]; then "${args[@]}"; fi

  popd >/dev/null || exit 1
}
