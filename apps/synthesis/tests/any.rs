//! Other ways than the one of the round: other sizes, other phases, other numbers of segments, by
//! seed. `SEEDS=FROM-TO` tries others than the few that are always tried.

mod common;

use common::*;
use parametric::sweep::{Limits as Time, sweep};
use springrep::ctx::Ctx;

fn seeds() -> Vec<u64> {
    let told = std::env::var("SEEDS").ok().and_then(|s| {
        let (a, b) = s.split_once('-')?;
        Some((a.parse().ok()?..=b.parse().ok()?).collect())
    });
    told.unwrap_or_else(|| (1..=4).collect())
}

#[test]
fn any_way_that_can_be_gone_is_gone() {
    let mut done = 0;
    for seed in seeds() {
        let rows = any_way(seed);
        let t = read(&target(&rows, 0.0, 2.0));
        let m = match synthesis::synthesize(&t, &synthesis::Limits::usual(), 4000) {
            Ok(m) => m,
            Err(r) => {
                // Said to be steep it has to be steep: that is gone into in `refused.rs`.
                println!(
                    "seed {seed}: {} segments, refused: {r:.300?}",
                    rows.len() - 1
                );
                continue;
            }
        };
        let e = built(&m.model);
        let s = study(&e);
        let mut most = [0.0_f64; 2];
        for k in 0..1440 {
            let o = off(&rows, s, f64::from(k) / 4.0 + 0.013);
            most = [most[0].max(o[0]), most[1].max(o[1])];
        }
        for r in &rows {
            let o = off(&rows, s, r.0);
            most = [most[0].max(o[0]), most[1].max(o[1])];
        }
        assert!(most[0] < 0.01 && most[1] < 0.01, "seed {seed}: {most:?}");
        let w = sweep(&Ctx::new(), &e, (0.0, 360.0), Time::default()).unwrap();
        assert!(w.is_clean(), "seed {seed}: {}", w.conclusion().told());
        println!(
            "seed {seed}: {} segments, off by {most:?}, scanned in {:.0} ms",
            rows.len() - 1,
            w.report.effort.milliseconds
        );
        done += 1;
    }
    assert!(done > 0, "none of them could be gone");
}
