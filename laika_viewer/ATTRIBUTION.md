# Asset Attribution

Every third-party font and graphic asset bundled with `laika_viewer` is permissively licensed:

| Path | Upstream Source | License | License File |
| --- | --- | --- | --- |
| `assets/text/NotoSans-Regular.subset.ttf`, `assets/text/NotoSansSymbols-Regular.subset.ttf`, `assets/text/NotoSansSymbols2-Regular.subset.ttf`, `assets/text/NotoSans-Regular.ttf` | Google Noto Fonts (`NotoSans`, `NotoSansSymbols`, `NotoSansSymbols2`) — the three `*.subset.ttf` files (`60 KB` total) are embedded via `include_bytes!` into `egui::FontDefinitions` (`crates/ui-egui/src/fonts.rs`), while `NotoSans-Regular.ttf` is loaded on native CLI diagram builds (`apps/laika-viewer-cli/src/scenes.rs`) | SIL Open Font License 1.1 | `assets/text/OFL.txt` |
| `assets/stage/NewCM*.otf` | Antonis Tsolomitis, New Computer Modern 8.1.1 (`NewCM10-Book`, `NewCM10-Bold`, `NewCMMath-Book`, `NewCMMono10-Book` from CTAN) | GUST Font License 1.0 | `assets/stage/FONTS.md` |
| `assets/stage/logo-brg.png`, `assets/stage/logo-eth.png` | Block Research Group / ETH Zurich presentation deck marks | Institutional slide assets (`examples/stage/`) | `assets/stage/FONTS.md` |
