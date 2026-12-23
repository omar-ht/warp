#!/usr/bin/env bash
# install.sh: set up the command-line tools of the Warp fork for one user.
#
# It links the scripts of custom/ into ~/.local/bin, and copies each example
# settings file when you do not have that file yet. It never replaces your files.
#
#   custom/install.sh                         the tools and the settings files
#   custom/install.sh --with-terraform-guard  also put the prod guard in front
#                                             of terraform (~/.local/bin/terraform)
#   custom/install.sh --with-db-backup        also add the daily tab database copy
#                                             to ~/.zshrc
#   custom/install.sh --with-weekly-sync      also run the upstream sync each
#                                             Saturday (for the fork maintainer)
#   custom/install.sh --uninstall             remove the links and the hooks
#                                             (your settings files stay)
#
# Set BIN_DIR to link somewhere else than ~/.local/bin.

set -euo pipefail

CUSTOM="$(cd "$(dirname "$0")" && pwd -P)"
BIN_DIR="${BIN_DIR:-$HOME/.local/bin}"
CONFIG="$HOME/.config"

# "link name" "script in custom/"
TOOLS=(
  "morning-brief morning-brief/morning-brief"
  "warp-jira-chip prompt-chips/warp-jira-chip"
  "warp-pr-chip prompt-chips/warp-pr-chip"
  "warp-aws-chip prompt-chips/warp-aws-chip"
  "warp-gh-account-chip prompt-chips/warp-gh-account-chip"
  "warp-layout layouts/warp-layout"
  "warp-archive archive/warp-archive"
  "warp-db-backup db-backup/warp-db-backup"
  "warp-upstream-sync upstream-sync/warp-upstream-sync"
)

# "example in custom/" "settings file"
SETTINGS=(
  "morning-brief/config.example.sh $CONFIG/morning-brief/config.sh"
  "prompt-chips/jira.example.sh $CONFIG/warp-fork/jira.sh"
  "prompt-chips/github-accounts.example.sh $CONFIG/warp-fork/github-accounts.sh"
  "prod-guard/prod-guard.example.sh $CONFIG/warp-fork/prod-guard.sh"
)

with_guard=0 with_backup=0 with_sync=0 uninstall=0
for arg in "$@"; do
  case "$arg" in
    --with-terraform-guard) with_guard=1 ;;
    --with-db-backup) with_backup=1 ;;
    --with-weekly-sync) with_sync=1 ;;
    --uninstall) uninstall=1 ;;
    -h | --help)
      sed -n '2,17p' "$0" | sed 's/^# \{0,1\}//'
      exit 0
      ;;
    *)
      echo "install.sh: unknown option $arg" >&2
      exit 1
      ;;
  esac
done

# Links BIN_DIR/name to custom/script. A file that is not our link stays.
link() {
  local target="$CUSTOM/$2" dest="$BIN_DIR/$1"
  chmod +x "$target"
  if [[ -e "$dest" || -L "$dest" ]]; then
    if [[ -L "$dest" && "$(readlink "$dest")" == "$target" ]]; then
      echo "  ok      $dest"
      return
    fi
    if [[ ! -L "$dest" ]] || [[ "$(readlink "$dest")" != "$CUSTOM"/* ]]; then
      echo "  SKIP    $dest exists and is not a link to this fork. Remove it, then run again."
      return
    fi
  fi
  ln -sfn "$target" "$dest"
  echo "  linked  $dest"
}

unlink_ours() {
  local dest="$BIN_DIR/$1"
  if [[ -L "$dest" && "$(readlink "$dest")" == "$CUSTOM"/* ]]; then
    rm -f "$dest"
    echo "  removed $dest"
  fi
}

if [[ "$uninstall" -eq 1 ]]; then
  echo "Removing the links:"
  for entry in "${TOOLS[@]}"; do
    unlink_ours "${entry%% *}"
  done
  unlink_ours terraform
  "$CUSTOM/db-backup/warp-db-backup" uninstall || true
  if [[ -f "$HOME/Library/LaunchAgents/dev.warp-fork.upstream-sync.plist" ]]; then
    "$CUSTOM/upstream-sync/warp-upstream-sync" uninstall || true
  fi
  echo "Your settings files in $CONFIG stay."
  exit 0
fi

mkdir -p "$BIN_DIR"
echo "Linking the tools into $BIN_DIR:"
for entry in "${TOOLS[@]}"; do
  link "${entry%% *}" "${entry#* }"
done
if [[ "$with_guard" -eq 1 ]]; then
  link terraform prod-guard/terraform-guard
fi

echo "Settings files:"
for entry in "${SETTINGS[@]}"; do
  example="$CUSTOM/${entry%% *}"
  dest="${entry#* }"
  if [[ -e "$dest" ]]; then
    echo "  ok      $dest (yours, not changed)"
  else
    mkdir -p "$(dirname "$dest")"
    cp "$example" "$dest"
    chmod 600 "$dest"
    echo "  copied  $dest (edit it)"
  fi
done
roots="$CONFIG/warp-fork/git-roots"
if [[ ! -e "$roots" ]]; then
  mkdir -p "$(dirname "$roots")"
  printf '# The Git repos panel scans each folder below for git repos. One folder on each line.\n~/code\n' >"$roots"
  echo "  copied  $roots (edit it)"
else
  echo "  ok      $roots (yours, not changed)"
fi

if [[ "$with_backup" -eq 1 ]]; then
  echo "Daily tab database copy:"
  "$CUSTOM/db-backup/warp-db-backup" install | sed 's/^/  /'
fi
if [[ "$with_sync" -eq 1 ]]; then
  echo "Weekly upstream sync:"
  "$CUSTOM/upstream-sync/warp-upstream-sync" install | sed 's/^/  /'
fi

case ":$PATH:" in
  *":$BIN_DIR:"*) ;;
  *)
    echo
    echo "WARNING: $BIN_DIR is not in your PATH. Add this line to ~/.zshrc:"
    echo "  export PATH=\"$BIN_DIR:\$PATH\""
    ;;
esac

if [[ "$with_guard" -eq 1 ]]; then
  # The guard works only when BIN_DIR comes before the real terraform in PATH.
  real="$(PATH="${PATH//$BIN_DIR:/}" command -v terraform || true)"
  first="$(command -v terraform || true)"
  if [[ -n "$real" && "$first" != "$BIN_DIR/terraform" ]]; then
    echo
    echo "WARNING: $first comes before the guard in PATH. Put $BIN_DIR first in PATH."
  fi
fi

echo
echo "Done. Next steps are in custom/README.md."
