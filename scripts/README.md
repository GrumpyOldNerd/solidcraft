# Form Extrude: the scripts behind the measured table

Each file is one command script for the CLI. Run one with

    solidcraft-cli run --results --timings <script>

`--results` prints every step's result, the last one being `inspect.measure` (volume, area, `closed`, and the
kernel's vertex, edge, face and shell counts). `--timings` adds the milliseconds per command: `form.extrude` is the
cage, `form.prototype.commit` is Finish. A script whose name starts with `refused_`, and the five scripts noted
below, stop at the step that refuses: the CLI exits 1, prints the message on stderr and gives `error` with the
step in the JSON.

Every script draws its profile in a sketch named P, runs `form.extrude` on it and finishes at a CAD fit tolerance
of 0.01 mm. Distance is 10 mm and `layers` is 1 unless noted.

## Table rows

| Row of the table | Script | Expected |
|---|---|---|
| Rectangle 40 × 30, 14 segments | `rectangle_14.json` | 40 · 30 · 10 = 12000 mm³ |
| Same, open ends | `rectangle_14_open.json` | sheet of 2 (40 + 30) · 10 = 1400 mm² |
| Circle r 10, 16 / 64 segments | `circle_16.json`, `circle_64.json` | 1000 π = 3141.593 mm³ |
| Slot 40 × 16, 16 / 48 segments | `slot_16.json`, `slot_48.json` | (40 · 16 + 64 π) · 10 = 8410.619 mm³ |
| Rounded rectangle 40 × 30, r 5, 32 segments | `rounded_rectangle_32.json` | (1200 − 100 + 25 π) · 10 = 11785.398 mm³ |
| NACA 2412 spline, chord 100, distance 60, 40 / 80 segments | `naca2412_40.json`, `naca2412_80.json` (three layers) | the volume `naca2412_reference.json` measures: the same sketch through `solid.extrude` |
| Hexagon, circumradius 20, 12 segments | `hexagon_12.json` | 600 √3 · 10 = 10392.305 mm³ |
| Triangle 30 × 40, 12 / 24 segments | `triangle_12.json`, `triangle_24.json` | 30 · 40 / 2 · 10 = 6000 mm³ |
| Triangle 30 × 40, 6, 8, 16 segments: Finish asks for a larger tolerance | `triangle_6.json`, `triangle_8.json`, `triangle_16.json` | exit 1 at `form.prototype.commit`; the message names the tolerance |

## Refusals and limits named in the text

| Statement | Script | Expected |
|---|---|---|
| An inner loop is refused | `refused_inner_loop.json` | "these curves make 2 separate runs" |
| An open arc is refused | `refused_open_arc.json` | "these curves leave it open" |
| L, T, U and plus sign with closed ends are refused | `refused_l_shape_12.json`, `refused_l_shape_256.json`, `refused_t_shape_16.json`, `refused_t_shape_256.json`, `refused_u_shape_24.json`, `refused_u_shape_256.json`, `refused_plus_12.json`, `refused_plus_48.json`, `refused_plus_256.json` | the message points to Fill Hole |
| The same four with open ends give sheets of outline length × 10 | `l_shape_12_open.json`, `t_shape_16_open.json`, `u_shape_24_open.json`, `plus_12_open.json` | 800, 1600, 1800 and 1200 mm² |
| A circle with closed ends is refused at 120 segments and passes at 116 | `circle_120.json`, `circle_128.json`; `circle_116.json` | exit 1 at `form.extrude`, "this extrusion has 1920 cage faces and a Form Extrude takes at most 1875" (2176 for 128); 116 finishes (about 7 s) to 3141.488 mm³ |
| The surface bulges past the profile where a straight side runs tangent into an arc | `slot_16.json`, `bar_arc_48.json` | read it from `bbox`: the straight sides are at y = 0 and y = 16 |

## Pictures

`solidcraft-cli snapshot <script> --out <name>.png --width 1280 --height 720 --view iso` renders the model a
script ends with. The six pictures are `rectangle_14.json`, `circle_32.json`, `slot_32.json`,
`rounded_rectangle_32.json`, `bar_arc_48.json` and `naca2412_40.json`.
