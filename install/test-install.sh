#!/bin/sh
# Tests for install/install.sh. Runs the installer against a local fixture (no network).
# Usage: sh install/test-install.sh
set -eu

here=$(cd "$(dirname "$0")" && pwd)
installer="$here/install.sh"
work=$(mktemp -d 2>/dev/null || mktemp -d -t mandor-test)
trap 'rm -rf "$work"' EXIT INT TERM

fails=0
ok() { printf 'PASS %s\n' "$1"; }
bad() { printf 'FAIL %s\n' "$1"; fails=$((fails + 1)); }

# Fixture: a release folder that stands in for GitHub (MANDOR_INSTALL_FROM).
# Assets are named by their number, as the installer fetches "/assets/<n>" as file <n>.
fix="$work/fixture"
mkdir -p "$fix" "$work/pkg"
printf '#!/bin/sh\necho mandor\n' >"$work/pkg/mandor"
archive="mandor-cli-x86_64-unknown-linux-gnu.tar.xz"
tar -cf "$work/$archive" -C "$work/pkg" mandor
if command -v sha256sum >/dev/null 2>&1; then
    sum=$(sha256sum "$work/$archive" | awk '{print $1}')
else
    sum=$(shasum -a 256 "$work/$archive" | awk '{print $1}')
fi
printf '%s  %s\n' "$sum" "$archive" >"$work/archive.sha256"
cp "$work/$archive" "$fix/1"
cp "$work/archive.sha256" "$fix/2"
cat >"$fix/release.json" <<EOF
{
  "tag_name": "v0.0.0",
  "assets": [
    {
      "url": "https://api.github.com/repos/kele-dev/mandor-dev/releases/assets/1",
      "name": "$archive"
    },
    {
      "url": "https://api.github.com/repos/kele-dev/mandor-dev/releases/assets/2",
      "name": "$archive.sha256"
    }
  ]
}
EOF

# Stub uname so the installer thinks it runs on Linux x86_64.
stub="$work/stub"
mkdir -p "$stub"
cat >"$stub/uname" <<'EOF'
#!/bin/sh
case "$1" in -s) echo Linux ;; -m) echo x86_64 ;; esac
EOF
chmod 755 "$stub/uname"

# run_installer HOME SHELL DIR: runs install.sh with the fixture, returns its exit status.
run_installer() {
    (
        HOME="$1" SHELL="$2" MANDOR_INSTALL_DIR="$3"
        PATH="$stub:$PATH" MANDOR_INSTALL_FROM="$fix" GITHUB_TOKEN=unused NO_COLOR=1
        export HOME SHELL MANDOR_INSTALL_DIR PATH MANDOR_INSTALL_FROM GITHUB_TOKEN NO_COLOR
        sh "$installer" >/dev/null 2>&1
    )
}

# Case a: plain folder, bash profile line unchanged.
h="$work/a"
mkdir -p "$h"
expect_a="export PATH=\"$h/bin:\$PATH\""
if run_installer "$h" /bin/bash "$h/bin" && grep -qxF "$expect_a" "$h/.bashrc"; then
    ok "a: plain folder gives the same bash line"
else
    bad "a: plain folder gives the same bash line"
fi

# Case b: hostile folder name, sourcing the profile must run nothing and set PATH to the folder.
weird="sp 'q' \"dq\" \$HOME \$(touch canary) \`touch canary2\`"
h="$work/b"
wd="$work/b-cwd"
mkdir -p "$h" "$wd"
dir_b="$h/$weird"
if run_installer "$h" /bin/bash "$dir_b"; then
    p=$(cd "$wd" && HOME="$h" sh -c '. "$HOME/.bashrc" && printf %s "$PATH"') || p=""
    if [ ! -e "$wd/canary" ] && [ ! -e "$wd/canary2" ]; then
        ok "b: sourcing the profile runs no command"
    else
        bad "b: sourcing the profile runs no command"
    fi
    case "$p" in
        "$dir_b":*) ok "b: PATH starts with the literal folder" ;;
        *) bad "b: PATH starts with the literal folder" ;;
    esac
else
    bad "b: installer succeeds with a hostile folder name"
fi

# Case c: same folder for fish, only \ " and $ are escaped.
h="$work/c"
mkdir -p "$h"
expect_c="fish_add_path \"$h/sp 'q' \\\"dq\\\" \\\$HOME \\\$(touch canary) \`touch canary2\`\""
if run_installer "$h" /usr/bin/fish "$h/$weird" && grep -qxF "$expect_c" "$h/.config/fish/config.fish"; then
    ok "c: fish line escapes \" and \$ only"
else
    bad "c: fish line escapes \" and \$ only"
fi

# Case d: a second run must not add the line again.
if run_installer "$work/b" /bin/bash "$dir_b" &&
    [ "$(grep -c 'added by the mandor installer' "$work/b/.bashrc")" = 1 ]; then
    ok "d: second run does not add the line again"
else
    bad "d: second run does not add the line again"
fi

# Case e: a folder name with a line break is refused, nothing is created.
h="$work/e"
mkdir -p "$h"
nl="$work/e/with
break"
if run_installer "$h" /bin/bash "$nl"; then
    bad "e: installer refuses a line break in the folder"
elif [ -e "$nl" ] || [ -e "$h/.bashrc" ]; then
    bad "e: installer refuses a line break in the folder"
else
    ok "e: installer refuses a line break in the folder"
fi

if [ "$fails" -gt 0 ]; then
    printf '%s check(s) failed\n' "$fails"
    exit 1
fi
printf 'all checks passed\n'
