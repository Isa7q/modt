# Contributing

Thanks for helping. Bug reports, hardware reports and pull requests are all welcome.

## Before a pull request

CI runs these; all of them must pass:

```bash
cargo fmt --all --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
```

- Add a test that fails without your change. Hardware support is tested with a fake `sysfs`
  directory or a sample command output (see `src/gpu.rs`).
- Code, comments and documentation are in English. Text shown to users goes through
  `tr("English", "Português")` (`src/lang.rs`), so both languages are written together.
- Keep machine-specific names out of the code and the default configuration.
- Installer changes (`src/install.rs`, `src/landscape.rs`) must stay reversible by `--uninstall`. Try them on a
  disposable machine or container.
- Ask in an issue before adding a dependency.

## Hardware reports

GPU support for AMD, NVIDIA and Intel Arc has not been confirmed on real hardware. A report with
the output of `lspci -nn` for the display device and the GPU line printed by the program helps.

## Where things are

| Path | Content |
|---|---|
| `src/main.rs` | command line and module order |
| `src/system.rs` | system and temperature panels |
| `src/disk.rs` | disk panel |
| `src/docker.rs` | Docker panel and container categories |
| `src/gpu.rs` | GPU detection |
| `src/command.rs` | external commands with a time limit |
| `src/color.rs`, `themes/` | themes; a new one is a `.yml` file plus its name in `BUILT_IN` |
| `src/install.rs`, `src/install_test.rs` | install and uninstall, and their tests |
| `src/landscape.rs` | symlinked MOTD scripts and the landscape sysinfo setting |
| `src/update.rs` | `--update` and the new release notice |
| `src/config.rs`, `src/lang.rs`, `src/logo.rs` | configuration, translations, logo module |
| `install.sh` | one-command download and install |
| `.config/modt/` | default configuration, built into the binary |

## License

Contributions are accepted under the project license, GPL-3.0-or-later.
