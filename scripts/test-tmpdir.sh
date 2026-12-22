#!/bin/sh
# Cargo's test runner on unix (`.cargo/config.toml`, `[target.'cfg(unix)']`):
# gives each test binary a TMPDIR of its own and removes it when the binary
# ends, whether it passed, failed or was killed. So a test needs no cleanup of
# its own, and a directory that cannot be removed fails the run.
#
# The same file is in greenbelay, relais, greengate, greenspotter and
# greenrack: change one, copy it to the others.
#
# usage: test-tmpdir.sh <binary> [args...]

case $1 in
    */deps/* | */rustdoctest*) ;;
    *) exec "$@" ;; # `cargo run`: not a test
esac

root=${TMPDIR:-/tmp}
root=${root%/}
# A unix socket path has a limit of 104 bytes on macOS, and the per-user
# default takes half of it. A TMPDIR someone chose is kept: it can name the
# volume the tests need.
case $root in
    /var/folders/* | /private/var/folders/*) root=/tmp ;;
esac

# Named by host and pid: containers can share a volume and not see each
# other's processes. 15 bytes at most, for the same socket limit.
host=$(($(uname -n | cksum | cut -d' ' -f1) % 100000))
own=$root/c$host.$$

# Removes $1, whatever its permissions. Retried: a process the test left
# running may still be writing there.
remove() {
    for pause in 0 0.2 1 3; do
        sleep "$pause"
        rm -rf "$1" 2> /dev/null
        [ -e "$1" ] || return 0
        [ "$pause" != 0.2 ] || echo "test-tmpdir: still removing $1" >&2
        chmod -R u+rwx "$1" 2> /dev/null
    done
    return 1
}

# What a run killed together with this script left.
for old in "$root/c$host".*; do
    pid=${old##*.}
    case $pid in '' | *[!0-9]*) continue ;; esac
    # Only when the kernel says the pid is gone: a sandbox answers "not
    # permitted" for a live one.
    case $(LC_ALL=C kill -0 "$pid" 2>&1) in
        *'o such process'*) remove "$old" || echo "test-tmpdir: cannot remove $old, left by a killed run" >&2 ;;
    esac
done

if ! { remove "$own" && mkdir -m 700 "$own"; }; then
    echo "test-tmpdir: cannot create $own; check that $root exists and is writable" >&2
    exit 1
fi

# A signal sent to the group ends the binary; this script stays to clean up.
trap : HUP INT TERM
TMPDIR=$own "$@"
rc=$?

if ! remove "$own"; then
    echo "test-tmpdir: the tests exited $rc, but $own cannot be removed." >&2
    echo "test-tmpdir: \`lsof +D $own\` shows what holds it. It contains:" >&2
    find "$own" 2> /dev/null | head -n 10 >&2
    [ "$rc" -ne 0 ] || rc=1
fi
exit "$rc"
