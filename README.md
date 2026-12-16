# Signal Garden

A tiny terminal puzzle: rotate mirrors until sunlight reaches a flower.

```text
          A     B     C     D     E
 1 SUN > [--]  [--]   ||    --    WN
 2        WN    WN    WN    WN    ||
 3        WN    WN    WN    WN    ||
 4        WN    WN    WN    WN    ||
 5        WN    WN    WN    WN    NE   > BLOOM
```

Light enters from the west of **A1**. Route it to the east edge of **E5**.
Brackets show the tiles the light reaches. Anything off the route can be ignored.

## Play

With Rust 1.70 or later and Cargo, from a clone of this repository:

```sh
cargo run --offline -- --tutorial
cargo run --offline -- --daily
cargo run --offline -- --seed 42
```

Rotate a tile clockwise with `r C1`. In the tutorial, start there, then
rotate **E1** until the light bends down. `--` connects west/east,
`||` connects north/south, and `NE`, `ES`, `SW`, and `WN` are elbow
ports. If the beam stops, the board tells you where.

| Command | What it does |
| --- | --- |
| `r C1` | Rotate column C, row 1 |
| `hint` | Fix one tile toward a known solution |
| `reset` | Restore the current puzzle and clear both counters |
| `seed 42` | Play a shareable board from a numeric seed |
| `daily` | Play today's board |
| `tutorial` | Return to the tutorial |
| `help` / `quit` | View help / exit |

The daily seed is the number of complete UTC days since 1970-01-01.
Share the seed printed above the board so someone can play the same puzzle
after midnight.

## How it works

A seeded depth-first search plants a connected, non-repeating path in the
5×5 board. Its tiles are rotated and the rest of the board is filled with
decoys. Every board has a solution, but the game accepts any route that
delivers light to the flower, not only the planted route. A beam is traced by
cell and incoming direction.

The terminal interface is line-based and ASCII; there are no third-party
crates, graphics assets, accounts, or network requests.

```sh
cargo test --locked --offline
cargo fmt --check
cargo clippy --locked --offline --all-targets -- -D warnings
```

