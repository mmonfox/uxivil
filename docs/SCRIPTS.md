# Custom scripts

Anything executable in `~/.config/uxivil/scripts/` is a quick action or a dashboard widget. The shell
never reads the file: it runs it and reads what it prints.

## The three words

The script is run with exactly one argument.

| argument | when | what it prints |
| --- | --- | --- |
| `declare` | when the shell first finds the file, and again whenever the file changes | what this script is |
| `poll` | right after `declare`, then every `every` seconds while the shell is up, and at once after `run` | what it currently says |
| `run` | when a quick action is pressed | nothing; it does the thing |

Output is `key = value`, one per line. `#` starts a comment. A key the shell does not know is ignored,
and a key the script leaves out falls back to something it can still be drawn with.

`declare` and `poll` have five seconds each. The shell waits for them before it can draw anything, so one
that hangs on a dead network would hold up every other script; past five seconds it is killed, with everything it
started, and counts as having said nothing. Do your own waiting inside a `timeout` if five seconds is not enough.

`run` is nobody's turn to wait, so it has five minutes — long enough for a backup or an upload bound to a
button, short enough that a wedged one is eventually reaped.

### `declare`

| key | meaning |
| --- | --- |
| `kind` | `action` for a quick action, `widget` for a dashboard row. **Required** — without it the file is not a script. |
| `label` | what it is called. Defaults to the file name. |
| `group` | the group it clusters with in the editor palette. Empty means it joins the native ones. |
| `icon` | one glyph, drawn from the shell's own font. Defaults to a terminal glyph. |
| `every` | seconds between polls, at least 2. Defaults to 60. |

### `poll`

| key | meaning |
| --- | --- |
| `text` | the value a widget shows on the right, or a quick action's tooltip tail |
| `detail` | a widget's second line |
| `state` | `on` lights a quick action the way Wi-Fi or Bluetooth light theirs |
| `label` | renames it, so a script can say what it is doing |
| `days` | a widget's count for each day, oldest first, the last one today, separated by spaces or commas. The widget is then a grid of weeks and nothing else (its label names it in the editor), one column a week from Monday, shaded by how busy each day was among the days shown; hovering a day names its date and count. Up to 371 (53 weeks) are kept. |

## Where it lands

A script joins its kind — quick actions or dashboard widgets — switched **off**, so nothing appears
uninvited. It waits in the editor palette; drag it out, or switch it on from the layout page, exactly
like anything native. It is saved under `script:<file name>`, so the arrangement survives a script
being renamed away and back, and a script whose file is gone keeps its slot and simply reads as
unavailable.

A file name must be at most 48 letters, digits, `-` or `_`.

## An example

```sh
#!/bin/sh
# ~/.config/uxivil/scripts/disk-free
case "$1" in
  declare)
    echo "kind = widget"
    echo "label = Disk"
    echo "icon = 󰋊"
    echo "every = 300"
    ;;
  poll)
    echo "text = $(df -h --output=avail / | tail -1 | tr -d ' ') free"
    ;;
esac
```

and a quick action:

```sh
#!/bin/sh
# ~/.config/uxivil/scripts/stay-awake
case "$1" in
  declare)
    echo "kind = action"
    echo "label = Stay awake"
    echo "icon = 󰅶"
    ;;
  poll)
    pgrep -x systemd-inhibit >/dev/null && echo "state = on"
    ;;
  run)
    pkill -x systemd-inhibit || setsid systemd-inhibit --what=idle sleep infinity &
    ;;
esac
```

and a widget with a grid of days, like GitHub's contribution graph:

```sh
#!/bin/sh
# ~/.config/uxivil/scripts/commits
case "$1" in
  declare)
    echo "kind = widget"
    echo "label = Commits"
    echo "icon = 󰜘"
    echo "every = 600"
    ;;
  poll)
    log=$(git -C "$HOME/proj" log --since=91.days --date=short --format=%ad 2>/dev/null)
    days=""
    for ago in $(seq 90 -1 0); do
      days="$days $(printf '%s\n' "$log" | grep -c "^$(date -d "-$ago days" +%F)$")"
    done
    echo "days =$days"
    ;;
esac
```

A poll has the same five seconds however much history it reads, so a script that counts from big
logs keeps its own cache and reads only what changed since it last ran.

`cargo run --example glyphpeek -p uxivil-shell -- f0e0e` prints a codepoint as ASCII art, so an icon is
chosen by looking at it.
