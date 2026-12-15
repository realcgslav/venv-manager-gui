# Venv Manager

A desktop app for finding, creating, inspecting and cleaning up Python environments
on Linux, Windows and macOS. It uses [uv](https://docs.astral.sh/uv/) when uv is installed
and falls back to `python -m venv` and pip when it isn't.

![Venv Manager, dark theme](assets/screenshot-dark.png)

<details>
<summary>Light theme</summary>

![Venv Manager, light theme](assets/screenshot-light.png)

</details>

## What it does

**Finds your environments** and lists them by type:

- virtual environments from virtualenvwrapper (`WORKON_HOME`), pipenv, Poetry, Hatch and pyenv-virtualenv
- project `.venv` and `venv` folders in your home folder (up to three levels deep) and in any folders you add
- Pythons installed by uv, pyenv or pyenv-win, and Conda / Mamba / Miniforge environments
- interpreters on `PATH` and, on Windows, the ones known to the `py` launcher

**Shows the details**: Python version, implementation, architecture, free-threaded builds,
the base interpreter a venv was made from, size on disk and creation date.

**Creates environments** from an installed interpreter or from a version such as `3.13`,
`3.14t` or `pypy@3.11`. If you have uv, a missing version is downloaded for you. You can
list packages to install right after the environment is created.

**Manages packages**: filter, install, upgrade (one, several or all outdated), uninstall,
check PyPI for newer versions and export `requirements.txt`. Command output streams into
the Output tab and long operations can be stopped.

**Gives activation commands** for bash/zsh, fish, nushell, csh, PowerShell, cmd.exe,
Git Bash, Conda and `uv run`, ready to copy.

**Deletes safely**: only folders that really are environments (they contain `pyvenv.cfg`
or `conda-meta`) can be deleted. Base interpreters can't.

### Keyboard

| Keys | Action |
|---|---|
| `Ctrl+K` / `Ctrl+F` | Filter environments |
| `↑` `↓` | Move through the list |
| `Ctrl+N` | New environment |
| `F5` / `Ctrl+R` | Rescan |
| `Ctrl+,` | Preferences |
| `Ctrl+A`, `Del`, `Esc` | Select all, uninstall, clear selection (package list) |

On macOS use `Cmd` instead of `Ctrl`.

## Install

Installers for each platform (`.deb`, `.rpm`, `.AppImage`, `.msi`, `.exe`, `.dmg`) are
built by CI and attached to every workflow run under **Actions → CI → Artifacts**.

## Build from source

You need [Node.js](https://nodejs.org/) 20 or newer, [Rust](https://rustup.rs/) (stable)
and the [Tauri system dependencies](https://v2.tauri.app/start/prerequisites/) for your OS.
On Debian/Ubuntu:

```bash
sudo apt install libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev
```

Then:

```bash
git clone https://github.com/realcgslav/venv-manager-gui.git
cd venv-manager-gui
npm install
npm run tauri dev      # run with hot reload
npm run tauri build    # build installers into src-tauri/target/release/bundle
```

## Development

| Path | What's there |
|---|---|
| `src-tauri/src/discovery.rs` | Finding environments and interpreters |
| `src-tauri/src/ops.rs` | Creating and deleting environments, pip/uv commands, activation commands |
| `src-tauri/src/jobs.rs` | Running commands in the background and streaming their output |
| `src-tauri/src/platform.rs` | OS differences: paths, executables, Windows Store stubs |
| `src/` | The interface (Svelte 5, TypeScript, Tailwind CSS 4) |
| `src/lib/mock.ts` | Sample data used when the UI runs in a plain browser |

```bash
npm run check                          # type-check the UI
cd src-tauri && cargo test             # backend tests (needs Python on PATH)
cd src-tauri && cargo clippy --all-targets
```

`npm run dev` opens the interface alone at <http://localhost:1420> with the sample
data from `src/lib/mock.ts`. That's handy for working on the UI without the Rust
backend; the screenshots above were taken this way.


## License

[MIT](LICENSE)
