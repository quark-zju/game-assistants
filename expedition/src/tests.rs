use super::*;
const MAP: &str = include_str!("../stages/island");
const RIGHT: &str = "UUURRRRURRRRDDDL";
const PAIR: &str = "UUURRRRRURRRRDDDLUUULLD";
fn run(g: &Game, mut s: State, path: &str) -> State {
    for c in path.chars() {
        s = g.go(&s, direction(c)).unwrap()
    }
    s
}
#[test]
fn island_resource_matches_stage() {
    let raw = include_str!("../stages/island-2130.txt");
    let (g, _) = Game::parse(MAP, Rules::default());
    let mut count = 0;
    for (y, line) in raw.lines().enumerate() {
        for (x, c) in line.bytes().enumerate() {
            let p = (x as i16, y as i16);
            if c != b'?' {
                assert_eq!(g.cell(p), c, "{p:?}");
                count += 1
            } else {
                assert!(g.water(p) || p == (4, 6))
            }
        }
    }
    assert_eq!(count, 43);
}
#[test]
fn north_bank_observation() {
    let (mut g, s) = Game::parse(MAP, Rules::default());
    let left = run(&g, s, "UUUURRURRD");
    assert!(left.w.contains(&Bridge((3, 4), (1, 0))));
    let middle = run(&g, left, "RDRURRD");
    assert!(middle.w.contains(&Bridge((6, 4), (1, 0))));
    let bank = run(&g, middle, "D");
    assert_eq!(bank.p, (6, 3));
    assert_eq!(
        bank.w,
        [Tree((7, 4)), Bridge((3, 4), (1, 0)), Bridge((6, 4), (1, 0))]
    );
    assert_eq!(bank.stumps, [(2, 1), (5, 2)]);
    for mode in [
        Boarding::Along,
        Boarding::BlockNorthOnHorizontal,
        Boarding::Never,
    ] {
        g.r.boarding = mode;
        let mut t = bank.clone();
        for _ in 0..2 {
            let next = g.go(&t, (0, 1));
            assert!(next.is_none());
            t = next.unwrap_or(t);
            assert_eq!(t, bank);
        }
    }
}
#[test]
fn east_boarding_and_side_exit_observations() {
    let (mut g, s) = Game::parse(MAP, Rules::default());
    let bank = run(&g, s, "UUUURRURRDRDRURRDD");
    let east = run(&g, bank.clone(), "R");
    assert_eq!(east.p, (7, 3));
    let felled = run(&g, east, "D");
    assert_eq!(felled.p, (7, 3));
    assert_eq!(
        felled.w,
        [
            Log((7, 5), (0, 1)),
            Bridge((3, 4), (1, 0)),
            Bridge((6, 4), (1, 0))
        ]
    );
    let stump = run(&g, felled, "D");
    assert_eq!(stump.p, (7, 4));
    assert_eq!(stump.stumps, [(2, 1), (5, 2), (7, 4)]);
    for mode in [Boarding::Along, Boarding::BlockNorthOnHorizontal] {
        g.r.boarding = mode;
        for allow in [false, true] {
            g.r.allow_side_push = allow;
            let mut aboard = run(&g, stump.clone(), "L");
            let mut expected = stump.clone();
            expected.p = (6, 4);
            assert_eq!(aboard, expected);
            for d in [(0, 1), (0, 1), (0, -1)] {
                let next = g.go(&aboard, d);
                assert!(next.is_none());
                aboard = next.unwrap_or(aboard);
                assert_eq!(aboard, expected);
            }
            assert_eq!(run(&g, aboard, "R"), stump);
        }
    }
    assert_eq!(g.search(bank, "board", 1000).unwrap().len(), 4);
    g.r.boarding = Boarding::Never;
    assert!(g.go(&stump, (-1, 0)).is_none());
    let (mut g, mut t) = Game::parse(".~.\n.P.", Rules::default());
    t.w.push(Bridge((1, 0), (1, 0)));
    assert!(g.go(&t, (0, -1)).is_none());
    g.r.boarding = Boarding::BlockNorthOnHorizontal;
    assert!(g.go(&t, (0, -1)).is_some());
}
#[test]
fn board_land_log_from_stump() {
    let (g, s) = Game::parse(MAP, Rules::default());
    let mut expected = run(&g, s, "UUUURRURRDRDRURRDDRDDLR");
    assert_eq!(expected.p, (7, 4));
    assert_eq!(
        expected.w,
        [
            Log((7, 5), (0, 1)),
            Bridge((3, 4), (1, 0)),
            Bridge((6, 4), (1, 0))
        ]
    );
    let stump = expected.clone();
    expected.p = (7, 5);
    assert_eq!(run(&g, stump, "D"), expected);
}
#[test]
fn dismount_land_log_sideways() {
    let (g, s) = Game::parse(MAP, Rules::default());
    let t = run(&g, s, "UUUURRURRDRDRURRDDRDDLRD");
    assert_eq!(t.p, (7, 5));
    assert!(t.w.contains(&Log(t.p, (0, 1))));
    let mut expected = t.clone();
    expected.p = (6, 5);
    assert_eq!(run(&g, t, "L"), expected);
}
const MIDDLE_LOG_PREFIX: &str = "UUUURRURRDRDRURRLDR";
#[test]
fn east_from_middle_stump_boards() {
    let (g, s) = Game::parse(MAP, Rules::default());
    let before = run(&g, s, "UUUURRURRDRDRURR");
    assert_eq!(before.p, (6, 1));
    let mut expected = run(&g, before, "LD");
    assert_eq!(expected.p, (5, 2));
    assert_eq!(expected.stumps, [(2, 1), (5, 2)]);
    assert_eq!(
        expected.w,
        [Tree((7, 4)), Log((6, 2), (1, 0)), Bridge((3, 4), (1, 0))]
    );
    let after = run(&g, expected.clone(), "R");
    expected.p = (6, 2);
    assert_eq!(after, expected);
}
#[test]
fn west_from_ground_tips_onto_middle_stump() {
    let (g, s) = Game::parse(MAP, Rules::default());
    let aboard = run(&g, s, MIDDLE_LOG_PREFIX);
    let east = run(&g, aboard.clone(), "R");
    assert_eq!(east.p, (7, 2));
    assert_eq!(east.w, aboard.w);
    let t = run(&g, east, "L");
    assert_eq!(t.p, (6, 2));
    assert_eq!(t.stumps, aboard.stumps);
    assert_eq!(t.w, [Tree((7, 4)), Up((5, 2)), Bridge((3, 4), (1, 0))]);
}
#[test]
fn refell_west_and_inspect_stump() {
    let (g, s) = Game::parse(MAP, Rules::default());
    let aboard = run(&g, s, MIDDLE_LOG_PREFIX);
    let t = run(&g, aboard.clone(), "RLL");
    assert_eq!(t.p, (5, 2));
    assert_eq!(t.stumps, [(2, 1), (5, 2)]);
    assert_eq!(
        t.w,
        [Tree((7, 4)), Log((4, 2), (1, 0)), Bridge((3, 4), (1, 0))]
    );
    let inspected = run(&g, t.clone(), "R");
    assert_eq!(inspected.p, (6, 2));
    assert_eq!(inspected.w, t.w);
    assert_eq!(inspected.stumps, aboard.stumps);
}
#[test]
fn board_refelled_log_from_east() {
    let (g, s) = Game::parse(MAP, Rules::default());
    let aboard = run(&g, s, MIDDLE_LOG_PREFIX);
    let stump = run(&g, aboard, "RLL");
    assert_eq!(stump.p, (5, 2));
    let mut expected = stump.clone();
    expected.p = (4, 2);
    assert!(expected.w.contains(&Log(expected.p, (1, 0))));
    assert_eq!(run(&g, stump, "L"), expected);
}
#[test]
fn direct_fall_onto_floating_log() {
    let (g, s) = Game::parse(MAP, Rules::default());
    let mut t = run(&g, s, MIDDLE_LOG_PREFIX);
    for (c, p) in "UDRRDDL"
        .chars()
        .zip([(6, 1), (6, 2), (7, 2), (8, 2), (8, 3), (8, 4), (8, 4)])
    {
        t = run(&g, t, &c.to_string());
        assert_eq!(t.p, p);
        assert!(t.w.contains(&Bridge((3, 4), (1, 0))));
        if t.p == (8, 4) && t.w.contains(&Tree((7, 4))) {
            assert!(g.goal(&t, "east-setup"))
        }
    }
    assert_eq!(t.w, [Bridge((3, 4), (1, 0)), Raft((6, 4), (1, 0))]);
    assert_eq!(t.stumps, [(2, 1), (5, 2), (7, 4)]);
}
#[test]
fn boarding_from_east_does_not_move_raft() {
    let (g, s) = Game::parse(MAP, Rules::default());
    let mut expected = run(&g, run(&g, s, MIDDLE_LOG_PREFIX), "UDRRDDL");
    assert_eq!(expected.p, (8, 4));
    let stump = run(&g, expected.clone(), "L");
    expected.p = (7, 4);
    assert_eq!(stump, expected);
    let aboard = run(&g, stump, "L");
    expected.p = (6, 4);
    assert_eq!(aboard, expected);
    assert_eq!(aboard.w, [Bridge((3, 4), (1, 0)), Raft((6, 4), (1, 0))]);
}
#[test]
fn west_blocked_with_float_present() {
    let (g, s) = Game::parse(MAP, Rules::default());
    let t = run(&g, run(&g, s, MIDDLE_LOG_PREFIX), "UDRRDDLLL");
    assert_eq!(t.p, (6, 4));
    assert_eq!(t.w, [Bridge((3, 4), (1, 0)), Raft((6, 4), (1, 0))]);
    assert!(g.go(&t, (-1, 0)).is_none());
}
#[test]
fn south_dismount_after_direct_merge() {
    let (g, s) = Game::parse(MAP, Rules::default());
    let aboard = run(&g, run(&g, s, MIDDLE_LOG_PREFIX), "UDRRDDLLL");
    assert_eq!(aboard.p, (6, 4));
    let shore = run(&g, aboard.clone(), "D");
    assert_eq!(shore.p, (6, 5));
    assert_eq!(shore.w, [Bridge((3, 4), (1, 0)), Raft((6, 4), (1, 0))]);
    assert_eq!(shore.stumps, [(2, 1), (5, 2), (7, 4)]);
    assert_eq!(shore.w, aboard.w);
}
#[test]
fn observed_perpendicular_stop_at_step_23() {
    let (g, s) = Game::parse(MAP, Rules::default());
    let left = run(&g, s, "UUUURURD");
    assert_eq!(left.w, [Tree((5, 2)), Tree((7, 4)), Log((2, 2), (0, 1))]);
    let middle = run(&g, left, "RDRRRDL");
    assert_eq!(
        middle.w,
        [Tree((7, 4)), Log((2, 2), (0, 1)), Log((4, 2), (1, 0))]
    );
    let stopped = run(&g, middle, "ULLLLDLR");
    assert_eq!(stopped.p, (2, 2));
    assert_eq!(
        stopped.w,
        [Tree((7, 4)), Log((3, 2), (0, 1)), Log((4, 2), (1, 0))]
    );
    assert_eq!(stopped.stumps, [(2, 1), (5, 2)]);
}
#[test]
fn observed_steps_24_to_31() {
    let (g, s) = Game::parse(MAP, Rules::default());
    let mut t = run(&g, s, "UUUURURDRDRRRDLULLLLDLR");
    let players = [
        (2, 3),
        (3, 3),
        (3, 2),
        (4, 2),
        (5, 2),
        (5, 1),
        (6, 1),
        (6, 2),
    ];
    for (i, (c, p)) in "DRURRURD".chars().zip(players).enumerate() {
        let step = 24 + i;
        t = run(&g, t, &c.to_string());
        let left = if step < 26 {
            Log((3, 2), (0, 1))
        } else {
            Up((3, 1))
        };
        let middle = match step {
            24..=26 => Log((4, 2), (1, 0)),
            27 => Up((5, 2)),
            28..=30 => Log((6, 2), (1, 0)),
            31 => Bridge((6, 4), (1, 0)),
            _ => unreachable!(),
        };
        assert_eq!(t.p, p, "step {step}");
        assert_eq!(t.w, [Tree((7, 4)), left, middle], "step {step}");
        assert_eq!(t.stumps, [(2, 1), (5, 2)]);
    }
}
#[test]
fn observed_steps_32_to_46() {
    let (g, s) = Game::parse(MAP, Rules::default());
    let mut t = run(&g, s, "UUUURURDRDRRRDLULLLLDLRDRURRURD");
    let players = [
        (5, 2),
        (4, 2),
        (3, 2),
        (2, 2),
        (2, 1),
        (3, 1),
        (4, 1),
        (5, 1),
        (5, 0),
        (6, 0),
        (6, 1),
        (6, 2),
        (6, 3),
        (6, 4),
        (3, 4),
    ];
    for (i, (c, p)) in "LLLLURRRURDDDDR".chars().zip(players).enumerate() {
        let step = 32 + i;
        t = run(&g, t, &c.to_string());
        assert_eq!(t.p, p, "step {step}");
        assert_eq!(t.stumps, [(2, 1), (5, 2)]);
        let tree = Tree((7, 4));
        if step < 42 {
            let left = match step {
                32..=36 => Up((3, 1)),
                37 => Log((4, 1), (1, 0)),
                38 => Up((5, 1)),
                _ => Log((6, 1), (1, 0)),
            };
            assert_eq!(t.w, [tree, left, Bridge((6, 4), (1, 0))], "step {step}");
        } else {
            let raft = if step == 46 { (3, 4) } else { (6, 4) };
            assert_eq!(t.w, [tree, Raft(raft, (1, 0))], "step {step}");
        }
    }
}
#[test]
fn observed_return_after_tree_launch() {
    let (g, s) = Game::parse(MAP, Rules::default());
    let west = run(&g, s, "UUUURURDRDRRRDLULLLLDLRDRURRURDLLLLURRRURDDDDR");
    let back = run(&g, west, "UURRRRRDDLUULLLLLDD");
    assert_eq!(back.p, (3, 4));
    assert!(back.w.contains(&Bridge((6, 4), (1, 0))));
    let hint = run(&g, back, "L");
    assert_eq!(hint.p, (5, 4));
    assert!(g.goal(&run(&g, hint, "U"), "south"));
}
#[test]
fn entrance() {
    let (g, s) = Game::parse(MAP, Rules::default());
    let t = run(&g, s.clone(), "UR");
    assert_eq!(t.p, (1, 4));
    for (_, d) in &DIR[..3] {
        assert!(g.go(&t, *d).is_none())
    }
    assert_eq!(run(&g, t, "LD"), s)
}
#[test]
fn observed() {
    let (g, s) = Game::parse(MAP, Rules::default());
    let t = run(&g, s.clone(), RIGHT);
    assert_eq!(t.stumps, [(7, 4)]);
    assert!(t.w.contains(&Bridge((6, 4), (1, 0))));
    assert!(g.at(&t, (5, 4)).is_none());
    let t = run(&g, s, "UUUURURD");
    assert_eq!(t.stumps, [(2, 1)]);
    assert!(t.w.contains(&Log((2, 2), (0, 1))))
}
#[test]
fn length() {
    let (g, s) = Game::parse(
        MAP,
        Rules {
            two: true,
            ..Rules::default()
        },
    );
    let t = run(&g, s, RIGHT);
    assert_eq!(g.at(&t, (5, 4)), g.at(&t, (6, 4)));
    assert!(g.at(&t, (5, 4)).is_some())
}
#[test]
fn roll_into_floating_log_then_board() {
    let (g, mut s) = Game::parse(MAP, Rules::default());
    let positions = [
        (0, 4),
        (0, 3),
        (0, 2),
        (1, 2),
        (2, 2),
        (3, 2),
        (4, 2),
        (4, 2),
        (4, 1),
        (5, 1),
        (6, 1),
        (7, 1),
        (8, 1),
        (8, 2),
        (8, 3),
        (8, 4),
        (8, 4),
        (8, 3),
        (8, 2),
        (8, 1),
        (7, 1),
        (6, 1),
        (6, 2),
        (6, 3),
        (6, 4),
    ];
    for (i, (c, p)) in format!("{PAIR}DD").chars().zip(positions).enumerate() {
        s = run(&g, s, &c.to_string());
        assert_eq!(s.p, p, "step {}", i + 1);
        assert!(s.w.contains(&Tree((2, 1))));
        if (7..22).contains(&i) {
            assert!(s.w.contains(&Log((6, 2), (1, 0))))
        }
        if (16..22).contains(&i) {
            assert!(s.w.contains(&Bridge((6, 4), (1, 0))))
        }
        if i >= 22 {
            assert!(g.goal(&s, "east"));
            assert_eq!(s.stumps, [(5, 2), (7, 4)]);
            assert_eq!(s.w.len(), 2)
        }
    }
    assert!(g.go(&s, (-1, 0)).is_none());
    assert!(g.go(&s, (1, 0)).is_none());
}
#[test]
fn merge_requires_parallel_overlap() {
    let (g, mut s) = Game::parse("P~~", Rules::default());
    s.w.push(Bridge((1, 0), (1, 0)));
    assert!(g.place(&mut s, (1, 0), (0, 1)).is_none());
    g.place(&mut s, (2, 0), (1, 0)).unwrap();
    assert!(!g.goal(&s, "raft"));
}
#[test]
fn rock_launch_hypothesis() {
    let (mut g, mut s) = Game::parse(MAP, Rules::default());
    s.p = (3, 4);
    s.w.extend([Raft(s.p, (1, 0)), Bridge((6, 4), (0, 1))]);
    let east = run(&g, s.clone(), "L");
    assert_eq!(east.p, (5, 4));
    assert!(g.goal(&east, "hint"));
    assert!(g.goal(&run(&g, east.clone(), "U"), "south"));
    g.r.axis_only = true;
    assert!(g.go(&east, (0, -1)).is_none());
    g.r.side_step = true;
    assert_eq!(run(&g, s, "L").p, (4, 4));
}
#[test]
fn end_follow_does_not_change_felling() {
    let (g, s) = Game::parse("PT...", Rules { ..Rules::default() });
    let mut start = run(&g, s, "RR");
    start.stumps.clear();
    let t = run(&g, start, "R");
    assert_eq!(t.p, (2, 0));
    assert!(t.w.contains(&Up((3, 0))));
    assert_eq!(run(&g, t, "R").p, (3, 0));
}
#[test]
fn rolling() {
    let (board, start) = Game::parse(".P.\n...\n...\n.~~", Rules::default());
    let mut g = board;
    let mut t = start;
    t.w.push(Log((1, 1), (1, 0)));
    assert!(run(&g, t.clone(), "D").w.contains(&Bridge((1, 3), (1, 0))));
    g.r.step = true;
    assert!(run(&g, t, "D").w.contains(&Log((1, 2), (1, 0))))
}
#[test]
fn tipping() {
    let (mut g, s) = Game::parse("PT...\n.....", Rules::default());

    let mut t = run(&g, s, "RR");
    t.stumps.clear();
    assert!(run(&g, t.clone(), "R").w.contains(&Up((3, 0))));
    g.r.no_end = true;
    assert!(g.go(&t, (1, 0)).is_none())
}
#[test]
fn south_probe() {
    let (mut g, mut s) = Game::parse(".#.\nPh.\n.~.", Rules::default());
    s.w.push(Raft((1, 1), (1, 0)));
    assert_eq!(g.search(s.clone(), "south", 100).unwrap(), "RU");
    g.map[2][1] = b'#';
    assert!(g.search(s, "south", 100).is_none())
}

#[test]
fn search_reproduces_a_shortest_model_route() {
    let (game, start) = Game::parse(MAP, Rules::default());
    let verified = include_str!("../stages/island.moves").trim();
    assert_eq!(verified.len(), 67);
    assert!(game.goal(&run(&game, start.clone(), verified), "south"));
    let found = game.search(start.clone(), "south", 600_000).unwrap();
    assert_eq!(found.len(), verified.len());
    assert!(game.goal(&run(&game, start, &found), "south"));
}
