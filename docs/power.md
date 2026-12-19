# Power and energy saver

Core owns `power.json` and `power.runtime.json` under the system root in the
[XDG layout](xdg-layout.md). GUI clients, CLI and session D-Bus use the same
backend. No privileged helper or legacy PowerProfiles interface is used.

PowerProfiles is required at `org.freedesktop.UPower.PowerProfiles`, object
`/org/freedesktop/UPower/PowerProfiles`. Available profiles come from `Profiles`;
changes write `ActiveProfile` and verify fresh readback. UPower supplies aggregate
battery percentage, state and external-power status.

Screen and sleep timeouts edit only unambiguous listeners in
`$XDG_CONFIG_HOME/hypr/hypridle.conf`: screen off uses the `hl.dsp.dpms` disable
action, and sleep uses a suspend command. Choosing Never comments out the
listener using `# remya-disabled: ` prefixes, which Settings can reverse.
The Power page shows both timeouts on its idle timeline. Existing session-lock
listeners and commands in `hypridle.conf` are preserved byte-for-byte.
Includes, duplicate targets and unsupported shapes are refused. The current-user
hypridle instance is restarted; failure restores the previous file and attempts
recovery. Other idle daemons are not supported.

Settings startup and opening its GUI ensure hypridle is running. Remya Bar
requests the same startup operation. Settings reuses an existing daemon or
starts the packaged `hypridle.service` through the current user systemd session.
The Hyprland session environment and an existing hypridle configuration are
required to start the service. Timeout edits restart a systemd-managed daemon
through its user unit.

Keep awake holds a session D-Bus idle inhibitor while enabled. It requires
hypridle to own `org.freedesktop.ScreenSaver` with D-Bus inhibition enabled.
It pauses hypridle listeners that honor inhibition. Core owns
the cookie, so closing Settings or Bar leaves it active. Stopping Core
or hypridle releases it. Keep awake creates no files and starts disabled.

Automatic energy saver defaults to off. Thresholds are 10, 20, 30, 50 and 100
percent (Always), with an independent include-external-power preference (default
false). A manual profile change suppresses automatic changes until eligibility
changes. In Power & battery → Energy saver, **Turn off automatically at**
controls when an automatically enabled saver restores the previous profile.
**Follow turn-on threshold** is the default, including for existing preferences:
the previous profile returns once the battery rises above the turn-on threshold.
A separate percentage restores it as soon as the battery reaches that percentage.
The turn-off percentage must be higher than the turn-on percentage. **Never**
keeps an automatically enabled saver active across battery percentages. When
automatic activation is disabled or external power becomes ineligible, the
previous profile is still restored. The turn-off control is shown for
percentage-based activation. Temporary automatic profiles and active profile holds do not replace the saved
profile. Managed refreshes adopt verified external profile and idle timeout changes.

Optional dimming affects built-in kernel backlights only, reducing the entry
brightness to 70 percent, with a minimum of 1 percent. Exit restores only a
backlight still at the automatic level. Runtime restoration state survives a
service restart. For outputs managed by [automatic brightness](auto-brightness.md),
its controller applies the same 70 percent factor to the current base brightness.
Power skips its own dimming writes for those outputs and resumes restoration
bookkeeping if automatic management ends during Energy saver. Physical brightness
remains live state.

## Battery history

SQLite 3 through MIT-licensed rusqlite stores append-only observations permanently:
`$XDG_STATE_HOME/remya/core/power.sqlite3`, defaulting to
`~/.local/state/remya/core/power.sqlite3`. Debug uses the repository `config/state/`
directory. WAL and SHM files belong beside the database. No automatic retention
limit is applied. Query ranges and page sizes bound memory use.

Every 60 seconds while awake the service records a real UPower observation or a
read error. Any active display lit means screen-on; all displays off means
screen-off; sleep is separate. Hyprland is checked each second. logind
PrepareForSleep records sleep/resume boundaries. Session boundaries, unknown
states and sampling interruptions remain explicit; gaps are never filled with
invented battery levels or sleep. Timestamps are UTC Unix seconds. A clock jump
creates a gap, and cursor order follows insertion IDs.

History queries return raw events plus preceding state/session/battery context for range clipping. The battery usage page shows the last 24 hours or 7 days with a theme-colored fl_chart line/area chart and observed-duration bars. Unobserved time is reported separately; gaps break the curve. Battery and line-power readings describe the whole device. The history contains no process-level energy measurements. fl_chart uses the MIT license.

## Public operations

See the canonical [Power API](public-api.md#power) and
[live display controls](public-api.md#live-display-controls) for payloads,
history queries and change notifications.

## Verification

`cargo test -p remya_power -p remya_service` covers storage,
policy predicates, safe timeout transformations and service dispatch.
`cargo run -p remya_power --example probe -- <isolated-dir> <hypridle.conf>`
is read-only for host settings. Add `exercise` to switch profiles, exercise the
automatic include-AC policy and built-in dimming, restoring the starting profile.
This workstation passed that roundtrip on 2026-11-04, and the first SQLite sample
was read back at 96 percent with external power. The hypridle timeout/restart roundtrip also passed and restored the original file byte-for-byte. Real suspend/resume and actual
idle timeout expiry require separate desktop verification.

On a running Hyprland session, `dbus-run-session -- python tests/power_interface_smoke.py --with-hypridle`
checks CLI/D-Bus parity and the inhibitor lifecycle using a temporary hypridle
configuration with harmless listeners.
