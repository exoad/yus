# yus

<p align="left"><img src="logo.svg" width="56" alt="yus logo"></p>

CLI launcher with a small config DSL. Run by alias, or browse in the TUI.

## install

```sh
cargo install --path .
```

## use

```sh
yus          # menu
yus hi       # run alias
yus edit     # edit ~/.config/yus/actions.yus
```

First run creates `~/.config/yus/actions.yus` from [examples/actions.yus](examples/actions.yus).

## config

Indentation-based properties: `alias`, `cmd`, `hotkey`. See the example file.

Optional: copy [editor/nvim](editor/nvim) into `~/.config/nvim` for syntax highlighting.

## license

GPL-3.0 — see [LICENSE](LICENSE).
