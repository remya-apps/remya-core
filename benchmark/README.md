# Remya Core Benchmarks

Reproducible residency and reload-memory benchmarks for `remyad`.

## `reload_memory.py`

Starts `remyad` inside an isolated `dbus-run-session` and temporary XDG directories, warms up with an initial `remya reload`, and measures `Pss`, `Pss_Anon`, and `Pss_File` from `/proc/<pid>/smaps_rollup` across subsequent `remya reload` calls.

### Examples

Run 3 consecutive isolated sessions (3 reloads each, failing if delta >= 5 MiB):

```bash
cargo build --release
python benchmark/reload_memory.py --runs 3
```

Inspect a 16-reload memory trend with 0.7s pacing:

```bash
python benchmark/reload_memory.py --trend
```

Emit JSON for CI or release comparisons:

```bash
python benchmark/reload_memory.py --runs 3 --json
```
