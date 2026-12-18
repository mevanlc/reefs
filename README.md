A colorful TUI reef / aquarium experience with ~20 different creatures.

Run `reefs` from a directory containing `config.kdl` and `art/`. If required
data files are missing there, reefs tries the layout in
`~/.config/reefs/`. Errors in an existing config or art file are reported
at startup.

Use `reefs --config my/` or `reefs --config my/config.kdl` to select a
layout explicitly. To use a different config file in the same layout, run
`reefs --config my/alternate.kdl`. Reefs loads creatures from `art/creatures/`
beside the selected config and resolves relative `file=` paths from there.

The binary bundles the default config and art KDLs. To write them to disk:

| Command | Behavior |
| --- | --- |
| `reefs config new <dir>` | Creates a new layout. The destination must be absent. |
| `reefs config overwrite <dir>` | Writes all bundled KDLs, replacing any at the same paths and leaving other files in place. |
| `reefs config update <dir>` | Writes missing bundled KDLs and preserves every existing file. |
