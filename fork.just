# ── fork-local dev workflow (not upstream) ──

# Sync with upstream and rebase local work onto it
pull:
    git fetch upstream --prune
    git pull --rebase --autostash upstream master

# Prepare the dev environment: build tools, git hooks, cached deps
setup:
    #!/usr/bin/env bash
    set -euo pipefail
    for tool in bun python3 zig; do
        command -v "$tool" >/dev/null || { echo "missing: $tool"; exit 1; }
    done
    # vendored libghostty-vt only builds against this exact zig; the build honours $ZIG
    [ "$("${ZIG:-zig}" version)" = "0.16.0" ] || echo "warning: zig $("${ZIG:-zig}" version), herdr expects 0.16.0 (set ZIG)"
    command -v cargo-nextest >/dev/null || cargo install cargo-nextest --locked
    just install-hooks
    cargo fetch --locked
    echo "setup done — run: just check"

# Build release and install to ~/.local/bin, archiving the current binary for rollback
install: build
    #!/usr/bin/env bash
    set -euo pipefail
    target="$HOME/.local/bin/herdr"
    mkdir -p "$HOME/.local/bin"
    if [ -x "$target" ]; then
        archive="$HOME/.local/share/herdr-versions/$("$target" --version | awk '{print $2}')"
        mkdir -p "$archive"
        cp "$target" "$archive/herdr"
        echo "archived current binary to $archive/herdr"
    fi
    install -m 755 target/release/herdr "$target"
    target/release/herdr --version
    echo "note: the running server keeps the old binary until: just restart"

# Swap the running server onto the installed binary, keeping every agent alive
restart:
    #!/usr/bin/env bash
    set -euo pipefail
    # the fds move to the new server before the old one exits, so a failure here
    # leaves the old server untouched rather than half-migrated
    if herdr server live-handoff; then
        exit 0
    fi
    echo "live handoff refused — the new binary could not take over." >&2
    echo "run 'herdr server stop' to restart the hard way; agents resume from their session but lose in-flight work." >&2
    exit 1

# Remove the locally installed binary and build artifacts
uninstall:
    #!/usr/bin/env bash
    set -euo pipefail
    read -r -p "remove ~/.local/bin/herdr and ./target? [y/N] " reply
    case "$reply" in [yY]*) ;; *) echo "aborted"; exit 0 ;; esac
    rm -f "$HOME/.local/bin/herdr"
    rm -rf target
    echo "removed installed binary and target/"

# Free disk space: the debug build output, plus worktrees and archived binaries picked with fzf
clean:
    #!/usr/bin/env bash
    set -euo pipefail
    if [ -d target/debug ]; then
        read -r -p "remove target/debug ($(du -sh target/debug | cut -f1))? [y/N] " reply
        case "$reply" in [yY]*) cargo clean --profile dev ;; *) echo "kept target/debug" ;; esac
    fi
    # first entry is the main checkout; the current tree is skipped so we never remove our own cwd
    here=$(git rev-parse --show-toplevel)
    worktrees=$(git worktree list --porcelain | sed -n 's/^worktree //p' | tail -n +2 | grep -vxF "$here" || true)
    if [ -n "$worktrees" ]; then
        command -v fzf >/dev/null || { echo "fzf not found, install it to prune worktrees: brew install fzf"; exit 1; }
        picked=$(while IFS= read -r wt; do printf '%s\t%s\t%s\n' "$(du -sh "$wt" | cut -f1)" "$wt" "$(git -C "$wt" branch --show-current)"; done <<< "$worktrees" | fzf --multi) || picked=""
        if [ -n "$picked" ]; then
            echo "$picked"
            read -r -p "remove these worktrees and their branches? [y/N] " reply
            case "$reply" in
                [yY]*)
                    # git refuses dirty worktrees and unmerged branches, so unsaved work survives a wrong pick
                    while IFS=$'\t' read -r _ wt branch; do
                        git worktree remove "$wt" || { echo "kept $wt"; continue; }
                        [ -z "$branch" ] || git branch -d "$branch" || echo "kept branch $branch"
                    done <<< "$picked"
                    ;;
                *) echo "kept worktrees" ;;
            esac
        fi
    fi
    archive="$HOME/.local/share/herdr-versions"
    [ -n "$(ls -A "$archive" 2>/dev/null)" ] || exit 0
    command -v fzf >/dev/null || { echo "fzf not found, install it to prune $archive: brew install fzf"; exit 1; }
    # esc or an empty pick keeps every archived binary
    picked=$(du -sh "$archive"/* | fzf --multi | cut -f2) || exit 0
    [ -n "$picked" ] || exit 0
    echo "$picked"
    read -r -p "remove these archived binaries? [y/N] " reply
    case "$reply" in [yY]*) ;; *) echo "aborted"; exit 0 ;; esac
    while IFS= read -r dir; do rm -rf "$dir"; done <<< "$picked"
    echo "removed archived binaries"
