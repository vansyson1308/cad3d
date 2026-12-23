//! A raster picture: lines, letters and filled triangles over a depth buffer, and its PNG. It
//! knows nothing of solids; [`crate::view`] draws those.
//!
//! Everything is drawn at twice the size and averaged down, so edges are smooth. Letters are
//! strokes on a small grid, capitals only, which stay legible at any size and need no font file.

/// Samples per pixel, each way.
const FINE: usize = 2;

pub type Rgb = [u8; 3];

pub const WHITE: Rgb = [255, 255, 255];
pub const INK: Rgb = [24, 32, 40];
pub const QUIET: Rgb = [110, 122, 134];

/// Which end of a text sits at the point it is given.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anchor {
    Start,
    Middle,
    End,
}

/// A corner of a triangle: where it falls in pixels, how near it is (greater is nearer), and how
/// bright.
#[derive(Clone, Copy, Debug)]
pub struct Corner {
    pub at: [f32; 2],
    pub near: f32,
    pub light: f32,
}

/// What covers each sample: how near, and which body.
pub struct Layer {
    pub near: Vec<f32>,
    pub owner: Vec<u16>,
    pub color: Vec<Rgb>,
}

/// No body.
pub const NOBODY: u16 = u16::MAX;

pub struct Picture {
    width: usize,
    height: usize,
    fine: Vec<Rgb>,
}

fn blend(under: Rgb, over: Rgb, part: f32) -> Rgb {
    std::array::from_fn(|k| {
        (f32::from(under[k]) + (f32::from(over[k]) - f32::from(under[k])) * part).round() as u8
    })
}

/// `color` lit by `light`: 1 is the colour itself, less is darker, more is nearer white.
pub fn lit(color: Rgb, light: f32) -> Rgb {
    if light <= 1.0 {
        color.map(|c| (f32::from(c) * light.max(0.0)).round() as u8)
    } else {
        blend(color, WHITE, (light - 1.0).min(1.0))
    }
}

impl Picture {
    pub fn new(width: usize, height: usize) -> Picture {
        Picture {
            width,
            height,
            fine: vec![WHITE; width * height * FINE * FINE],
        }
    }

    pub fn size(&self) -> (usize, usize) {
        (self.width, self.height)
    }

    pub fn layer(&self) -> Layer {
        let n = self.fine.len();
        Layer {
            near: vec![f32::NEG_INFINITY; n],
            owner: vec![NOBODY; n],
            color: vec![WHITE; n],
        }
    }

    /// The sample in which a point falls, if it is in the picture.
    fn sample(&self, x: f32, y: f32) -> Option<usize> {
        let (w, h) = (self.width * FINE, self.height * FINE);
        let (x, y) = (x * FINE as f32, y * FINE as f32);
        (x >= 0.0 && y >= 0.0 && (x as usize) < w && (y as usize) < h)
            .then(|| y as usize * w + x as usize)
    }

    /// What covers the point (x, y) of `layer`: how near it is and whose.
    pub fn cover(&self, layer: &Layer, at: [f32; 2]) -> Option<(f32, u16)> {
        let i = self.sample(at[0], at[1])?;
        (layer.owner[i] != NOBODY).then(|| (layer.near[i], layer.owner[i]))
    }

    /// Fills a triangle of `layer` where nothing nearer is. With `hatch`, thin slanted lines run
    /// over it, as on the cut face of a section.
    pub fn triangle(&self, layer: &mut Layer, c: [Corner; 3], color: Rgb, owner: u16, hatch: bool) {
        let s = FINE as f32;
        let p = c.map(|c| [c.at[0] * s - 0.5, c.at[1] * s - 0.5]);
        let cross = |a: [f32; 2], b: [f32; 2], x: f32, y: f32| {
            (b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0])
        };
        let area = cross(p[0], p[1], p[2][0], p[2][1]);
        if area.abs() < 1e-9 || !area.is_finite() {
            return;
        }
        let (w, h) = (self.width * FINE, self.height * FINE);
        let span = |k: usize, end: usize| {
            let lo = p.iter().map(|q| q[k]).fold(f32::INFINITY, f32::min);
            let hi = p.iter().map(|q| q[k]).fold(f32::NEG_INFINITY, f32::max);
            (
                lo.ceil().max(0.0) as usize,
                (hi.floor() + 1.0).clamp(0.0, end as f32) as usize,
            )
        };
        let ((x0, x1), (y0, y1)) = (span(0, w), span(1, h));
        for y in y0..y1 {
            for x in x0..x1 {
                let (fx, fy) = (x as f32, y as f32);
                let weight = [
                    cross(p[1], p[2], fx, fy) / area,
                    cross(p[2], p[0], fx, fy) / area,
                    cross(p[0], p[1], fx, fy) / area,
                ];
                // A little over the rim, so that two triangles side by side leave no gap.
                if weight.iter().any(|&t| t < -1e-4) {
                    continue;
                }
                let mix = |f: fn(&Corner) -> f32| -> f32 {
                    weight.iter().zip(&c).map(|(t, c)| t * f(c)).sum()
                };
                let near = mix(|c| c.near);
                let i = y * w + x;
                if near <= layer.near[i] {
                    continue;
                }
                let line = hatch && (x + y) % (9 * FINE) < FINE;
                layer.near[i] = near;
                layer.owner[i] = owner;
                layer.color[i] = if line {
                    lit(color, 0.45)
                } else {
                    lit(color, mix(|c| c.light))
                };
            }
        }
    }

    /// Lays `layer` over the picture, `part` of the way from what is under it. Samples of it that
    /// lie behind `front` are left out.
    pub fn lay(&mut self, layer: &Layer, part: f32, front: Option<&Layer>) {
        for (i, under) in self.fine.iter_mut().enumerate() {
            if layer.owner[i] != NOBODY && front.is_none_or(|f| layer.near[i] > f.near[i]) {
                *under = blend(*under, layer.color[i], part);
            }
        }
    }

    /// A straight line, `width` pixels wide with soft sides.
    pub fn line(&mut self, a: [f32; 2], b: [f32; 2], width: f32, color: Rgb) {
        let s = FINE as f32;
        let (mut a, mut b) = ([a[0] * s, a[1] * s], [b[0] * s, b[1] * s]);
        let half = width * s / 2.0;
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let steep = dy.abs() > dx.abs();
        if steep {
            a.swap(0, 1);
            b.swap(0, 1);
        }
        if a[0] > b[0] {
            std::mem::swap(&mut a, &mut b);
        }
        let run = (b[0] - a[0]).max(1e-6);
        let slope = (b[1] - a[1]) / run;
        let across = (1.0 + slope * slope).sqrt();
        let (w, h) = (self.width * FINE, self.height * FINE);
        let (along, wide) = if steep { (h, w) } else { (w, h) };
        let first = (a[0] - half).floor().max(0.0) as usize;
        let last = (b[0] + half).ceil().clamp(0.0, along as f32) as usize;
        for i in first..last {
            let t = i as f32 + 0.5;
            // Past an end, only as much as a round one covers.
            let past = (a[0] - t).max(t - b[0]).max(0.0);
            if past > half {
                continue;
            }
            let middle = a[1] + slope * (t.clamp(a[0], b[0]) - a[0]);
            let reach = (half * half - past * past).max(0.0).sqrt() * across;
            let from = (middle - reach - 1.0).floor().max(0.0) as usize;
            let to = (middle + reach + 1.0).ceil().clamp(0.0, wide as f32) as usize;
            for j in from..to {
                let off = (j as f32 + 0.5 - middle).abs();
                let part = (reach + 0.5 - off).clamp(0.0, 1.0);
                if part > 0.0 {
                    let k = if steep { i * w + j } else { j * w + i };
                    self.fine[k] = blend(self.fine[k], color, part);
                }
            }
        }
    }

    pub fn path(&mut self, points: &[[f32; 2]], width: f32, color: Rgb) {
        for p in points.windows(2) {
            self.line(p[0], p[1], width, color);
        }
    }

    pub fn fill(&mut self, at: [f32; 2], size: [f32; 2], color: Rgb) {
        let (w, h) = (self.width * FINE, self.height * FINE);
        let end = |v: f32, m: usize| (v * FINE as f32).round().clamp(0.0, m as f32) as usize;
        for y in end(at[1], h)..end(at[1] + size[1], h) {
            let (from, to) = (end(at[0], w), end(at[0] + size[0], w));
            self.fine[y * w + from..y * w + to].fill(color);
        }
    }

    /// Writes `text` with its baseline through `at`, capitals `size` pixels high, reading along
    /// +x or, with `upward`, up the picture. A letter it does not know is written as `?`.
    pub fn text(
        &mut self,
        at: [f32; 2],
        size: f32,
        color: Rgb,
        anchor: Anchor,
        upward: bool,
        text: &str,
    ) {
        let unit = size / 6.0;
        let start = match anchor {
            Anchor::Start => 0.0,
            Anchor::Middle => -text_width(text, size) / 2.0,
            Anchor::End => -text_width(text, size),
        };
        for (n, letter) in text.chars().enumerate() {
            let left = start + n as f32 * ADVANCE * unit;
            for stroke in strokes(letter).split(',') {
                let points: Vec<[f32; 2]> = stroke
                    .split(' ')
                    .filter_map(|p| match p.as_bytes() {
                        [x, y] => Some((
                            left + f32::from(x - b'0') * unit,
                            f32::from(y - b'0') * unit,
                        )),
                        _ => None,
                    })
                    .map(|(x, y)| {
                        if upward {
                            [at[0] - y, at[1] - x]
                        } else {
                            [at[0] + x, at[1] - y]
                        }
                    })
                    .collect();
                let width = (size * 0.13).max(1.0);
                self.path(&points, width, color);
                if points.windows(2).all(|p| p[0] == p[1]) {
                    // A dot: a stroke of no length.
                    if let Some(&p) = points.first() {
                        self.line(p, p, width * 1.5, color);
                    }
                }
            }
        }
    }

    /// The picture as a PNG file that carries `tags`, each a keyword and its text (PNG §11.3.4).
    pub fn png(&self, tags: &[(&str, &str)]) -> Vec<u8> {
        let row = self.width * FINE;
        let mut data = Vec::with_capacity(self.width * self.height * 3);
        for y in 0..self.height {
            for x in 0..self.width {
                for k in 0..3 {
                    let sum: usize = (0..FINE * FINE)
                        .map(|n| (y * FINE + n / FINE) * row + x * FINE + n % FINE)
                        .map(|i| usize::from(self.fine[i][k]))
                        .sum();
                    data.push(((sum + FINE * FINE / 2) / (FINE * FINE)) as u8);
                }
            }
        }
        let mut out = Vec::new();
        let mut e = png::Encoder::new(&mut out, self.width as u32, self.height as u32);
        e.set_color(png::ColorType::Rgb);
        e.set_depth(png::BitDepth::Eight);
        e.set_compression(png::Compression::Balanced);
        for (k, v) in tags {
            e.add_text_chunk((*k).into(), (*v).into())
                .expect("nothing is written yet");
        }
        let mut w = e.write_header().expect("the sizes are not zero");
        w.write_image_data(&data).expect("the data fits the sizes");
        w.finish().expect("memory takes it all");
        out
    }
}

/// From one letter to the next, on the letters' grid.
const ADVANCE: f32 = 5.6;

pub fn text_width(text: &str, size: f32) -> f32 {
    let n = text.chars().count() as f32;
    (n * ADVANCE - (ADVANCE - 4.0)).max(0.0) * size / 6.0
}

/// A letter's strokes on a grid 4 wide and 6 high from the baseline: points `xy`, strokes parted
/// by commas.
fn strokes(letter: char) -> &'static str {
    match letter.to_ascii_uppercase() {
        ' ' => "",
        'A' => "00 26 40,12 32",
        'B' => "00 06 36 45 44 33 03,33 42 41 30 00",
        'C' => "45 36 16 05 01 10 30 41",
        'D' => "00 06 26 44 42 20 00",
        'E' => "46 06 00 40,03 33",
        'F' => "46 06 00,03 33",
        'G' => "45 36 16 05 01 10 30 41 43 23",
        'H' => "00 06,40 46,03 43",
        'I' => "10 30,20 26,16 36",
        'J' => "46 41 30 10 01",
        'K' => "00 06,46 02,13 40",
        'L' => "06 00 40",
        'M' => "00 06 23 46 40",
        'N' => "00 06 40 46",
        'O' => "10 01 05 16 36 45 41 30 10",
        'P' => "00 06 36 45 44 33 03",
        'Q' => "10 01 05 16 36 45 41 30 10,22 40",
        'R' => "00 06 36 45 44 33 03,23 40",
        'S' => "45 36 16 05 04 13 33 42 41 30 10 01",
        'T' => "06 46,26 20",
        'U' => "06 01 10 30 41 46",
        'V' => "06 20 46",
        'W' => "06 10 24 30 46",
        'X' => "00 46,06 40",
        'Y' => "06 23 46,23 20",
        'Z' => "06 46 00 40",
        '0' => "10 01 05 16 36 45 41 30 10,01 45",
        '1' => "15 26 20,10 30",
        '2' => "05 16 36 45 44 00 40",
        '3' => "05 16 36 45 44 33 42 41 30 10 01,13 33",
        '4' => "30 36 02 42",
        '5' => "46 06 03 33 42 41 30 10 01",
        '6' => "36 16 05 01 10 30 41 42 33 03",
        '7' => "06 46 10",
        '8' => "13 04 05 16 36 45 44 33 13 02 01 10 30 41 42 33",
        '9' => "10 30 41 45 36 16 05 04 13 43",
        '.' => "10 10",
        ',' => "11 00",
        '-' => "13 33",
        '+' => "03 43,21 25",
        '/' => "00 46",
        '(' => "36 24 22 30",
        ')' => "16 24 22 10",
        '[' => "36 16 10 30",
        ']' => "16 36 30 10",
        '=' => "02 42,04 44",
        ':' => "11 11,14 14",
        '_' => "00 40",
        '%' => "00 46,05 05,41 41",
        '<' => "45 03 41",
        '>' => "05 43 01",
        '#' => "10 16,30 36,02 42,04 44",
        '*' => "12 34,14 32",
        '\'' => "24 26",
        '°' => "15 26 35 24 15",
        '×' => "01 45,05 41",
        '⌀' => "10 01 05 16 36 45 41 30 10,00 46",
        _ => "05 16 36 45 44 23 22,20 20",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decode(png: &[u8]) -> (u32, u32, Vec<u8>) {
        let mut r = png::Decoder::new(std::io::Cursor::new(png))
            .read_info()
            .expect("a PNG");
        let mut data = vec![0; r.output_buffer_size().expect("a size")];
        let i = r.next_frame(&mut data).expect("a frame");
        (i.width, i.height, data)
    }

    fn at(p: &(u32, u32, Vec<u8>), x: u32, y: u32) -> Rgb {
        let i = (y * p.0 + x) as usize * 3;
        [p.2[i], p.2[i + 1], p.2[i + 2]]
    }

    #[test]
    fn a_line_has_its_width_and_its_colour() {
        let mut p = Picture::new(40, 30);
        p.line([5.0, 10.0], [35.0, 10.0], 4.0, INK);
        p.line([20.0, 14.0], [20.0, 28.0], 2.0, [200, 0, 0]);
        let d = decode(&p.png(&[]));
        assert_eq!((d.0, d.1), (40, 30));
        for y in 0..12 {
            let want = if (8..12).contains(&y) { INK } else { WHITE };
            assert_eq!(at(&d, 10, y), want, "row {y}");
        }
        assert_eq!(at(&d, 19, 20), [200, 0, 0]);
        assert_eq!(at(&d, 20, 20), [200, 0, 0]);
        assert_eq!(at(&d, 22, 20), WHITE);
    }

    #[test]
    fn the_nearer_triangle_is_seen_whichever_is_drawn_first() {
        let corner = |x, y, near| Corner {
            at: [x, y],
            near,
            light: 1.0,
        };
        let red = [
            corner(0.0, 0.0, 1.0),
            corner(40.0, 0.0, 1.0),
            corner(0.0, 40.0, 1.0),
        ];
        let blue = red.map(|c| Corner { near: 2.0, ..c });
        for blue_first in [false, true] {
            let mut p = Picture::new(30, 30);
            let mut layer = p.layer();
            let mut both = [(red, [255, 0, 0], 0), (blue, [0, 0, 255], 1)];
            if blue_first {
                both.reverse();
            }
            for (t, c, owner) in both {
                p.triangle(&mut layer, t, c, owner, false);
            }
            assert_eq!(p.cover(&layer, [5.0, 5.0]), Some((2.0, 1)));
            assert_eq!(p.cover(&layer, [29.0, 29.0]), None);
            p.lay(&layer, 1.0, None);
            assert_eq!(at(&decode(&p.png(&[])), 5, 5), [0, 0, 255]);
        }
    }

    #[test]
    fn every_letter_the_captions_use_is_known() {
        let unknown = strokes('?');
        for c in "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789.,-+/()[]=:_%<>#*' °×⌀".chars() {
            assert_ne!(strokes(c), unknown, "{c}");
        }
        assert_eq!(strokes('ế'), unknown);
    }
}
