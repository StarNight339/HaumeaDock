# Third-Party Notices

HaumeaDock itself is licensed under the MIT License (see `LICENSE`).

This software includes or links to third-party components that are distributed
under their own licenses, listed below.

## Fonts (bundled in the executable)

| Font | Source | License |
|---|---|---|
| Inter | https://github.com/rsms/inter | SIL Open Font License 1.1 |
| Noto Sans Thai | https://github.com/notofonts/thai | SIL Open Font License 1.1 |

The full license text for each font is in `assets/fonts/` (`Inter-OFL.txt`,
`NotoSansThai-OFL.txt`) and is included in every release archive.

## Rust crates

HaumeaDock is built with open-source Rust crates (for example `eframe`/`egui`,
`windows`, `serde`, `toml`, `tray-icon`), mostly licensed under MIT and/or
Apache-2.0.

The complete list of crates, their versions and full license texts is generated
automatically at release time with [`cargo-about`](https://github.com/EmbarkStudios/cargo-about)
and shipped as `THIRD_PARTY_LICENSES.md` inside each release archive.

To generate it locally:

```sh
cargo install cargo-about --locked --features cli
cargo about generate about.hbs > THIRD_PARTY_LICENSES.md
```
