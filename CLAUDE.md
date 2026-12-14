# RigCheck – notes for contributors and AI assistants

- Windows-only gaming PC checker. Rust + Tauri 2, plain HTML/JS UI in `ui/` (no bundler, uses `window.__TAURI__`).
- UI is bilingual (Polish + English). Backend texts use `t("pl", "en")` from `src-tauri/src/i18n.rs`; fixed UI strings live in the `UI` object in `ui/main.js`. Language follows Windows (`sys-locale`) unless the user picks one. Code and comments are English.
- One check per file in `src-tauri/src/checks/`. Windows code goes behind `#[cfg(windows)]` with a `#[cfg(not(windows))]` stub returning `CheckResult::unknown`.
- Trust rules (do not break them): never change anything without showing it first; every change must save the old value and be revertable; no telemetry; no kernel drivers; never touch BIOS; never recommend lowering security without explaining the trade-off; no inflated FPS claims.
- Cross-check from Linux: `cargo clippy --target x86_64-pc-windows-gnu --all-targets` in `src-tauri/` (needs `gcc-mingw-w64-x86-64`). Real build and tests run on GitHub Actions (`windows-latest`).
- Fixes live in `src-tauri/src/fixes/`. A check sets `fixable: true`; `fixes::preview` builds the before/after text; `fixes/windows.rs` applies and returns `Undo` steps; `fixes/store.rs` saves them to `%APPDATA%\RigCheck\changes.json` before reporting success. Only HKCU / per-user settings and the user's own processes so far (no admin). Adding a fix = set `fixable` in the check, add a preview arm, add an apply arm returning its `Undo`.
- Tauri commands are `async` on purpose: WMI must not run on the UI thread.
- "Game optimization" (`fixes/boost.rs`) applies several fixes at once, marked `boost: true` in changes.json, and closes known background apps with a normal close request (never force); switching off reverts them and relaunches the closed apps.
- `nettest.rs` is the only code that touches the network: ICMP ping, only when the user clicks. `hw.rs` feeds the always-on-top widget (`ui/widget.html`); readers live on one worker thread.
- Releases: `.github/workflows/release.yml` publishes the Windows installer to GitHub Releases on every push to `main`; bump the version in `tauri.conf.json`, `Cargo.toml` and `package.json` for a new release.
