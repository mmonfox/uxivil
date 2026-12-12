# uxivil

A Rust desktop shell for Wayland: bar, control center, notifications, OSD, launcher.
Goal: phone-grade UX on a Linux desktop.

![The island bar](docs/screenshots/01-island.png)

<p>
<img src="docs/screenshots/02-panel.png" width="32%" alt="Control center">
<img src="docs/screenshots/04-calendar.png" width="32%" alt="Calendar">
<img src="docs/screenshots/05-notifications.png" width="32%" alt="Notifications">
</p>
<p>
<img src="docs/screenshots/03-launcher.png" width="32%" alt="Launcher">
<img src="docs/screenshots/07-wifi.png" width="32%" alt="Wi-Fi">
<img src="docs/screenshots/06-settings.png" width="32%" alt="Settings">
</p>

Rendered by the headless simulator (`uxivil-sim`, see [docs/SIM.md](docs/SIM.md)) with its sample data.

## What exists

- **Island bar**: auto-hides to a hairline at the top center; dwell on it to reveal. Clock, layout
  badge, media, volume, Bluetooth, VPN, network, battery, bell.
- **Control center** (click the status side): session buttons, output/mic/brightness sliders,
  media controls, and one row of icon-only tiles. Left click toggles, right click opens the list.
  Detail pages: Wi-Fi (scan, join with password, forget), Bluetooth (pair, connect, forget),
  Audio (default output/input), Keyboard layout, Notifications (uxivil is the notification server: history, do not disturb),
  Color (last pick as hex/rgb/hsl, recent picks; every value copies on click).
- **Launcher** (grid button left of the clock, or `uxivil toggle apps`): every `.desktop` app,
  fuzzy search, arrows + Enter, recent ones first.
- **Calendar** (click the clock).
- **Admin prompts**: uxivil is the polkit agent for its session. An app asking for rights (pkexec,
  systemctl, udisks) opens the panel on a password dialog; a fingerprint reader set up in PAM shows its
  "touch the sensor" line and is waited on. If another agent already holds the session, uxivil stays out of
  its way.
- **Clipboard history**: every copy, text or picture, from the moment the shell starts (follows
  `wl-paste --watch`); pictures show as a thumbnail with their size and copy back as the picture. A copy a
  password manager marks as secret is never kept.
- **Settings**: dark or light theme, six accents, night light and do-not-disturb hours (applied at the
  window's edges only, so a toggle by hand in between holds until the next edge), lock and suspend after idle.
  Every key in `~/.config/uxivil/config` has a control here.
- Tiles only exist when their backend does: no battery, no backlight, no VPN profile, no
  BlueZ, no hyprsunset or gammastep means no tile. Without NetworkManager or PipeWire the pages say so;
  screenshots fall back to grim+slurp, wallpapers to swww or swaybg.

## Decisions

- UI: iced 0.13 + iced_layershell, wgpu renderer. Native GPU animations, no web engine.
- Every transition fades and slides both ways; hides use the mirrored curve so motion starts
  immediately. Input is never blocked while something animates.
- Shapes never morph with state. Selected means a different fill, nothing else.
- The volume slider has an ear guard: a press off the handle can never raise it past 65%.
- Blur is done by the compositor. Surfaces are translucent with stable namespaces
  (`uxivil-bar`, ...). Hyprland (`hyprland.lua`):
  `hl.layer_rule({ name = "uxivil-bar", match = { namespace = "^uxivil-bar$" }, blur = true, ignore_alpha = 0.2 })`.
  The shell speaks Hyprland's Lua `dispatch` (0.55 and later, with a `hyprland.lua` config).
- Services live in `uxivil-core` and know nothing about widgets. They poll cheaply and expose
  `kick()` so an action gets an immediate re-probe instead of waiting for the next interval.
  Backends: nmcli (multiline output, so any SSID survives), wpctl, BlueZ and MPRIS over zbus,
  hyprctl, polkit, rfkill, sysfs.

## Keybinds

The running shell listens on `$XDG_RUNTIME_DIR/uxivil.sock`. The same binary sends commands:

    uxivil toggle panel        # control center
    uxivil toggle calendar
    uxivil toggle notifications
    uxivil toggle apps         # launcher
    uxivil open wifi|bluetooth|audio|keyboard|notifications|color|apps
    uxivil close
    uxivil volume up|down|mute # media keys: acts, then peeks the level
    uxivil brightness up|down  # backlight keys: same, with the brightness level
    uxivil mic mute
    uxivil media play|next|prev
    uxivil peek volume|brightness|media|layout   # island shows the change for a moment
    uxivil toast <text>
    uxivil screenshot
    uxivil pick                # eyedropper; the hex lands on the clipboard
    uxivil lock

Hyprland:

    bind = SUPER, SPACE, exec, uxivil toggle apps
    bindr = SUPER, SUPER_L, exec, uxivil toggle apps   # Super on its own opens the launcher
    bind = SUPER, P, exec, uxivil toggle panel
    bind = SUPER, N, exec, uxivil toggle notifications
    bind = SUPER SHIFT, C, exec, uxivil pick

    bindel = , XF86AudioRaiseVolume, exec, uxivil volume up
    bindel = , XF86AudioLowerVolume, exec, uxivil volume down
    bindl = , XF86AudioMute, exec, uxivil volume mute
    bindl = , XF86AudioMicMute, exec, uxivil mic mute
    bindl = , XF86AudioPlay, exec, uxivil media play
    bindl = , XF86AudioNext, exec, uxivil media next
    bindl = , XF86AudioPrev, exec, uxivil media prev
    bindel = , XF86MonBrightnessUp, exec, uxivil brightness up
    bindel = , XF86MonBrightnessDown, exec, uxivil brightness down

A panel opened from a keybind closes itself after 8s unless the pointer is on it or you are typing.

## Config

`~/.config/uxivil/config`, `key = value`, `#` comments. Missing file or key keeps the default.

    time_format = %H:%M        # `date` format
    date_format = %Y-%m-%d

State lives in `~/.local/state/uxivil/` (colour history, recent apps).

## Dev

    nix develop
    cargo run --release -p uxivil-shell
    scripts/restart                      # build, kill, relaunch detached; log in /tmp/uxivil.log
    UXIVIL_OPEN=wifi ./target/release/uxivil   # start with a view open (panel|cal|wifi|bt|audio|kb|notif|color|apps)
    cargo test                           # core parsers, navigation, motion, launcher search
