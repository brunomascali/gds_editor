# gds_editor

A GDSII layout editor with design rule checking, written in Rust with [gpui](https://crates.io/crates/gpui-kit).

![The editor showing an AND gate with its output net highlighted](docs/screenshot.png)

## Usage

Run it from the `ui` folder, with or without files to open:

```sh
cd ui
cargo run --release -- testdata/AND2_X1.gds
```

Each file opens in its own tab. Without a file it starts with your recent files, or a few examples the first time.

Use the release build: the debug one is much slower on big layouts. On Linux it needs `libxcb` and `libxkbcommon` (with its X11 part).

The GPU is used when there is one, including on WSL.

## Features

- **Tabs:** work on several layouts at once, each with its own zoom, undo history and DRC results. Copy in one and paste in another.
- **Edit:** move, draw, merge and erase polygons, drag an edge to resize, or type an exact position and size. Everything snaps to a 2.5 nm grid.
- **Labels:** add, move and rename them.
- **Nets:** click a wire with the Net tool to light up everything connected to it, through contacts and vias. Click again for the wire below.
- **Transistors:** every place where poly crosses active is listed with its type, width and length. Click one to zoom to it, and hover it to see its nets.
- **Change a selection:** copy, rotate, mirror, merge, delete or change its layer from the bar that shows up.
- **Measure:** the ruler snaps to polygon edges.
- **Design rules:** run every check, or see violations live while you edit. Click a violation to zoom to it, and hover a rule to read what it means.
- **Cells inside cells:** references, arrays and paths are shown and checked. Only the polygons of the open cell can be edited.
- **Layers:** show, hide or highlight each one. Names and colors follow FreePDK45.

## Shortcuts

| Action | Input |
| --- | --- |
| Open / save / save as | `Ctrl+O` / `Ctrl+S` / `Ctrl+Shift+S` |
| New tab / close tab | `Ctrl+T` / `Ctrl+W` or middle click |
| Next / previous tab | `Ctrl+Tab` / `Ctrl+Shift+Tab` |
| Reorder tabs | drag |
| Select / move / draw / label / ruler / net tool | `S` / `M` / `D` / `L` / `R` / `N` |
| Undo / redo | `Ctrl+Z` / `Ctrl+Shift+Z` |
| Copy / paste, also between tabs | `Ctrl+C` / `Ctrl+V` |
| Rename a label | double-click |
| Select / add to selection | click / `Shift`+click |
| Select an area | drag with the Select tool |
| Delete selection | `Del` |
| Cancel, then unselect | `Esc` |
| Pan / zoom | middle button drag / scroll |
| Fit to window | `F` |
| Show or hide violations | `V` |
| Draw a square / measure in a straight line | hold `Shift` |
| Previous / next violation in the DRC list | `↑` / `↓` |

## Design rules

The rules are in [`gds/rules/freepdk45.toml`](gds/rules/freepdk45.toml) and are used for every layout, so files made for another process will show violations that don't apply to them.

```toml
[layers]
active = 1
poly = 9

[derived]
gate = { and = ["poly", "active"] }

[[rules]]
name = "POLY.1"
description = "Minimum width of poly: 50 nm"
type = "width"
layer = "poly"
min = "50nm"
```

A derived layer combines two others with `and`, `or`, `not` or `xor`. The rule types are:

| Type | Checks | Layers |
| --- | --- | --- |
| `width` | the width of a shape | `layer` |
| `space` | the gap between shapes, optionally only those `wider_than` and `longer_than` a length | `layer`, or `layers` for two |
| `extension` | how far a layer goes past another | `layer`, `past` |
| `enclosure` | the margin of a layer around another, on all sides or with `sides = "opposite"` | `layer`, `around` |
| `overlap` | how far two layers overlap | `layers` |

Set the limit with `min` or `max` (`space` only takes `min`), in `nm` or `um`.

Two more sections tell the editor how to find nets and transistors:

```toml
[connections]
contact = ["source_drain", "poly", "metal1"]
via1 = ["metal1", "metal2"]

[transistors]
channel = "gate"
gate = "poly"
source_drain = "source_drain"
pmos_inside = "nwell"
```

## Project

- `gds/`: reads and writes GDSII, edits polygons, checks the rules and finds the nets.
- `ui/`: the editor.

Run the tests with `cargo test`.

## License

MIT, see [LICENSE](LICENSE). The [Inter](https://rsms.me/inter/) font in `ui/assets/fonts` is under the [SIL Open Font License](ui/assets/fonts/LICENSE.txt). The sample layouts in `ui/testdata` have their own licenses:

- `AND2_X1.gds`, `TEST.gds` and `stdcells.gds` come from the Nangate Open Cell Library, under the [Nangate Open Cell Library License](ui/testdata/LICENSE.txt).
- `heartbeat.gds` comes from [SiliconCompiler](https://github.com/siliconcompiler/siliconcompiler), under the [Apache License 2.0](ui/testdata/heartbeat.LICENSE.txt). The Nangate cells inside it are under the Nangate license above.
