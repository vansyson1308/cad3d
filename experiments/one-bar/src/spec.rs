//! The figures of the trial, and what follows from them by hand.
//!
//! Everything is told in the frame of the bar tried: its long axis, which is the shaft's, is x, the
//! reader looks down z, and the origin is the middle of the bar.

use std::collections::BTreeMap;
use std::f64::consts::PI;

use morph_one::spec::{DigitSpec, SEGMENTS, domain};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// What holds the bar. The same at both ends.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Mount {
    /// The shaft, across. It runs through the bar and ends level with the bearings' outer faces.
    pub shaft: f64,
    /// Between shaft and bore, on the radius.
    pub clearance: f64,
    /// A bearing, along the shaft.
    pub bearing: f64,
    /// What a bearing leaves round its bore, beside it and above it.
    pub wall: f64,
    /// From the tip of the bar to the bearing.
    pub end: f64,
    /// How far up the caps and then the bar are taken out.
    pub lift: f64,
}

/// A size read off a real part. It stands beside the drawn size and never takes its place.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Measured {
    pub value_mm: f64,
    /// How far the true size may lie from it, either way.
    pub spread_mm: f64,
    /// With what it was measured, on which part, and when.
    pub with: String,
    pub part: String,
    pub on: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Bench {
    /// Which bar of the digit is tried.
    pub segment: String,
    pub digit: DigitSpec,
    pub mount: Mount,
    /// What was measured, by the path of the size.
    #[serde(default)]
    pub measured: BTreeMap<String, Measured>,
}

/// The sizes of the mount by path, with their names and ranges in mm.
pub const FIGURES: [(&str, &str, (f64, f64)); 6] = [
    ("mount.shaft", "Trục, đường kính", (0.2, 40.0)),
    (
        "mount.clearance",
        "Khe trục trong gối, theo bán kính",
        (0.0, 5.0),
    ),
    ("mount.bearing", "Gối, dài dọc trục", (0.2, 40.0)),
    ("mount.wall", "Gối, thành quanh lỗ", (0.2, 40.0)),
    ("mount.end", "Khe từ mũi thanh tới gối", (0.0, 40.0)),
    ("mount.lift", "Quãng nhấc khi tháo", (0.0, 400.0)),
];

/// One size of the trial.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Size {
    pub path: String,
    pub name: &'static str,
    pub from_to: (f64, f64),
    /// What the solids are drawn with: an illustration, whoever wrote it.
    pub drawn_mm: f64,
    /// None until someone has measured a part.
    pub measured: Option<Measured>,
}

impl Bench {
    /// A trial to start from: the digit MORPH ONE starts with, and a mount small enough for the
    /// corner it leaves.
    pub fn start() -> Bench {
        Bench {
            segment: "a".into(),
            digit: DigitSpec::start(),
            mount: Mount {
                shaft: 1.2,
                clearance: 0.1,
                bearing: 1.2,
                wall: 0.7,
                end: 0.5,
                lift: 8.0,
            },
            measured: BTreeMap::new(),
        }
    }

    /// The place of the bar tried in [`SEGMENTS`].
    pub fn bar(&self) -> Option<usize> {
        SEGMENTS.iter().position(|s| *s == self.segment)
    }

    /// Every size the solids are drawn with. The rule on the least gap is none.
    pub fn sizes(&self) -> Vec<Size> {
        let whole = serde_json::to_value(self).expect("a trial is JSON");
        let digit = morph_one::spec::FIGURES
            .iter()
            .filter(|f| !f.0.starts_with("rules."))
            .map(|f| (format!("digit.{}", f.0), f.1, f.2));
        let mount = FIGURES.iter().map(|f| (f.0.to_string(), f.1, f.2));
        digit
            .chain(mount)
            .map(|(path, name, from_to)| {
                let at = whole.pointer(&format!("/{}", path.replace('.', "/")));
                Size {
                    // What is no number JSON writes as null.
                    drawn_mm: at.and_then(Value::as_f64).unwrap_or(f64::NAN),
                    measured: self.measured.get(&path).cloned(),
                    name,
                    from_to,
                    path,
                }
            })
            .collect()
    }

    /// Why the figures make no trial, if they do not.
    pub fn wrong(&self) -> Vec<String> {
        let mut out = Vec::new();
        if self.bar().is_none() {
            out.push(format!("Không có thanh “{}”, cần a tới g.", self.segment));
        }
        let sizes = self.sizes();
        for s in &sizes {
            let (lo, hi) = s.from_to;
            if !(lo..=hi).contains(&s.drawn_mm) {
                let is = s.drawn_mm;
                out.push(format!("{} là {is} mm, cần từ {lo} đến {hi}.", s.name));
            }
        }
        let (lo, hi) = domain::RULE;
        if !(lo..=hi).contains(&self.digit.rules.min_gap) {
            out.push(format!("Khe tối thiểu khi lật phải từ {lo} đến {hi} mm."));
        }
        for (path, m) in &self.measured {
            if !sizes.iter().any(|s| s.path == *path) {
                out.push(format!("Số đo cho “{path}”: không có kích thước đó."));
            }
            let said = [&m.with, &m.part, &m.on]
                .iter()
                .all(|w| !w.trim().is_empty());
            if !(m.value_mm.is_finite() && m.spread_mm.is_finite() && m.spread_mm > 0.0 && said) {
                out.push(format!(
                    "Số đo cho “{path}” phải có sai số lớn hơn 0, dụng cụ, chi tiết và ngày đo."
                ));
            }
        }
        if !out.is_empty() {
            return out;
        }
        let (b, m) = (&self.digit.bar, &self.mount);
        if b.length - b.width <= 1e-3 {
            out.push("Thanh phải dài hơn bề rộng của nó.".into());
        }
        if m.shaft >= b.thickness.min(b.width) {
            out.push("Trục phải nhỏ hơn bề dày và bề rộng thanh để nằm lọt trong thanh.".into());
        }
        if self.digit.tray.depth - b.thickness / 2.0 <= 1e-6 {
            out.push("Đáy khung phải nằm dưới thanh lúc nghỉ.".into());
        }
        if self.digit.tray.depth <= self.bore() + 1e-6 {
            out.push("Đáy khung phải nằm dưới lỗ gối.".into());
        }
        out
    }

    /// The radius of the shaft.
    pub fn journal(&self) -> f64 {
        self.mount.shaft / 2.0
    }

    /// The radius of the bore.
    pub fn bore(&self) -> f64 {
        self.journal() + self.mount.clearance
    }

    /// Half a bearing across, which is also how high its cap stands above the axis.
    pub fn half_bearing(&self) -> f64 {
        self.bore() + self.mount.wall
    }

    /// From the middle of the bar to the inner face of a bearing, and to its outer one, where the
    /// shaft ends.
    pub fn stations(&self) -> [f64; 2] {
        let from = self.digit.bar.length / 2.0 + self.mount.end;
        [from, from + self.mount.bearing]
    }

    /// The volume of the bar and the shaft in one piece.
    ///
    /// All of the shaft lies in the bar but for its stubs past the tips and what stands out beside
    /// them: at a distance s from a tip the bar is s wide each way, and holds of the shaft's disc
    /// of radius r what lies within s of its middle, 2(s√(r²−s²) + r² asin(s/r)). From the tip to
    /// s = r that adds up to r³(π − 4/3).
    pub fn piece_volume(&self) -> f64 {
        let (r, l) = (self.journal(), self.digit.bar.length);
        let shared = PI * r * r * (l - 2.0 * r) + 2.0 * r.powi(3) * (PI - 4.0 / 3.0);
        self.digit.bar_volume() + self.shaft_volume() - shared
    }

    pub fn shaft_volume(&self) -> f64 {
        PI * self.journal().powi(2) * 2.0 * self.stations()[1]
    }

    /// The volumes of the lower half of a bearing, and of its cap.
    pub fn bearing_volumes(&self) -> [f64; 2] {
        let (h, half) = (self.half_bearing(), PI * self.bore().powi(2) / 2.0);
        [self.digit.tray.depth, h].map(|up| (2.0 * h * up - half) * self.mount.bearing)
    }

    /// The most any point of the turning piece can stand away from where it is drawn, by the play
    /// of the shaft in its bores alone, with the caps on.
    ///
    /// Within the bores no point of the shaft's axis is off by more than the clearance c, so with
    /// the bores' far ends S from the middle the axis leans by no more than c/S. A point at most R
    /// from the axis then moves c with the axis, cR/S by the lean, and under c²/2S along the axis.
    /// What it may slide along the shaft is not in it: nothing here stops that.
    pub fn play(&self) -> f64 {
        let (c, s) = (self.mount.clearance, self.stations()[1]);
        c + c * self.digit.reach() / s + c * c / (2.0 * s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_trial_starts_with_every_size_in_range_and_none_measured() {
        let b = Bench::start();
        assert_eq!(b.wrong(), Vec::<String>::new());
        let sizes = b.sizes();
        assert_eq!(sizes.len(), 8 + 6);
        assert!(sizes.iter().all(|s| s.measured.is_none()));
        assert_eq!(b.digit, DigitSpec::start());
    }

    #[test]
    fn a_measurement_needs_a_size_a_spread_and_a_source() {
        let mut b = Bench::start();
        let m = Measured {
            value_mm: 40.02,
            spread_mm: 0.05,
            with: "test data".into(),
            part: "none".into(),
            on: "never".into(),
        };
        b.measured.insert("digit.bar.length".into(), m.clone());
        assert!(b.wrong().is_empty());
        // The drawn size is not touched by it.
        let length = &b.sizes()[0];
        assert_eq!(
            (length.drawn_mm, length.measured.clone()),
            (40.0, Some(m.clone()))
        );
        for (path, m) in [
            ("digit.bar.lenght", m.clone()),
            (
                "mount.shaft",
                Measured {
                    spread_mm: 0.0,
                    ..m.clone()
                },
            ),
            (
                "mount.shaft",
                Measured {
                    with: " ".into(),
                    ..m.clone()
                },
            ),
        ] {
            let mut b = Bench::start();
            b.measured.insert(path.into(), m);
            assert_eq!(b.wrong().len(), 1, "{path}");
        }
    }

    #[test]
    fn figures_that_make_no_trial_are_said_to() {
        let spoil: [fn(&mut Bench); 6] = [
            |b| b.segment = "h".into(),
            |b| b.mount.shaft = 6.0,
            |b| b.mount.clearance = -0.1,
            |b| b.mount.end = f64::NAN,
            |b| b.digit.tray.depth = 3.0,
            |b| b.digit.bar.length = 10.0,
        ];
        for (k, spoil) in spoil.into_iter().enumerate() {
            let mut b = Bench::start();
            spoil(&mut b);
            assert_eq!(b.wrong().len(), 1, "{k}: {:?}", b.wrong());
        }
    }
}
