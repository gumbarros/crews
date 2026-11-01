# Crews
Crews is a native, lightweight, unofficial client for Microsoft Teams, written in Rust with [iced](https://iced.rs).
It only works with accounts that are part of an organization, such as school or work accounts.

Crews keeps everything from outside your organization out: chats with people of other tenants, guests from elsewhere, and shared channels hosted by others. If other organizations count as colleagues, like the rest of a corporate group, add their domains in Settings (⌘,) › Organization.

## Build and run
Crews needs the nightly toolchain (`Cargo.toml` uses the `codegen-backend` feature).

```
cargo +nightly run
```

Run it from the repository root: `resources/` and `images/` are resolved relative to the working directory, unless `CREWS_RESOURCE_DIR` / `CREWS_IMAGE_DIR` point elsewhere.

Signing in opens Microsoft's sign-in page in a separate window (the `crews-login` helper, built alongside the app). It can also be run by hand with `cargo +nightly run --bin crews-login`.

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

## Attribution

- Crews uses icons from [Lucide](https://lucide.dev/). Lucide is licensed under the ISC license.
- Crews bundles the [Inter](https://github.com/rsms/inter) typeface (renamed CrewsInter), licensed under the SIL Open Font License 1.1; see `resources/OFL.txt`.
- Crews uses emoji keywords from [emojilib](https://github.com/muan/emojilib). Emojilib is licensed under the MIT license.
- The ferris icon used is made by [Karen Rustad Tölva](https://rustacean.net/), dedicated to the public domain under [CC0 1.0](https://creativecommons.org/publicdomain/zero/1.0/).

## Acknowledgments

Thanks to [Brian Stadnicki](https://github.com/BrianStadnicki/opercom-web-app) and Opercom for helping in figuring out some of the API, especially regarding activities, and to [Eion Robb](https://github.com/EionRobb/purple-teams) and Purple Teams for clearing up a lot about how authentication works.

## License

Crews is licensed under the Mozilla Public License 2.0, see `LICENSE`.

Crews is not affiliated with, endorsed by or sponsored by Microsoft. Microsoft Teams is a trademark of Microsoft Corporation.

Crews started as a fork of [Squads](https://github.com/IanTerzo/Squads) by Ian Baldelli, also licensed under the Mozilla Public License 2.0.
