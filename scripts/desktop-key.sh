#!/bin/sh
# Bind a desktop-wide key to dictation, so it starts and stops a dictation while
# any window has focus, Herdr's included.
#
#   desktop-key.sh [--toggle] KEY...     bind KEY; `copilot` is the Copilot key
#   desktop-key.sh --test                wait 30 s for a press, and say whether it arrived
#   desktop-key.sh --status              show what is bound
#   desktop-key.sh --remove              remove what this script bound
#
# Nothing is bound unless a key is named. KEY is in GNOME's notation: F9, Pause,
# '<Super>d', '<Ctrl><Alt>space'. The key runs
# the toggle-send action, which presses Enter once the words land; --toggle binds
# the plain toggle instead.
#
# Writing the shortcut needs GNOME; elsewhere this prints the command to bind.
# The binary itself never touches the desktop, so it starts only what Herdr does.
set -eu

plugin=abhishekrana.dictate
here=$(cd "$(dirname "$0")" && pwd)
bin="$here/../target/release/herdr-dictate"

# The Copilot key sends Shift+Super+F23 on every keyboard that has one. Older
# xkeyboard-config names F23 XF86TouchpadOff, newer releases F23, so both are
# bound and whichever this system produces fires.
copilot="<Shift><Super>XF86TouchpadOff <Shift><Super>F23"

schema=org.gnome.settings-daemon.plugins.media-keys
base=/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings
# Entries this script owns; anything else in the list is the user's.
prefix=$base/abhishekrana-dictate-

gnome() {
    command -v gsettings >/dev/null 2>&1 &&
        gsettings list-keys "$schema" >/dev/null 2>&1 &&
        case "${XDG_CURRENT_DESKTOP:-}" in *GNOME*) true ;; *) false ;; esac
}

# The custom shortcut paths, one per line. gsettings prints "@as []" when empty.
paths() {
    gsettings get "$schema" custom-keybindings | tr -d "[],'@" | sed 's/^as//' | tr ' ' '\n' | sed '/^$/d'
}

field() {
    gsettings get "$schema.custom-keybinding:$1" "$2" | sed "s/^'//; s/'$//"
}

set_paths() {
    if [ $# -eq 0 ]; then
        gsettings set "$schema" custom-keybindings "@as []"
        return
    fi
    list=$(printf "'%s', " "$@" | sed 's/, $//')
    gsettings set "$schema" custom-keybindings "[$list]"
}

status() {
    found=
    for p in $(paths); do
        case "$(field "$p" command)" in
        *"$plugin."*)
            found=1
            echo "$(field "$p" binding)  $(field "$p" name)  [$p]"
            ;;
        esac
    done
    [ -n "$found" ] || echo "no desktop key runs a $plugin action"
}

remove() {
    keep=
    for p in $(paths); do
        case "$p" in
        "$prefix"*) gsettings reset-recursively "$schema.custom-keybinding:$p" ;;
        *) keep="$keep $p" ;;
        esac
    done
    # shellcheck disable=SC2086 # one word per path
    set_paths $keep
}

# Waits for the dictation the key starts, read from the plugin's own watch
# stream, so a pass means the desktop, herdr and the plugin all took the press.
# Any dictation starting in that window counts, so nothing else should start one.
test_press() {
    echo "press the key now; waiting 30 seconds"
    if timeout 30 "$bin" watch | grep -q -m1 '"phase":"recording"'; then
        echo "it works: dictation started. Press the key again to stop it."
    else
        echo "nothing arrived. The desktop does not deliver that key under that name: try another, or" \
            "capture one in Settings > Keyboard > Custom Shortcuts" >&2
        exit 1
    fi
}

action=toggle-send
case "${1:-}" in
--status)
    if gnome; then status; else echo "not GNOME: cannot read the desktop's shortcuts"; fi
    exit 0
    ;;
--remove)
    if gnome; then remove; fi
    exit 0
    ;;
--test)
    test_press
    exit 0
    ;;
--toggle)
    action=toggle
    shift
    ;;
esac

if [ $# -eq 0 ]; then
    echo "name the key to bind: desktop-key.sh copilot, or a key in GNOME's notation such as F9 or '<Super>d'" >&2
    exit 64
fi
keys=
for key in "$@"; do
    if [ "$key" = copilot ]; then keys="$keys $copilot"; else keys="$keys $key"; fi
done
keys=${keys# }

# A desktop shortcut does not run with a login shell's PATH, so herdr is named
# by its full path.
herdr=${HERDR_BIN_PATH:-$(command -v herdr || true)}
case "$herdr" in
/*) ;;
*)
    echo "herdr is not on PATH; set HERDR_BIN_PATH to its full path" >&2
    exit 1
    ;;
esac
command="$herdr plugin action invoke $plugin.$action"

if ! gnome; then
    echo "not GNOME, so nothing was written. Bind this command to a key in the desktop's keyboard settings:"
    echo "  $command"
    exit 2
fi

# A key another shortcut already holds would fire both, or neither. One that
# already runs a dictation action is the job done, by hand or by an older setup.
for p in $(paths); do
    case "$p" in "$prefix"*) continue ;; esac
    binding=$(field "$p" binding)
    for key in $keys; do
        [ "$binding" = "$key" ] || continue
        case "$(field "$p" command)" in
        *"$plugin."*)
            echo "$key already runs dictation, through the shortcut '$(field "$p" name)' [$p]; nothing to do"
            exit 0
            ;;
        esac
        echo "$key is already bound by '$(field "$p" name)' [$p]; remove that shortcut or choose another key" >&2
        exit 1
    done
done

remove
list=
n=0
for key in $keys; do
    p="$prefix$n/"
    gsettings set "$schema.custom-keybinding:$p" name "Dictate ($key)"
    gsettings set "$schema.custom-keybinding:$p" command "$command"
    gsettings set "$schema.custom-keybinding:$p" binding "$key"
    list="$list $p"
    n=$((n + 1))
done
# shellcheck disable=SC2046,SC2086 # one word per path
set_paths $(paths) $list
echo "bound $keys to: $command"
