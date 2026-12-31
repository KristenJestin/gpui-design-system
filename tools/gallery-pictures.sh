#!/usr/bin/env bash
# Takes pictures of the examples in a compositor without a screen. On CI only: it never runs on a
# machine with one.
#
#   tools/gallery-pictures.sh <folder of the built examples> <folder of the pictures>
#   tools/gallery-pictures.sh --list
#
# It fails when an example does not start, when a gesture finds nothing to act on, when what was to
# open changed nothing and when a page is longer than the screen. How a picture looks is never
# judged.
set -euo pipefail

# One line per picture: name, example, screen, arguments, gestures, then what it is held to:
# `whole:<width>` says the bottom of the screen is empty over that width and its right edge over
# its upper half, `opens:<name>` that it is
# not the picture of that name; nothing, that it is drawn.
shots() {
  local theme light gallery components parts code count
  for theme in dark light; do
    light=
    if [ "$theme" = light ]; then light=--light; fi
    gallery="gallery|2100x2600"
    echo "gallery-$theme|$gallery|$light||whole:2100"
    # An application's own look, invented.
    echo "gallery-$theme-own|gallery|2100x2600|--own $light||whole:2100"
    echo "gallery-$theme-own-menu|gallery|2100x2600|--own --menu $light||opens:gallery-$theme-own"
    echo "gallery-$theme-own-dialog|gallery|2100x2600|--own --dialog $light||opens:gallery-$theme-own"
    echo "gallery-$theme-drawer|$gallery|--drawer $light||opens:gallery-$theme"
    echo "gallery-$theme-popover|$gallery|--popover $light||opens:gallery-$theme"
    echo "gallery-$theme-chip-menu|$gallery|--menu $light||opens:gallery-$theme"
    echo "gallery-$theme-select|$gallery|$light|click:g-album|opens:gallery-$theme"
    echo "gallery-$theme-pointed-list|$gallery|$light|click:g-landscapes-trigger hover:g-landscapes-Dawn hover:g-landscapes-Noon|opens:gallery-$theme"
    echo "gallery-$theme-split-popover|$gallery|$light|click:g-split-before-arrow|opens:gallery-$theme"
    echo "gallery-$theme-split-menu|$gallery|$light|click:g-split-new-arrow|opens:gallery-$theme"
    echo "gallery-$theme-asked-name|$gallery|$light|click:g-keep-ask|opens:gallery-$theme"
    echo "gallery-$theme-custom-colour|$gallery|$light|click:g-swatch-custom|opens:gallery-$theme"
    echo "gallery-$theme-colour-row|$gallery|$light|click:g-ink|opens:gallery-$theme"
    echo "gallery-$theme-short-list|$gallery|$light|click:g-short-harbour-remove|opens:gallery-$theme"
    # The toasts are over the middle of the top: the left half says whether the page is whole.
    components="components|1400x2000"
    echo "components-$theme|$components|$light||whole:700"
    echo "components-$theme-dialog|$components|--dialog $light||opens:components-$theme"
    echo "components-$theme-confirm|$components|--confirm $light||opens:components-$theme"
    echo "components-$theme-question|$components|--question $light||opens:components-$theme"
    for count in 1 2 5 20; do
      echo "components-$theme-question-$count|$components|--question=$count $light||opens:components-$theme"
    done
    # In a window too small for the page: only a person says whether it is right.
    echo "components-$theme-question-narrow|components|360x640|--question=2 $light||"
    echo "components-$theme-question-low|components|700x480|--question=20 $light||"
    echo "components-$theme-drawer|$components|--drawer $light||opens:components-$theme"
    echo "components-$theme-menu|$components|--menu $light||opens:components-$theme"
    echo "components-$theme-subpage|$components|$light|click:features-review|opens:components-$theme"
    echo "components-$theme-toasts-off-a-bar|$components|--bar $light||opens:components-$theme"
    parts="list_parts|760x900"
    echo "list-parts-$theme|$parts|$light||whole:760"
    echo "list-parts-$theme-open|$parts|--open $light||opens:list-parts-$theme"
    form="form_parts|1100x1150"
    echo "form-parts-$theme|$form|$light||whole:1100"
    echo "form-parts-$theme-several|$form|$light|click:albums|opens:form-parts-$theme"
    echo "form-parts-$theme-add|$form|$light|click:guests-add|opens:form-parts-$theme"
    echo "form-parts-$theme-folder|$form|$light|click:folder-folder-1 click:folder-make|opens:form-parts-$theme"
    echo "form-parts-$theme-bubble|$form|$light|click:help-button|opens:form-parts-$theme"
    echo "form-parts-$theme-own|$form|--own $light||whole:1100"
    setting="setting_parts|960x760"
    echo "setting-parts-$theme|$setting|$light||whole:960"
    echo "setting-parts-$theme-unfolded|$setting|$light|click:subjects-subject-heating|opens:setting-parts-$theme"
    echo "setting-parts-$theme-found|$setting|--find water $light||opens:setting-parts-$theme"
    echo "setting-parts-$theme-own|$setting|--own $light||whole:960"
    code="code_editor|980x620"
    echo "code-editor-$theme|$code|$light||whole:980"
    echo "code-editor-$theme-focused|$code|$light|click:written-text|opens:code-editor-$theme"
    echo "code-editor-$theme-given|$code|$light|click:give|opens:code-editor-$theme"
    echo "code-editor-$theme-gone-to|$code|$light|click:go|opens:code-editor-$theme"
  done
}

if [ "${1:-}" = --list ]; then shots; exit 0; fi
[ $# -eq 2 ] || { echo "usage: gallery-pictures.sh <examples> <pictures> | --list" >&2; exit 2; }
[ "${CI:-}" = true ] || { echo "this opens windows: on CI only" >&2; exit 2; }
examples=$(realpath "$1")
mkdir -p "$2"
pictures=$(realpath "$2")

work=$(mktemp -d)
sway_pid=
app_pid=
trap 'kill $app_pid $sway_pid 2>/dev/null || true; rm -rf "$work"' EXIT

fail() {
  echo "::error::$1"
  [ ! -f "$work/app.log" ] || tail -n 40 "$work/app.log"
  exit 1
}

# Nothing of the machine's: its own home, runtime folder and compositor.
clean=(env -i "PATH=$PATH" "HOME=$work" "XDG_RUNTIME_DIR=$work" "XDG_CONFIG_HOME=$work"
  "XDG_CACHE_HOME=$work" "XDG_STATE_HOME=$work" "XDG_DATA_HOME=$work")
if [ -n "${LP_NATIVE_VECTOR_WIDTH:-}" ]; then
  clean+=("LP_NATIVE_VECTOR_WIDTH=$LP_NATIVE_VECTOR_WIDTH")
fi

printf 'xwayland disable\ndefault_border none\n' >"$work/sway.conf"
"${clean[@]}" WLR_BACKENDS=headless WLR_RENDERER=pixman WLR_LIBINPUT_NO_DEVICES=1 \
  sway --config "$work/sway.conf" >"$work/sway.log" 2>&1 &
sway_pid=$!
for _ in $(seq 100); do
  compgen -G "$work/sway-ipc.*.sock" >/dev/null && compgen -G "$work/wayland-[0-9]" >/dev/null && break
  sleep 0.2
done
socks=("$work"/sway-ipc.*.sock)
displays=("$work"/wayland-[0-9])
[ -e "${socks[0]}" ] && [ -e "${displays[0]}" ] || { cat "$work/sway.log"; fail "sway did not start"; }
clean+=("SWAYSOCK=${socks[0]}" "WAYLAND_DISPLAY=$(basename "${displays[0]}")")

shoot() { # <file> [region]
  "${clean[@]}" grim -t ppm ${2:+-g "$2"} "$1"
}

differing() { # <file> <file>: how many bytes are not the same
  { cmp -l "$1" "$2" 2>/dev/null || true; } | head -n 20000 | wc -l
}

while IFS='|' read -r name example screen arguments gestures held <&3; do
  # In one word: swaymsg would take --custom for itself.
  "${clean[@]}" swaymsg "output * mode --custom $screen@60Hz" >/dev/null
  sleep 0.5
  shoot "$work/blank.ppm"
  read -ra words <<<"$arguments"
  "${clean[@]}" KIT_STILL=1 "KIT_GESTURES=$gestures" "$examples/$example" "${words[@]}" \
    >"$work/app.log" 2>&1 &
  app_pid=$!
  for _ in $(seq 300); do
    grep -q '^shot: ready$' "$work/app.log" && break
    kill -0 "$app_pid" 2>/dev/null || fail "$name: $example ended before its picture"
    sleep 0.2
  done
  grep -q '^shot: ready$' "$work/app.log" || fail "$name: $example did not start in 60 s"
  # Taken once nothing moves: two in a row that are the same, a caret's blink aside.
  still=
  shoot "$work/before.ppm"
  for _ in $(seq 60); do
    sleep 0.5
    kill -0 "$app_pid" 2>/dev/null || fail "$name: $example ended before its picture"
    shoot "$work/$name.ppm"
    if [ "$(differing "$work/before.ppm" "$work/$name.ppm")" -lt 3000 ] \
      && [ "$(differing "$work/blank.ppm" "$work/$name.ppm")" -gt 10000 ]; then
      still=1
      break
    fi
    cp "$work/$name.ppm" "$work/before.ppm"
  done
  [ -n "$still" ] || fail "$name: nothing is drawn, or it never stops moving"
  "${clean[@]}" grim "$pictures/$name.png"
  case "$held" in
    whole:*)
      height=${screen#*x}
      shoot "$work/bottom.ppm" "0,$((height - 24)) ${held#whole:}x24"
      colours=$(tail -n +4 "$work/bottom.ppm" | od -v -An -w3 -tx1 | sort -u | wc -l)
      [ "$colours" -eq 1 ] || fail "$name: the page is longer than its screen of $screen"
      shoot "$work/side.ppm" "$((${screen%x*} - 8)),0 8x$((height / 2))"
      colours=$(tail -n +4 "$work/side.ppm" | od -v -An -w3 -tx1 | sort -u | wc -l)
      [ "$colours" -eq 1 ] || fail "$name: the page is wider than its screen of $screen"
      ;;
    opens:*)
      [ "$(differing "$work/${held#opens:}.ppm" "$work/$name.ppm")" -gt 3000 ] \
        || fail "$name: nothing opened"
      ;;
  esac
  echo "$name"
  kill "$app_pid" 2>/dev/null || true
  wait "$app_pid" 2>/dev/null || true
done 3< <(shots)
