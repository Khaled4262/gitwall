# Contributing

Thanks for helping with gitwall. This page covers how changes get from an idea to a release.

## Build and test

You need Windows 10 or 11 and Rust with the MSVC toolchain. `rust-toolchain.toml` names the Rust release gitwall is built with, and rustup fetches it the first time you build.

```
cargo fmt --check
cargo clippy --release --all-targets -- -D warnings
cargo test --release
```

GitHub runs the same three checks on every push and pull request, with `--locked`: it builds with the versions in `Cargo.lock`, so commit `Cargo.lock` with any change to a dependency. The panel shows `THIRD-PARTY-LICENSES.txt`, so also run `powershell -ExecutionPolicy Bypass -File scripts\licenses.ps1` and commit its result. It also checks the dependencies with [cargo-deny](https://github.com/EmbarkStudios/cargo-deny) against `deny.toml`: no known security advisories, only the licences listed there, and crates from crates.io only. To run that check yourself, `cargo install cargo-deny --locked`, then `cargo deny --locked check`. Changes to the app also need the app check, which runs gitwall on your desktop for about two minutes (see [TESTING.md](TESTING.md)):

```
cargo build --release
powershell -ExecutionPolicy Bypass -File scripts\check.ps1
```

## Branches

`main` always builds and passes its checks, and changes reach it only through pull requests.

Start each piece of work on its own branch, named for what it does: `feature/rotation`, `fix/clock-drift`, `docs/cookbook`. To work on more than one branch at a time, give each its own folder with a worktree, so that their changes never mix:

```
git fetch origin
git worktree add ..\gitwall-rotation -b feature/rotation origin/main
```

Remove the folder once the branch is merged: `git worktree remove ..\gitwall-rotation`.

## Commits

Each commit makes one change and leaves the build passing.

Turn on gitwall's commit hooks once in each clone:

```
git config core.hooksPath scripts/hooks
```

Before each commit they stop anything you probably don't mean to publish: a path with your user name in it, an email address other than a no-reply or example one, a file over 5 MB, a picture, video or sound outside `wallpapers/` and `docs/screenshots/`, or a commit address other than your [GitHub no-reply address](https://github.com/settings/emails). To keep words of your own out as well, such as a client's or employer's name, put them in `.git/info/private-patterns`, which git never commits: one extended regular expression per line, matched in any case against the files, their names and the commit message. GitHub runs the same checks of the files on every push.

- The first line says what the commit does, in at most 72 characters, starting with a verb: "Add wallpaper rotation", "Fix the clock on a second monitor".
- After a blank line, the body says why, and anything a reviewer could not tell from the diff.
- Stage files by name, or with `git add -A` once `git status` lists only files you mean to publish: it stages every new file in the folder, such as a wallpaper or calendar of your own. `git commit -a` leaves out new files.

## Pull requests

Open the pull request against `main` and fill in its checklist. It can be merged once the checks pass, with **Create a merge commit**, which keeps each commit as written. Add a line under **Unreleased** in [CHANGELOG.md](CHANGELOG.md) for anything users will notice.

## Releases

1. On a branch, rename **Unreleased** in `CHANGELOG.md` to the new version and date, such as `## [0.2.0] - 2027-01-15`, and add an empty **Unreleased** above it. Set the same version in `Cargo.toml`, then run `cargo check` to update `Cargo.lock`.
2. Go through [TESTING.md](TESTING.md) with a release build.
3. Merge the pull request, then tag the merge commit on `main`:

   ```
   git switch main
   git pull
   git tag v0.2.0
   git push origin v0.2.0
   ```

4. GitHub builds the zip, attests that it built it from the tag, and opens a draft release with that version's changelog section, the zip's SHA-256 and how to check the attestation. Check the draft.
5. Unpack the draft's zip and check that very build: `powershell -ExecutionPolicy Bypass -File scripts\check.ps1 -Exe <folder>\gitwall\gitwall.exe`, and `gh attestation verify` as in [TESTING.md](TESTING.md). Add to the release notes the commit, the Windows and WebView2 versions, how many checks passed, and the zip's SHA-256. Leave out names, paths and addresses.
6. Publish it only if everything passed. Otherwise delete the draft, fix the problem and release a new version.

## Packaging

To make the release zip on Windows, from a checkout with no uncommitted changes (add `-AllowDirty` to package them anyway, for a test):

```
powershell -ExecutionPolicy Bypass -File scripts\package.ps1
```

From Linux, cross-compile and package with mingw-w64:

```
rustup target add x86_64-pc-windows-gnu
sudo apt install mingw-w64 zip
./scripts/package.sh
```

Both scripts build `dist/gitwall-<version>.zip` with `gitwall.exe`, an empty `calendar.json` and a short `README.txt`. The Linux build also needs `WebView2Loader.dll` next to the exe, so it adds that too, and it lacks the Windows build's hardening: the C runtime built in, Control Flow Guard, shadow stacks, and DLLs from System32 only, which `package.ps1` checks the exe for. The version comes from `Cargo.toml`, and the scripts keep local folder paths out of the exe, so publish releases built with them, preferably with `package.ps1`, as the release job does.

## Layout

```
crates/
  gitwall-host/     the app, gitwall.exe
    src/
      main.rs       startup, tray icon, event loop
      app.rs        wallpapers per monitor, control panel, settings
      browser.rs    WebView2 profiles, flags and permissions shared by the panel and wallpaper pages
      native.rs     runs shader and scene wallpapers, one drawing thread per monitor
      picture.rs    shows still pictures without a page or the graphics card
      desktop.rs    placing windows behind the desktop icons; monitors; full-screen detection
      input.rs      forwards desktop mouse input to wallpapers
      library.rs    the wallpapers folder, built-in wallpapers, importing
      unzip.rs      unpacking an added zip safely
      hash.rs       SHA-256 fingerprints of a wallpaper's files
      data.rs       the data folder: gitwall's own pages and fresh browser profiles; the test folder
      consent.rs    what a web wallpaper may know or reach, and the question that asks
      wic.rs        reads picture files through Windows Imaging
      feeds.rs      live system readings, the playing song and audio levels
      audio.rs      hears what the PC plays and splits it into 128 levels
      clock.rs      the clock and calendar over shader and scene wallpapers
      config.rs     saved settings
      calendar.rs   reads `calendar.json`
      system.rs     single running copy, start with Windows, battery
      bench.rs      --bench: measures every built-in wallpaper
    web/            control panel, media player and the overlay injected into wallpapers
    assets/         icon and Windows manifest
  gitwall-render/   GPU drawing with wgpu: shaders and sprites
  gitwall-scene/    scene files: layers, keyframes, parallax and particles; no GPU code
wallpapers/         built-in wallpapers (embedded into the exe)
docs/               the wallpaper formats
scripts/            release packaging and the app check
```
