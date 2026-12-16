#![forbid(unsafe_code)]

use std::env;
use std::io::{self, BufRead, Write};
use std::time::{SystemTime, UNIX_EPOCH};

const N: usize = 5;
const COUNT: usize = N * N;
const NORTH: u8 = 1;
const EAST: u8 = 2;
const SOUTH: u8 = 4;
const WEST: u8 = 8;
const PORTS: [u8; 4] = [NORTH, EAST, SOUTH, WEST];
const SHAPES: [u8; 6] = [5, 10, 3, 6, 12, 9];

fn opposite(dir: u8) -> u8 {
    ((dir << 2) | (dir >> 2)) & 15
}
fn rotate(tile: u8) -> u8 {
    ((tile << 1) | (tile >> 3)) & 15
}
fn next_cell(i: usize, dir: u8) -> Option<usize> {
    match dir {
        NORTH if i / N > 0 => Some(i - N),
        EAST if i % N + 1 < N => Some(i + 1),
        SOUTH if i / N + 1 < N => Some(i + N),
        WEST if i % N > 0 => Some(i - 1),
        _ => None,
    }
}

struct Rng(u64);
impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut x = self.0;
        x = (x ^ (x >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94d049bb133111eb);
        ((x ^ (x >> 31)) % n as u64) as usize
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Garden {
    initial: [u8; COUNT],
    tiles: [u8; COUNT],
    solution: [u8; COUNT],
    seed: Option<u64>,
    moves: usize,
    hints: usize,
}

enum Stop {
    Bloom,
    Closed(usize),
    Edge(usize),
    Loop,
}

impl Garden {
    fn generate(seed: u64) -> Self {
        let mut rng = Rng(seed);
        // DFS tracks visited cells permanently and therefore visits at most COUNT cells.
        // The active stack when we reach the bottom-right cell is the solution path.
        let mut visited = [false; COUNT];
        let mut path = vec![0];
        visited[0] = true;
        while *path.last().expect("the square grid is connected") != COUNT - 1 {
            let at = *path.last().unwrap();
            let choices: Vec<_> = PORTS
                .iter()
                .filter_map(|&d| next_cell(at, d))
                .filter(|&i| !visited[i])
                .collect();
            if choices.is_empty() {
                path.pop();
            } else {
                let to = choices[rng.below(choices.len())];
                path.push(to);
                visited[to] = true;
            }
        }
        let mut solution = [0; COUNT];
        solution[0] = WEST;
        solution[COUNT - 1] = EAST;
        for pair in path.windows(2) {
            let d = PORTS
                .into_iter()
                .find(|&d| next_cell(pair[0], d) == Some(pair[1]))
                .unwrap();
            solution[pair[0]] |= d;
            solution[pair[1]] |= opposite(d);
        }
        let mut initial = [0; COUNT];
        for (i, canonical) in solution.iter().copied().enumerate() {
            let mut tile = if canonical == 0 {
                SHAPES[rng.below(SHAPES.len())]
            } else {
                canonical
            };
            for _ in 0..rng.below(4) {
                tile = rotate(tile);
            }
            initial[i] = tile;
        }
        Self::new(initial, solution, Some(seed))
    }

    fn tutorial() -> Self {
        // The planted solution takes the entire top row and then the right column.
        let mut solution = [0; COUNT];
        solution[..N - 1].fill(WEST | EAST);
        solution[N - 1] = WEST | SOUTH;
        for (i, tile) in solution.iter_mut().enumerate().skip(N) {
            if i % N + 1 == N {
                *tile = if i == COUNT - 1 { NORTH | EAST } else { NORTH | SOUTH };
            }
        }
        let mut initial = solution.map(|t| if t == 0 { NORTH | WEST } else { t });
        initial[2] = rotate(initial[2]);
        initial[N - 1] = rotate(initial[N - 1]);
        Self::new(initial, solution, None)
    }

    fn new(initial: [u8; COUNT], solution: [u8; COUNT], seed: Option<u64>) -> Self {
        let mut board = Self { initial, tiles: initial, solution, seed, moves: 0, hints: 0 };
        if matches!(board.trace().1, Stop::Bloom) {
            board.tiles[0] = rotate(board.tiles[0]);
            // Some elbows keep the entry port after one rotation.
            while matches!(board.trace().1, Stop::Bloom) {
                board.tiles[0] = rotate(board.tiles[0]);
            }
            board.initial = board.tiles;
        }
        board
    }

    fn trace(&self) -> (Vec<usize>, Stop) {
        let (mut i, mut entry) = (0, WEST);
        let mut path = Vec::new();
        let mut visited = [false; COUNT * 4];
        loop {
            if self.tiles[i] & entry == 0 {
                return (path, Stop::Closed(i));
            }
            let state = i * 4 + entry.trailing_zeros() as usize;
            if visited[state] {
                return (path, Stop::Loop);
            }
            visited[state] = true;
            path.push(i);
            let exit = self.tiles[i] ^ entry;
            if i == COUNT - 1 && exit == EAST {
                return (path, Stop::Bloom);
            }
            let Some(next) = next_cell(i, exit) else {
                return (path, Stop::Edge(i));
            };
            i = next;
            entry = opposite(exit);
        }
    }

    fn spin(&mut self, i: usize) {
        self.tiles[i] = rotate(self.tiles[i]);
        self.moves = self.moves.saturating_add(1);
    }

    fn hint(&mut self) -> Option<usize> {
        if matches!(self.trace().1, Stop::Bloom) {
            return None;
        }
        let i = self.solution.iter().enumerate().find_map(|(i, &tile)| {
            (tile != 0 && self.tiles[i] != tile).then_some(i)
        })?;
        self.tiles[i] = self.solution[i];
        self.hints = self.hints.saturating_add(1);
        Some(i)
    }

    fn reset(&mut self) {
        self.tiles = self.initial;
        self.moves = 0;
        self.hints = 0;
    }
}

fn coord(i: usize) -> String {
    format!("{}{}", char::from(b'A' + (i % N) as u8), i / N + 1)
}
fn parse_coord(s: &str) -> Option<usize> {
    let b = s.as_bytes();
    if b.len() == 2 {
        let col = b[0].to_ascii_uppercase();
        if (b'A'..b'A' + N as u8).contains(&col) && (b'1'..b'1' + N as u8).contains(&b[1]) {
            return Some((b[1] - b'1') as usize * N + (col - b'A') as usize);
        }
    }
    None
}
fn glyph(tile: u8) -> &'static str {
    match tile {
        5 => "||",
        10 => "--",
        3 => "NE",
        6 => "ES",
        12 => "SW",
        9 => "WN",
        _ => "??",
    }
}

fn render<W: Write>(board: &Garden, out: &mut W) -> io::Result<()> {
    let (path, stop) = board.trace();
    match board.seed {
        Some(seed) => writeln!(out, "\nSignal Garden | seed {seed}"),
        None => writeln!(out, "\nSignal Garden | tutorial"),
    }?;
    writeln!(out, "           A     B     C     D     E")?;
    for row in 0..N {
        write!(out, " {} {:>5} ", row + 1, if row == 0 { "SUN >" } else { "" })?;
        for col in 0..N {
            let i = row * N + col;
            let tile = glyph(board.tiles[i]);
            if path.contains(&i) {
                write!(out, "[{tile}]  ")?;
            } else {
                write!(out, " {tile}   ")?;
            }
        }
        if row + 1 == N {
            write!(out, "> BLOOM")?;
        }
        writeln!(out)?;
    }
    match stop {
        Stop::Bloom => writeln!(out, "Bloom! Your light reached the flower."),
        Stop::Closed(i) => writeln!(out, "Beam blocked at {}.", coord(i)),
        Stop::Edge(i) => writeln!(out, "Beam leaves the garden at {}.", coord(i)),
        Stop::Loop => writeln!(out, "The beam is looping."),
    }?;
    writeln!(out, "Rotations: {} | Hints: {}", board.moves, board.hints)
}

const HELP: &str = "Rotate tiles clockwise to bring sunlight into the west of A1 and out the east of E5.
[Brackets] show lit tiles. -- is west/east, || is north/south, and letters mark elbow ports.
Commands: r C1 (rotate), hint (fix one tile), reset, daily, seed 42, tutorial, help, quit.
Try the tutorial with r C1, then rotate E1 until the beam bends south.";
const USAGE: &str = "Usage: signal-garden [--daily | --seed NUMBER | --tutorial | --help]
No flags starts the daily puzzle (UTC). No downloads or accounts needed.";

fn daily_seed() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() / 86_400)
}

fn play<R: BufRead, W: Write>(mut board: Garden, mut input: R, mut out: W) -> io::Result<()> {
    writeln!(out, "{HELP}")?;
    render(&board, &mut out)?;
    let mut line = String::new();
    loop {
        write!(out, "garden> ")?;
        out.flush()?;
        line.clear();
        if input.read_line(&mut line)? == 0 {
            return Ok(());
        }
        let lower = line.trim().to_ascii_lowercase();
        let args: Vec<_> = lower.split_whitespace().collect();
        match args.as_slice() {
            [] => continue,
            ["quit" | "q"] => return Ok(()),
            ["help" | "?"] => {
                writeln!(out, "{HELP}")?;
                continue;
            }
            ["r" | "rotate", cell] => {
                let Some(i) = parse_coord(cell) else {
                    writeln!(out, "Use A1 through E5, e.g. r C1.")?;
                    continue;
                };
                board.spin(i);
            }
            ["hint"] => match board.hint() {
                Some(i) => writeln!(out, "Adjusted {} toward one possible solution.", coord(i))?,
                None => writeln!(out, "No hint needed; the flower is lit.")?,
            },
            ["reset"] => board.reset(),
            ["daily"] => board = Garden::generate(daily_seed()),
            ["tutorial"] => board = Garden::tutorial(),
            ["seed", seed] => match seed.parse() {
                Ok(s) => board = Garden::generate(s),
                Err(_) => {
                    writeln!(out, "Seed must be an unsigned 64-bit integer.")?;
                    continue;
                }
            },
            _ => {
                writeln!(out, "I don't know that command. Type help.")?;
                continue;
            }
        }
        render(&board, &mut out)?;
    }
}

fn main() -> std::process::ExitCode {
    use std::process::ExitCode;
    let args: Vec<_> = env::args().skip(1).collect();
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    let board = match args.as_slice() {
        [] | ["--daily"] => Garden::generate(daily_seed()),
        ["--tutorial"] => Garden::tutorial(),
        ["--help" | "-h"] => {
            println!("{USAGE}\n\n{HELP}");
            return ExitCode::SUCCESS;
        }
        ["--seed", seed] => match seed.parse() {
            Ok(s) => Garden::generate(s),
            Err(_) => {
                eprintln!("Seed must be an unsigned 64-bit integer.\n{USAGE}");
                return ExitCode::from(2);
            }
        },
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match play(board, io::stdin().lock(), io::stdout().lock()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) if e.kind() == io::ErrorKind::BrokenPipe => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("Signal Garden: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seeded_boards_start_unsolved_and_hints_finish() {
        for seed in (0..256).chain([u64::MAX]) {
            let mut board = Garden::generate(seed);
            assert_eq!(board, Garden::generate(seed));
            assert!(board.tiles.iter().all(|t| SHAPES.contains(t)));
            assert!(!matches!(board.trace().1, Stop::Bloom));
            for _ in 0..COUNT {
                if board.hint().is_none() {
                    break;
                }
            }
            assert!(matches!(board.trace().1, Stop::Bloom), "seed {seed}");
            board.reset();
            assert_eq!(board, Garden::generate(seed));
        }
        assert_ne!(Garden::generate(0).tiles, Garden::generate(1).tiles);
    }

    #[test]
    fn tutorial_is_solvable_through_user_commands() {
        let mut out = Vec::new();
        play(Garden::tutorial(), &b"r C1\nr E1\nr E1\nr E1\nquit\n"[..], &mut out).unwrap();
        let transcript = String::from_utf8(out).unwrap();
        assert!(transcript.contains("Beam blocked at C1."));
        assert!(transcript.contains("Bloom! Your light reached the flower."));
        assert!(transcript.contains("Rotations: 4 | Hints: 0"));
    }

    #[test]
    fn rotate_and_edges_are_total_on_valid_tiles() {
        for t in SHAPES {
            assert!(SHAPES.contains(&rotate(t)));
            assert_eq!(rotate(rotate(rotate(rotate(t)))), t);
        }
        assert!(next_cell(N - 1, EAST).is_none());
        assert!(next_cell(N, WEST).is_none());
        assert!(next_cell(0, NORTH).is_none());
        assert!(next_cell(COUNT - 1, SOUTH).is_none());
    }

    #[test]
    fn bad_input_and_eof_are_safe() {
        for invalid in ["A0", "A6", "F1", "Ａ1", "A10", "", "1A"] {
            assert_eq!(parse_coord(invalid), None);
        }
        assert_eq!(parse_coord("e5"), Some(COUNT - 1));
        let mut out = Vec::new();
        play(Garden::tutorial(), &b"r A0\nseed -1\nxyz\n"[..], &mut out).unwrap();
        let transcript = String::from_utf8(out).unwrap();
        assert!(transcript.contains("Use A1 through E5"));
        assert!(transcript.contains("unsigned 64-bit integer"));
        assert!(transcript.contains("I don't know that command."));
    }
}
