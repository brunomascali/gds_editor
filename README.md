# gds_editor

A GDSII layout viewer written in Rust, with a GDSII parser and an [egui](https://github.com/emilk/egui) UI.

![Screenshot](docs/screenshot.jpg)

## Usage

```sh
cargo run --release -p gds_viewer -- [FILE.gds] [--lyp LAYERS.lyp]
```

```sh
cargo run --release -p gds_viewer -- gds_viewer/testdata/AND2_X1.gds --lyp gds_viewer/testdata/FreePDK45.lyp
```

- `--lyp` loads layer names and colors from a KLayout layer properties file. It's also under **File → Load layer colors**, and the file is remembered between runs.
- Open several files at once in tabs; recent files are listed on the start screen and under **File → Open Recent**.
- Pick the top cell to display in the left panel, and show or hide each layer, polygon or label there.

| Action | Input |
| --- | --- |
| Pan / zoom | drag / scroll |
| Fit to window | `F` |
| Select (smallest polygon under the cursor) / add to selection | click / `Shift`+click |
| Deselect | `Esc` |
| Open / new tab / close tab / close all tabs | `Ctrl+O` / `Ctrl+T` / `Ctrl+W` / `Ctrl+Shift+W` |
| Next / previous tab | `Ctrl+Tab` / `Ctrl+Shift+Tab` |

## Layout

- `gds/`: the GDSII parser crate.
- `gds_viewer/`: the viewer app.

## License

MIT, see [LICENSE](LICENSE). The sample layouts in `gds_viewer/testdata` come from the Nangate Open Cell Library and are under [their own license](gds_viewer/testdata/LICENSE). `gds_viewer/testdata/FreePDK45.lyp` comes from [OpenROAD-flow-scripts](https://github.com/The-OpenROAD-Project/OpenROAD-flow-scripts) and is under the [Apache License 2.0](gds_viewer/testdata/FreePDK45.lyp.LICENSE).
