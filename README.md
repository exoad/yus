<h1 align="center">yus</h1>

<p align="center">
  <img src="logo.svg" width="56" alt="yus logo">
</p>

<p align="center">CLI launcher with a small config DSL.<br>Run by alias, or browse in the TUI.</p>

## quick start

```sh
cargo install --path .
yus              # open menu
yus hi           # run alias
yus edit         # edit config
```

First run seeds `~/.config/yus/actions.yus` from [examples/actions.yus](examples/actions.yus).

Add an action:

```yus
demo
    hello
        alias hi
        cmd echo hello from yus
```

Then `yus hi` runs it. Keys in the menu: `j`/`k` nav, `Enter` run, `e` edit, `n` new.

## config

Indentation-based blocks with `alias`, `cmd`, and optional `hotkey`. See the [example file](examples/actions.yus).

Optional: [editor/nvim](editor/nvim) for syntax highlighting.

## license

GPL-3.0 — see [LICENSE](LICENSE).
