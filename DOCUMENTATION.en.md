# InfinityClick documentation

[Version française](DOCUMENTATION.md)

InfinityClick sends automatic clicks at random intervals. You trigger it with
**Ctrl + Shift + the mouse "forward" button** (one of the side buttons). It runs in the background, without a window, on both Wayland and X11.

- [Installation](#installation)
- [Usage](#usage)
- [Configuration](#configuration)
- [Examples](#examples)
- [Useful commands](#useful-commands)
- [Troubleshooting](#troubleshooting)
- [Security](#security)
- [How it works](#how-it-works)

## Installation

### With the package

On Ubuntu 24.04 or later and its derivatives, with the PPA:

```bash
sudo add-apt-repository ppa:hizo/infinityclick
sudo apt install infinityclick
infinityclick --init
sudo systemctl enable --now infinityclick@$USER
```

`infinityclick --init` creates `~/.config/InfinityClic/config.toml` if it does not exist. The last
command starts the service for your user, then every time the computer boots.

[Notifications](#notifications) begin the next time you log in. To get them right away:
`systemctl --user daemon-reload && systemctl --user start infinityclick-notify`.

- **Service name**: `infinityclick@$USER`, to use in every command of this documentation instead of
  `infinityclick`.
- **One user only**: enable the service for a single account, otherwise each combination would be
  handled several times.
- **Home folder**: it must be in `/home` and named after the user.
- **Version installed with `install.sh`**: uninstall it first with `sudo ./uninstall.sh`. Your
  configuration is kept.
- **Uninstall**: `sudo apt remove infinityclick`.

### From source

You need Rust (`cargo`), systemd, and the `input` and `uinputg` groups. The `uinputg` group must
have access to `/dev/uinput`, which this udev rule provides:

```
KERNEL=="uinput", GROUP="uinputg", MODE="0660", OPTIONS+="static_node=uinput"
```

Build, then install:

```bash
cargo build --release --locked
sudo ./install.sh
```

| Installed file | Owner |
|---|---|
| `/usr/local/bin/infinityclick` | root |
| `/etc/systemd/system/infinityclick.service` | root |
| `/etc/systemd/user/infinityclick-notify.service` | root |
| `~/.config/InfinityClic/config.toml` | your user |

The service starts right away, then every time the computer boots.

**Update:** run the same two commands again. Your configuration is kept. The one used by older
versions, `/etc/infinityclick/config.toml`, is copied to the new location if there is no
configuration there yet; `/etc/infinityclick` can then be deleted.

**Uninstall:** `sudo ./uninstall.sh`. The configuration stays in `~/.config/InfinityClic`.

## Usage

### `toggle` mode (default)

1. Put the pointer where you want to click.
2. Press Ctrl + Shift + the "forward" button, then release everything: the clicks start.
3. To stop, click any mouse button or use the same combination again. Otherwise, the clicks stop
   after 10 minutes (`max_duration_s`).

The clicks pause while Ctrl, Shift, Alt or Super is held down, then resume.

### `hold` mode

1. Hold Ctrl + Shift and press the "forward" button: the clicks start when you release the button.
2. Release Ctrl or Shift, or click, to stop.

Applications then receive Ctrl + Shift + clicks, which may not do the same thing as plain clicks.

### Notifications

A notification appears when the clicks start, telling you how to stop them, and another when they stop,
with the reason and the number of clicks. It disappears quickly and replaces the previous one. Pauses
are not announced. The text is in French if your session is in French, in English otherwise.

`notifications = false` turns them off.

### Good to know

- The clicks follow the pointer: they land wherever it is.
- The click that starts and the click that stops also reach the window under the pointer.
  The "back" button (`"side"`) could make a web page go back, for example.
- `trigger_button = "left"` is possible, but some applications already use Ctrl + Shift + left click:
  the clicks could start by accident.
- Only the chosen modifiers may be held: with the default settings, Ctrl + Alt + Shift + click does
  nothing.
- Unplugging a keyboard, mouse or gamepad that InfinityClick listens to stops the clicks.
- The clicks continue if the screen locks, and may accept a window that opens under the pointer.
- Clicks from another autoclicker count as real clicks: they stop InfinityClick.

## Configuration

The file is `~/.config/InfinityClic/config.toml`. You can edit it without `sudo`, and it is read:

- **just before the clicks start, every time**: the combination always uses the saved settings;
- one to two seconds after you save it: if a setting changed, any running clicks stop. This means
  `enabled = false` also works as a way to stop the clicks.

| Setting | Default | Purpose |
|---|---|---|
| `enabled` | required | `false`: the combination is ignored, the service keeps running |
| `mode` | `"toggle"` | `"toggle"` or `"hold"` |
| `modifiers` | `["ctrl", "shift"]` | At least one of `"ctrl"`, `"shift"`, `"alt"`, `"super"` |
| `trigger_button` | `"extra"` | Button that triggers: `"left"`, `"right"`, `"middle"`, `"side"`, `"extra"` |
| `click_button` | `"left"` | Button used for the automatic clicks (same values) |
| `interval_ms` | `100` | Average time between two clicks, from 10 ms to 24 h |
| `jitter_ms` | `30` | Random variation of the interval, up or down |
| `press_ms` | `20` | Average time the button is held down |
| `press_jitter_ms` | `8` | Random variation of the press time |
| `max_clicks` | `0` | Stop after this many clicks (0 = never) |
| `max_duration_s` | `600` | Stop after this many seconds, pauses included (0 = never) |
| `notifications` | `true` | Notification when the clicks start and stop |

`"side"` and `"extra"` are usually the "back" and "forward" side buttons of the mouse.

### Randomness

For each click, a new delay is drawn between `interval_ms - jitter_ms` and
`interval_ms + jitter_ms`. With 100 and 30, it is between 70 and 130 ms, or about 10 clicks per
second. The press time is drawn the same way.

### Press time

A click has two steps: the button goes down, then comes back up. `press_ms` is the time between the
two, whereas `interval_ms` is the time between two clicks.

```
press   release                      press   release
  |--20 ms--|                          |--20 ms--|
  |------------- 100 ms ---------------|
```

- **Too short**, the press can be missed by applications that only check the mouse from time to time,
  especially games (about every 16 ms at 60 frames per second).
- **Too long**, it can be taken for a hold or a drag.

`press_jitter_ms` keeps the press time from being too regular: with 20 and 8, each press lasts
between 12 and 28 ms.

The default values are usually fine. There are two reasons to change them:

- some clicks are not registered: raise `press_ms` to 40 or 50;
- you want very fast clicks: lower `press_ms` and `press_jitter_ms` so that the press fits in the
  interval.

The button must be back up before the next click. With the default settings, the longest press plus
the 5 ms pause is 20 + 8 + 5 = 33 ms. The shortest interval is 100 - 30 = 70 ms, so the press fits.

### Rejected values

- `jitter_ms` must be lower than `interval_ms`, and `press_jitter_ms` lower than `press_ms`.
- The longest press, plus 5 ms, must fit in the shortest interval:
  `press_ms + press_jitter_ms + 5 ≤ interval_ms - jitter_ms`.
- An unknown or misspelled setting causes the whole file to be rejected.

When the file is rejected or missing, the last valid settings stay in place and the error goes to the
service log. If it is already invalid when the service starts, InfinityClick stays inactive until it
is fixed.

## Examples

Each example is a complete file: missing settings use their default value.

Fast clicks, about 25 per second:

```toml
enabled = true
interval_ms = 40
jitter_ms = 10
press_ms = 15
press_jitter_ms = 5
```

One click about every 5 seconds, for 30 minutes at most:

```toml
enabled = true
interval_ms = 5000
jitter_ms = 1500
press_ms = 80
press_jitter_ms = 30
max_duration_s = 1800
```

Holding Ctrl + Alt, triggered by the "back" button:

```toml
enabled = true
mode = "hold"
modifiers = ["ctrl", "alt"]
trigger_button = "side"
```

Exactly 50 right clicks:

```toml
enabled = true
click_button = "right"
max_clicks = 50
```

## Useful commands

```bash
infinityclick --check               # check your configuration
infinityclick --check my-file.toml  # check another file
systemctl status infinityclick      # service status
journalctl -u infinityclick -n 30   # latest messages
journalctl -u infinityclick -f      # live messages
sudo systemctl stop infinityclick   # stop until the next boot
sudo systemctl start infinityclick  # start again
sudo systemctl disable --now infinityclick  # stop and no longer start at boot
```

## Troubleshooting

**The combination does nothing**

1. `systemctl status infinityclick` must show `active (running)`.
2. `infinityclick --check` must show `enabled: true` and no error.
3. The service log must contain an `écoute de …` line for the mouse and for the keyboard.
4. The "forward" button may be reported differently: try `trigger_button = "side"`.
5. In `toggle` mode, the clicks only start once every key and button is released.

**The clicks stop by themselves**

By default, they stop after 10 minutes. Check `max_duration_s` and `max_clicks`, then close any other autoclicker. A device disconnecting or a
setting being changed also stops the clicks.

**No notification appears**

- `infinityclick --check` must show `notifications: true`.
- `systemctl --user status infinityclick-notify` must show `active (running)`. Otherwise:
  `systemctl --user start infinityclick-notify`. Some desktops do not start it themselves: add
  `infinityclick --notify` to the programs started with your session.
- Check that the desktop's "Do not disturb" mode is off and that `notify-send` is installed.

**A configuration change is ignored**

- The file was probably rejected: `infinityclick --check` tells you why.
- If `--check` reports nothing, the service may not be allowed to read it:
  `chmod 755 ~/.config/InfinityClic` then `chmod 644 ~/.config/InfinityClic/config.toml`.
- If the `InfinityClic` folder was deleted, moved or replaced with a link, put it back, then run
  `sudo systemctl restart infinityclick`. The file itself must not be a link to another folder in
  your home, which the service cannot see.

**Service messages** (the program writes them in French)

| Message | Meaning |
|---|---|
| `écoute de /dev/input/eventN (…)` | Listening to this device |
| `lecture impossible : … Permission denied` | The service cannot access this device |
| `notification impossible : …` | The state could not be written to `/run`; the clicks still work |
| `erreur : /dev/uinput : …` | The virtual mouse cannot be created: check the `uinputg` group |
| `configuration chargée (enabled = …)` | New settings accepted |
| `configuration de nouveau valide (enabled = …)` | File fixed, settings unchanged |
| `configuration refusée, réglages précédents conservés (enabled = …)` | File missing or invalid, previous settings kept. With `enabled = false`, InfinityClick is inactive |

## Security

Reading `/dev/input` reveals everything typed on the keyboard. Only the service gets this access,
never your user: do not add yourself to the `input` group.

- The service runs as a temporary, unprivileged user created by systemd.
- It has no network and cannot write to the system, except in its own folder,
  `/run/infinityclick-USER`. There it only records whether the clicks are running, their limits, their
  number and the reason they stopped. A separate program, with no access to the keyboard, reads this
  file in your session to display the notifications.
- Home folders are hidden from it, except `~/.config/InfinityClic`, which is read-only.
- The program only keeps track of modifiers and mouse buttons. It ignores all other keys and records
  no keystrokes.
- The binary belongs to root: programs in your session cannot replace it.

Any program in your session can edit the configuration, however. It could change the settings, but not
read the keyboard that way.

## How it works

```
/dev/input/event*  →  main.rs  →  engine.rs  →  main.rs  →  /dev/uinput
 keyboard, mouse       reading     decisions     sending     virtual mouse
```

| File | Contents |
|---|---|
| `src/config.rs` | Reads, validates and re-reads the configuration |
| `src/engine.rs` | State machine that decides when to click, with no hardware access |
| `src/notify.rs` | Writes the state of the clicks and displays the notifications (`--notify`) |
| `src/main.rs` | Main loop, devices, virtual mouse |
| `infinityclick.service` | systemd service template, completed by `install.sh` |
| `infinityclick-notify.service` | Session service that displays the notifications |

The engine has three states:

- **Idle**: waiting for the combination.
- **Armed**: combination received, waiting for the keys to be released.
- **Running**: clicking until stopped or until a limit is reached.

The main loop sleeps until the next event or the next click. Once per second, it looks for new devices
and configuration changes. It also re-reads the configuration on every click made with a modifier
held, before deciding whether that click triggers. It ignores its own virtual mouse, so its clicks do
not stop it.

### Development

```bash
cargo test                 # logic and configuration tests
cargo test -- --ignored    # creates the virtual mouse without clicking (needs /dev/uinput access)
cargo clippy --all-targets
cargo fmt
packaging/build-deb.sh           # .deb package for Ubuntu 24.04, in dist/
packaging/build-deb.sh --source  # source packages for the PPA, unsigned
```

## License

[GNU GPL version 3](LICENSE) or any later version.
