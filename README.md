<p align="center">
  <img src="docs/readme/hero.png" alt="Crews: a native, lightweight client for Microsoft Teams, written in Rust">
</p>

<p align="center">
  <img alt="macOS, Linux and Windows" src="https://img.shields.io/badge/macOS%20%7C%20Linux%20%7C%20Windows-supported-2EC4B6">
  <img alt="License MPL-2.0" src="https://img.shields.io/badge/license-MPL--2.0-8892A6">
</p>

Crews is a native, lightweight, open-source desktop client for Microsoft Teams on macOS, Linux and Windows, written in Rust with [iced](https://iced.rs).
It's an unofficial alternative to the Teams app: the chat UI is drawn by the GPU instead of an Electron or web view, and it's keyboard-first, with a Slack-style <kbd>⌘K</kbd> quick switcher and a shortcut for every action.
It only works with accounts that are part of an organization, such as school or work (Microsoft 365) accounts.

**Light on memory:** after browsing a handful of chats and channels, Crews used about 110 MB, while the Teams app used about 1.2 GB across 14 processes. Both were measured on the same Apple silicon Mac by memory footprint, as Activity Monitor reports it; Crews ran in [demo mode](#demo-mode), Teams with a real account.

**Features:** 1:1 and group chats · teams, channels and threads · replies, mentions and reactions · images and code blocks · Adaptive Cards from bots (GitHub, Jira…) · activity feed · notifications · eight themes.

Crews keeps everything from outside your organization out: chats with people of other tenants, guests from elsewhere, and shared channels hosted by others. If other organizations count as colleagues, like the rest of a corporate group, add their domains in Settings (⌘,) › Organization.

<table>
<tr>
<td width="50%" valign="top">

<img src="docs/readme/chat.png" alt="A group chat in Crews with a code block, a chart image, a reply and reactions">

**Chats that feel native**<br>Code blocks, replies, mentions, reactions and images, drawn by the GPU instead of a web view.

</td>
<td width="50%" valign="top">

<img src="docs/readme/quick-switcher.png" alt="The quick switcher open over a chat, listing chats and channels that match “re”">

**Everything is a keystroke away**<br><kbd>⌘K</kbd> jumps to any chat, channel or person. Give the ones you use most a short alias.

</td>
</tr>
<tr>
<td width="50%" valign="top">

<img src="docs/readme/channel.png" alt="A channel with a pull request card and a release checklist thread">

**Teams, channels and cards**<br>Threaded channel posts, with Adaptive Cards from GitHub, Jira and other bots rendered natively.

</td>
<td width="50%" valign="top">

<img src="docs/readme/activity.png" alt="The activity feed with mentions and a reaction">

**Activity**<br>Mentions and reactions to your messages, opened in place.

</td>
</tr>
<tr>
<td width="50%" valign="top">

<img src="docs/readme/settings.png" alt="The settings panel with themes, accents, zoom, notifications and organization">

**Make it yours**<br>Eight themes, seven accents and zoom. Add other organizations' domains to count them as colleagues; everyone else stays out.

</td>
<td width="50%" valign="top">

<img src="docs/readme/shortcuts.png" alt="The keyboard shortcuts overlay">

**Keyboard first**<br>Navigation, formatting and every action have shortcuts. <kbd>⌘/</kbd> lists them. On Linux and Windows, <kbd>⌘</kbd> is <kbd>Ctrl</kbd> and <kbd>⌥</kbd> is <kbd>Alt</kbd>, and the app shows them that way.

</td>
</tr>
</table>

<details>
<summary><b>All eight themes</b></summary>
<br>
<img src="docs/readme/themes.png" alt="The same chat in the Crews Dark, Graphite, Midnight, Nord, Ember, High Contrast, Paper and Sand themes">
</details>

<sub>The screenshots show the demo build with a made-up organization; see [Demo mode](#demo-mode).</sub>

## Install

Download the file for your system from the [latest release](https://github.com/jnavb/crews/releases/latest):

| System | Download | Notes |
|---|---|---|
| **macOS** 12 or later, Apple silicon and Intel | [Crews-macos-universal.zip](https://github.com/jnavb/crews/releases/latest/download/Crews-macos-universal.zip) | Unzip it and move `Crews.app` to Applications. |
| **Linux** x86_64 | [Crews-linux-x86_64.AppImage](https://github.com/jnavb/crews/releases/latest/download/Crews-linux-x86_64.AppImage) | Make it executable (`chmod +x`) and run it. Needs GTK 3 and WebKitGTK 4.1 from the system, which most desktops already have (`libwebkit2gtk-4.1-0` on Debian and Ubuntu). |
| **Windows** x64 (experimental) | [Installer](https://github.com/jnavb/crews/releases/latest/download/Crews-windows-x64-setup.exe) · [Portable zip](https://github.com/jnavb/crews/releases/latest/download/Crews-windows-x64-portable.zip) | The installer adds a Start menu shortcut; the zip runs from any folder. |

None of the builds are signed by Apple or Microsoft, so the first launch shows a warning:

- **macOS** blocks the app. Allow it in System Settings › Privacy & Security › *Open Anyway*, or clear the quarantine flag once:

  ```
  xattr -dr com.apple.quarantine /Applications/Crews.app
  ```
- **Windows** SmartScreen may say it protected your PC: choose *More info* › *Run anyway*.

On Linux there's also a Nix package, see [Nix](#nix).

## Build and run
Crews needs a nightly toolchain (`Cargo.toml` uses the `codegen-backend` feature). `rust-toolchain.toml` pins it, so rustup installs and picks the right one by itself:

```
cargo run
```

On Linux the sign-in window also needs the GTK and WebKitGTK headers. On Debian and Ubuntu:

```
sudo apt install pkg-config libssl-dev libgtk-3-dev libwebkit2gtk-4.1-dev libxdo-dev
```

Run it from the repository root: `resources/` and `images/` are resolved relative to the working directory, unless `CREWS_RESOURCE_DIR` / `CREWS_IMAGE_DIR` point elsewhere.

Signing in opens Microsoft's sign-in page in a separate window (the `crews-login` helper, built alongside the app). It can also be run by hand with `cargo run --bin crews-login`.

### Where the sign-in is kept

By default the sign-in is kept in `access_tokens.json` in the cache folder (`~/Library/Caches/local.crews` on macOS, `~/.cache/crews` on Linux, `%LOCALAPPDATA%\local\crews\cache` on Windows), readable only by your user: the refresh token, which stays valid for weeks and gives access to your chats and files, and the access tokens made from it, which last about an hour.

Set `CREWS_KEYCHAIN=1` to keep the refresh token in the OS credential store instead: the login keychain on macOS (item `local.crews`, account `refresh_token`) or the Secret Service on Linux (GNOME Keyring, KWallet, KeePassXC…). It isn't available on Windows yet. The access tokens stay in the file. For the app started from the Dock or Finder, set it with `launchctl setenv CREWS_KEYCHAIN 1` (until the next restart) before opening it.

- On the first start with it on, a refresh token in `access_tokens.json` is moved into the credential store and removed from the file. `crews-login` keeps handing new tokens over through that file, and the app moves them the same way as soon as it reads them.
- When the credential store can't be used (no Secret Service running, or access to the keychain denied), the refresh token stays in `access_tokens.json`.
- Use the same setting for every Crews sharing the cache (the installed app and any builds from source): one with the keychain on takes the token out of the file, where one with it off looks for it, and that one then asks you to sign in. After turning it off, sign in again.
- It is off by default because macOS ties a keychain item to the binary that created it. Crews is ad-hoc signed, so every new build (a new release, each `cargo` build) is asked once whether it may use the item, and waits until you answer: choose *Always Allow*.
- To remove the stored token, delete the `local.crews` item in Keychain Access (or run `secret-tool clear service local.crews username refresh_token` on Linux).

### macOS

`scripts/bundle-macos.sh` builds the release binaries and wraps them in `target/release/Crews.app`, with the app icon from `resources/macos/AppIcon.icns`. Pass `--install` to also copy it to `~/Applications`.

```
scripts/bundle-macos.sh --install
```

### Nix

The repository exposes a flake with a `crews` package and overlay. Build it from a local checkout:

```
nix build path:.#crews
```

Or add the overlay to your `pkgs`, pointing at the checkout:

```nix
pkgs = import nixpkgs {
  inherit system;
  overlays = [
    (import ./path/to/crews)
  ];
};
```

Without flakes, `import ./.` gives the same overlay.

## Demo mode

The `demo` feature builds Crews signed in to a made-up organization, with no account and no connection to Microsoft. It's for trying the app, working on the UI offline, and the screenshots above.

```
cargo run --features demo
```

The organization, its people, chats, channels and a meeting are described in `demo/org.json`; times there count back from launch, so it always looks current. The demo keeps its own cache and settings folders (`local.crews-demo`), emptied at every start, so it never touches a real account's. `demo/make_images.py` draws the avatars and pictures.

`scripts/shoot-readme.sh` rebuilds every image in `docs/readme/`: the demo walks through a list of scenes (`src/demo/shoot.rs`), saves what the window shows, and `scripts/frame-readme.py` frames the shots with headless Google Chrome. It runs on macOS; keep the mouse away from the window while it does.

## Limitations

Crews is an unofficial client built on the APIs the Teams apps use, and it doesn't cover everything Teams does. Some features are missing, and others may break when Microsoft changes those APIs.

- **Calls and video calls** aren't supported. The call buttons and meeting reminders open the call or meeting in Teams.

## Attribution

- Crews uses icons from [Lucide](https://lucide.dev/). Lucide is licensed under the ISC license.
- Crews bundles the [Inter](https://github.com/rsms/inter) typeface (renamed CrewsInter), licensed under the SIL Open Font License 1.1; see `resources/OFL.txt`.
- Crews uses emoji keywords from [emojilib](https://github.com/muan/emojilib). Emojilib is licensed under the MIT license.

## License

Crews is licensed under the Mozilla Public License 2.0, see `LICENSE`.

Crews is not affiliated with, endorsed by or sponsored by Microsoft. Microsoft Teams is a trademark of Microsoft Corporation.

Crews started as a fork of [Squads](https://github.com/IanTerzo/Squads) by Ian Baldelli, also licensed under the Mozilla Public License 2.0.
