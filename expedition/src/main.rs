use std::{
    collections::{HashSet, VecDeque},
    env, fs,
};
type P = (i16, i16);
const DIR: [(char, P); 4] = [('U', (0, -1)), ('R', (1, 0)), ('D', (0, 1)), ('L', (-1, 0))];
fn direction(key: char) -> P {
    DIR.iter()
        .find(|(c, _)| *c == key)
        .unwrap_or_else(|| panic!("expected U, R, D or L, got {key:?}"))
        .1
}

fn add(a: P, b: P) -> P {
    (a.0 + b.0, a.1 + b.1)
}
#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
// Log, Bridge and Raft store a cell and an unsigned axis.
enum Wood {
    Tree(P),
    Up(P),
    Log(P, P),
    Bridge(P, P),
    Raft(P, P),
}
use Wood::*;
#[derive(Clone, Debug, Hash, PartialEq, Eq)]
// Keep wood and stumps sorted so equivalent states share one BFS entry.
struct State {
    p: P,
    w: Vec<Wood>,
    stumps: Vec<P>,
}
#[derive(Debug, Default, Clone, Copy)]
enum Boarding {
    #[default]
    Along,
    BlockNorthOnHorizontal,
    Never,
}
#[derive(Debug, Default)]
struct Rules {
    side_step: bool,
    cross_pair: bool,
    rock_only: bool,
    axis_only: bool,
    two: bool,
    step: bool,
    no_end: bool,
    stay_on_ground_push: bool,
    follow: bool,
    solid: bool,
    boarding: Boarding,
    allow_side_push: bool,
    no_pair: bool,
}
struct Game {
    map: Vec<Vec<u8>>,
    r: Rules,
}
impl Game {
    fn parse(s: &str, r: Rules) -> (Self, State) {
        let map: Vec<_> = s.lines().map(|l| l.as_bytes().to_vec()).collect();
        let mut w = vec![];
        let mut player = None;
        for (y, row) in map.iter().enumerate() {
            assert_eq!(row.len(), map[0].len());
            for (x, c) in row.iter().enumerate() {
                let p = (x as i16, y as i16);
                match c {
                    b'T' => w.push(Tree(p)),
                    b'P' => assert!(player.replace(p).is_none()),
                    b'.' | b'#' | b'~' | b'h' => (),
                    _ => panic!("bad cell"),
                }
            }
        }
        (
            Self { map, r },
            State {
                p: player.unwrap(),
                w,
                stumps: vec![],
            },
        )
    }
    fn cell(&self, p: P) -> u8 {
        self.map
            .get(p.1 as usize)
            .and_then(|row| row.get(p.0 as usize))
            .copied()
            .unwrap_or(b'X')
    }
    fn water(&self, p: P) -> bool {
        matches!(self.cell(p), b'~' | b'h')
    }
    fn cells(&self, w: Wood) -> [P; 2] {
        match w {
            Tree(p) | Up(p) => [p, p],
            Raft(p, _) => [p, p],
            Log(p, d) | Bridge(p, d) => [p, if self.r.two { add(p, d) } else { p }],
        }
    }
    fn at(&self, s: &State, p: P) -> Option<usize> {
        s.w.iter().position(|&w| self.cells(w).contains(&p))
    }
    fn clear(&self, s: &State, p: P) -> bool {
        !matches!(self.cell(p), b'#' | b'X') && !s.stumps.contains(&p) && self.at(s, p).is_none()
    }
    fn merge(&self, s: &State, p: P, a: P) -> Option<usize> {
        if self.r.two || self.r.no_pair {
            return None;
        }
        s.w.iter()
            .position(|&w| matches!(w,Bridge(q,b) if q==p && (a==b || self.r.cross_pair)))
    }
    fn place(&self, s: &mut State, p: P, a: P) -> Option<()> {
        if let Some(i) = self.merge(s, p, a) {
            let Bridge(_, base) = s.w[i] else {
                unreachable!()
            };
            s.w[i] = Raft(p, base);
            return Some(());
        }
        let cells = self.cells(Log(p, a));
        if !cells.iter().all(|&q| self.clear(s, q)) {
            return None;
        }
        s.w.push(if cells.iter().all(|&q| self.water(q)) {
            Bridge(p, a)
        } else {
            Log(p, a)
        });
        Some(())
    }
    fn walk(&self, s: &State, p: P) -> bool {
        match self.at(s, p).map(|i| s.w[i]) {
            Some(Log(_, axis)) => {
                let d = (p.0 - s.p.0, p.1 - s.p.1);
                (d.0.abs(), d.1.abs()) == axis && s.stumps.contains(&s.p)
            }
            Some(Bridge(_, axis)) => {
                let d = (p.0 - s.p.0, p.1 - s.p.1);
                match self.r.boarding {
                    Boarding::Along => (d.0.abs(), d.1.abs()) == axis,
                    Boarding::BlockNorthOnHorizontal => !(axis == (1, 0) && d == (0, 1)),
                    Boarding::Never => false,
                }
            }
            Some(Raft(..)) => true,
            Some(_) => false,
            None => {
                !matches!(self.cell(p), b'#' | b'X')
                    && !self.water(p)
                    && !(self.r.solid && s.stumps.contains(&p))
            }
        }
    }
    fn go(&self, s: &State, d: P) -> Option<State> {
        if self.exited(s) {
            return None;
        }
        let q = add(s.p, d);
        if let Some(t) = self.launch(s, d) {
            return Some(t);
        }
        // Sideways dismount failed. Pushing an adjacent object without
        // dismounting is a separate, untested interaction.
        let axis = (d.0.abs(), d.1.abs());
        let sideways = self
            .at(s, s.p)
            .is_some_and(|i| matches!(s.w[i],Bridge(_,a) if a!=axis));
        if sideways && (!self.r.allow_side_push || self.walk(s, q)) {
            return None;
        }
        let mut t = s.clone();
        // Stepping directly from a raft onto a stump failed in the east bay.
        if s.stumps.contains(&q) && self.at(s, s.p).is_some_and(|i| matches!(s.w[i], Raft(..))) {
            return None;
        }
        if self.walk(s, q) {
            t.p = q;
            return Some(t);
        }
        let i = self.at(s, q)?;
        let pushed = t.w.remove(i);
        match pushed {
            w @ (Tree(_) | Up(_)) => {
                if matches!(w, Tree(_)) {
                    t.stumps.push(q);
                    t.stumps.sort()
                }
                let start = add(q, d);
                self.place(
                    &mut t,
                    if self.r.two && d != axis {
                        add(start, d)
                    } else {
                        start
                    },
                    axis,
                )?;
            }
            Log(_, a) if a == axis => {
                if self.r.no_end {
                    return None;
                }
                let dest = add(q, d);
                let onto_stump = t.stumps.contains(&dest) && self.at(&t, dest).is_none();
                if self.water(dest) && !self.r.two {
                    self.place(&mut t, dest, a)?;
                } else if (onto_stump || self.clear(&t, dest)) && !self.water(dest) {
                    t.w.push(Up(dest));
                } else {
                    return None;
                }
            }
            Log(p, a) => {
                let mut dest = p;
                loop {
                    let next = add(dest, d);
                    if self.merge(&t, next, a).is_some() {
                        dest = next;
                        break;
                    }
                    let cells = self.cells(Log(next, a));
                    if !cells.iter().all(|&c| self.clear(&t, c)) {
                        break;
                    }
                    dest = next;
                    if self.r.step || cells.iter().all(|&c| self.water(c)) {
                        break;
                    }
                }
                if dest == p {
                    return None;
                }
                self.place(&mut t, dest, a)?;
                t.p = q
            }
            _ => return None,
        }
        if (self.r.follow
            || matches!(pushed, Log(..) | Up(_))
                && (!self.r.stay_on_ground_push
                    || s.stumps.contains(&q)
                    || matches!(pushed,Log(_,a) if a==axis && s.stumps.contains(&add(q,d)))))
            && self.walk(&t, q)
        {
            t.p = q
        }
        if sideways && t.p != s.p {
            return None;
        }
        t.w.sort();
        Some(t)
    }
    // Push off a tall neighbor. The raft travels opposite the key.
    fn launch(&self, s: &State, key: P) -> Option<State> {
        if self.exited(s) {
            return None;
        }
        let i = self.at(s, s.p)?;
        let Raft(..) = s.w[i] else { return None };
        let support = add(s.p, key);
        let tall = self
            .at(s, support)
            .is_some_and(|j| matches!(s.w[j], Tree(_) | Up(_)));
        if (!tall || self.r.rock_only) && self.cell(support) != b'#' {
            return None;
        }
        self.drift(s, (-key.0, -key.1))
    }
    fn drift(&self, s: &State, d: P) -> Option<State> {
        let i = self.at(s, s.p)?;
        let Raft(_, axis) = s.w[i] else { return None };
        if self.r.axis_only && axis != (d.0.abs(), d.1.abs()) {
            return None;
        }

        let mut dest = s.p;
        loop {
            let next = add(dest, d);
            if next.1 == self.map.len() as i16 {
                dest = next;
                break;
            }
            if !self.water(next) || self.at(s, next).is_some() {
                break;
            }
            dest = next;
            if self.r.side_step && d.1 == 0 {
                break;
            }
        }
        if dest == s.p {
            return None;
        }
        let mut t = s.clone();
        t.p = dest;
        t.w[i] = Raft(dest, axis);
        t.w.sort();
        Some(t)
    }
    // The first row beyond the map represents southward departure.
    fn exited(&self, s: &State) -> bool {
        s.p.1 == self.map.len() as i16
    }
    fn goal(&self, s: &State, g: &str) -> bool {
        match g {
            "board" => self
                .at(s, s.p)
                .is_some_and(|i| matches!(s.w[i], Bridge(..))),
            "south" => self.exited(s),
            "hint" => {
                s.w.iter()
                    .any(|&w| matches!(w,Raft(p,_) if self.cell(p)==b'h'))
            }
            "raft" => s.w.iter().any(|w| matches!(w, Raft(..))),
            "east-setup" => {
                s.p == (8, 4)
                    && s.w.contains(&Tree((7, 4)))
                    && s.w.contains(&Bridge((6, 4), (1, 0)))
            }
            "away-from-east" => s.w.iter().any(|&w| matches!(w,Raft(p,_) if p!=(6,4))),
            "east" => s.w.contains(&Raft((6, 4), (1, 0))),
            "horizontal" => s.w.iter().any(|&w| matches!(w, Raft(_, (1, 0)))),
            "float" => {
                s.w.iter()
                    .any(|&w| matches!(w,Bridge(p,_) if self.cell(p)==b'h'))
            }
            _ => panic!("unknown goal"),
        }
    }
    fn search(&self, start: State, g: &str, limit: usize) -> Option<String> {
        let mut seen = HashSet::from([start.clone()]);
        let mut queue = VecDeque::from([(start, 0usize)]);
        let mut prev = vec![(0, ' ')];
        while let Some((s, id)) = queue.pop_front() {
            if self.goal(&s, g) {
                let mut path = String::new();
                let mut i = id;
                while i != 0 {
                    let (j, c) = prev[i];
                    path.push(c);
                    i = j
                }
                println!("seen {}", prev.len());
                return Some(path.chars().rev().collect());
            }
            for (c, d) in DIR {
                if let Some(t) = self.go(&s, d) {
                    if !seen.insert(t.clone()) {
                        continue;
                    }
                    if prev.len() >= limit {
                        println!("limit {limit} reached");
                        return None;
                    }
                    let next = prev.len();
                    prev.push((id, c));
                    queue.push_back((t, next))
                }
            }
        }
        println!("exhausted {} states", prev.len());
        None
    }
}
fn main() {
    let mut r = Rules::default();
    let mut goal = "south".to_string();
    let mut file = "stages/island".to_string();
    let mut replay = None;
    let mut prefix = String::new();
    let mut limit = 600000;
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--allow-side-push" => r.allow_side_push = true,
            "--cross-pair" => r.cross_pair = true,
            "--rock-only" => r.rock_only = true,
            "--side-step" => r.side_step = true,
            "--axis-only" => r.axis_only = true,
            "--from" => prefix = args.next().unwrap(),
            "--two" => r.two = true,
            "--step" => r.step = true,
            "--stay-on-ground-push" => r.stay_on_ground_push = true,
            "--no-end" => r.no_end = true,
            "--solid" => r.solid = true,
            "--end-follow" | "--ground-follow" => r.stay_on_ground_push = false,
            "--follow" => r.follow = true,
            "--no-bridge" => r.boarding = Boarding::Never,
            "--block-north" => r.boarding = Boarding::BlockNorthOnHorizontal,
            "--no-pair" => r.no_pair = true,

            "--goal" => goal = args.next().unwrap(),
            "--map" => file = args.next().unwrap(),
            "--replay" => replay = Some(args.next().expect("missing sequence")),
            "--limit" => limit = args.next().unwrap().parse().unwrap(),
            _ => panic!("unknown option {arg}"),
        }
    }
    let (game, mut s) = Game::parse(&fs::read_to_string(file).unwrap(), r);
    println!("{:?} goal={goal}", game.r);
    for c in prefix.chars() {
        let d = direction(c);
        s = game.go(&s, d).expect("blocked prefix");
    }
    let Some(path) = replay.or_else(|| game.search(s.clone(), &goal, limit)) else {
        return;
    };
    println!("{path}\n0 {s:?}");
    for (i, c) in path.chars().enumerate() {
        let d = direction(c);
        let Some(t) = game.go(&s, d) else {
            println!("blocked {} {c}", i + 1);
            continue;
        };
        s = t;
        println!("{} {c} {s:?}", i + 1)
    }
    println!("model goal met = {}", game.goal(&s, &goal));
}

#[cfg(test)]
mod tests;
