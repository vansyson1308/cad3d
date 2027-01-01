//! Pictures of solids. The faces are the kernel's own mesh of them, the lines the kernel's own
//! hidden-line drawing, a section the kernel's own cut: nothing here makes or guesses a shape.
//!
//! The views are named as on a drawing with +z up and the front seen from -y. A sheet sets top,
//! front and right side as in third-angle projection, all to one scale, with a view aslant in the
//! corner they leave free.

use serde::{Deserialize, Serialize};
use springrep::{
    Result,
    ctx::{self, Ctx},
    draw::Kind,
    math::{Aabb, Vec3},
    mesh::display::Display,
    topo::Brep,
};

use crate::picture::{Anchor, Corner, INK, Layer, NOBODY, Picture, QUIET, Rgb, WHITE};

/// Where a picture is taken from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum View {
    Front,
    Back,
    Left,
    Right,
    Top,
    Bottom,
    /// From the front, right and above.
    Iso,
    /// From the back, left and above.
    IsoBack,
    /// From the front, right and below.
    IsoBelow,
}

impl View {
    pub const ALL: [View; 9] = [
        View::Front,
        View::Back,
        View::Left,
        View::Right,
        View::Top,
        View::Bottom,
        View::Iso,
        View::IsoBack,
        View::IsoBelow,
    ];

    pub fn name(self) -> &'static str {
        match self {
            View::Front => "front",
            View::Back => "back",
            View::Left => "left",
            View::Right => "right",
            View::Top => "top",
            View::Bottom => "bottom",
            View::Iso => "iso",
            View::IsoBack => "iso_back",
            View::IsoBelow => "iso_below",
        }
    }

    /// What runs right and up the picture, and the way to the viewer.
    fn axes(self) -> [Vec3; 3] {
        let slant = |x: f64, y: f64, z: f64| {
            let near = Vec3::new(x, y, z).unit_or_zero();
            let right = Vec3::Z.cross(near).unit_or_zero();
            [right, near.cross(right), near]
        };
        match self {
            View::Front => [Vec3::X, Vec3::Z, -Vec3::Y],
            View::Back => [-Vec3::X, Vec3::Z, Vec3::Y],
            View::Left => [-Vec3::Y, Vec3::Z, -Vec3::X],
            View::Right => [Vec3::Y, Vec3::Z, Vec3::X],
            View::Top => [Vec3::X, Vec3::Y, Vec3::Z],
            View::Bottom => [Vec3::X, -Vec3::Y, -Vec3::Z],
            View::Iso => slant(1.0, -1.0, 1.0),
            View::IsoBack => slant(-1.0, 1.0, 1.0),
            View::IsoBelow => slant(1.0, -1.0, -1.0),
        }
    }

    /// Whether the picture is square to the axes, so that lengths on it can be read off.
    fn square(self) -> bool {
        !matches!(self, View::Iso | View::IsoBack | View::IsoBelow)
    }
}

/// How a solid is shown among others.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Show {
    #[default]
    Solid,
    /// Seen through.
    Ghost,
    /// Over all else, whatever is in front of it.
    Marked,
}

/// One solid of a scene, where it stands.
pub struct Body<'a> {
    /// Written beside its colour under the picture. ASCII letters are legible; others are not.
    pub name: &'a str,
    pub solid: &'a Brep,
    pub color: Rgb,
    pub show: Show,
}

/// The colours of the parts of an assembly, in order. Told apart by hue and by lightness.
pub const COLORS: [Rgb; 8] = [
    [112, 158, 204],
    [230, 176, 92],
    [128, 184, 128],
    [196, 136, 178],
    [94, 178, 180],
    [214, 142, 112],
    [156, 150, 210],
    [186, 184, 104],
];
/// The colour of material that two parts share.
pub const CLASH: Rgb = [214, 40, 40];
const LINE: Rgb = [40, 50, 60];
const HIDDEN: Rgb = [150, 160, 170];

/// The plane a section is cut on: across `axis` at `at`, in mm.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cut {
    pub axis: Axis,
    pub at: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Axis {
    X,
    Y,
    Z,
}

impl Axis {
    pub fn unit(self) -> Vec3 {
        match self {
            Axis::X => Vec3::X,
            Axis::Y => Vec3::Y,
            Axis::Z => Vec3::Z,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Axis::X => "X",
            Axis::Y => "Y",
            Axis::Z => "Z",
        }
    }

    /// The view that looks straight at a section across this axis.
    pub fn faced_by(self) -> View {
        match self {
            Axis::X => View::Right,
            Axis::Y => View::Front,
            Axis::Z => View::Top,
        }
    }
}

/// A word beside a place of the model.
#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub at: Vec3,
    /// Which way from the place the word stands.
    pub toward: Vec3,
    pub text: String,
    pub color: Rgb,
}

/// A distance shown between two places of the model.
#[derive(Clone, Debug, PartialEq)]
pub struct Span {
    pub ends: [Vec3; 2],
    pub text: String,
    pub color: Rgb,
}

/// A line of the legend, after a patch of its colour if it has one.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub color: Option<Rgb>,
    pub text: String,
}

/// What is written on a picture beside the solids. Nothing here is drawn from a solid: whoever
/// writes it measured it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Notes {
    pub marks: Vec<Mark>,
    pub spans: Vec<Span>,
    /// The legend, under the picture.
    pub legend: Vec<Entry>,
    /// What the PNG file says of itself, by keyword. Plain ASCII.
    pub tags: Vec<(&'static str, String)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style {
    pub width: usize,
    pub height: usize,
    /// Draw what the material hides, dashed.
    pub hidden: bool,
}

/// The bounds of a picture's sides, in pixels: too small to read below, more than a model takes
/// in above.
pub const SIDE: (usize, usize) = (240, 2000);

/// The name the kernel gives the face its half space cuts with.
const CUT_FACE: (&str, &str) = ("half", "start");

/// `solid` with what lies between the viewer and `cut` taken away.
pub fn cut_away(ctx: &Ctx, solid: &Brep, cut: Cut, view: View) -> Result<Brep> {
    let axis = cut.axis.unit();
    let near = view.axes()[2];
    let normal = if axis.dot(near) < 0.0 { -axis } else { axis };
    if solid.solid_ids().next().is_none() {
        return Ok(solid.clone());
    }
    let front = ctx::boolean::half_space(ctx, solid, axis * cut.at, normal)?;
    ctx::boolean::difference(ctx, solid, &front)
}

/// A solid made ready to be drawn from any side.
struct Ready<'a> {
    body: &'a Body<'a>,
    mesh: Display,
    /// For each face of the mesh, whether a section cut it.
    cut: Vec<bool>,
}

/// How a view falls on the picture: pixels per mm, and what falls in the middle.
struct Camera {
    axes: [Vec3; 3],
    scale: f64,
    /// The model's middle, right and up.
    middle: [f64; 2],
    /// Where it goes, in pixels.
    center: [f32; 2],
}

impl Camera {
    fn see(&self, p: Vec3) -> ([f32; 2], f32) {
        let [r, u, n] = self.axes.map(|a| a.dot(p));
        (
            [
                self.center[0] + ((r - self.middle[0]) * self.scale) as f32,
                self.center[1] - ((u - self.middle[1]) * self.scale) as f32,
            ],
            n as f32,
        )
    }
}

/// The corners of `b`.
fn corners(b: &Aabb) -> impl Iterator<Item = Vec3> {
    let (lo, hi) = (b.min, b.max);
    (0..8).map(move |k| {
        let pick = |bit: usize, a: f64, b: f64| if k & bit == 0 { a } else { b };
        Vec3::new(
            pick(1, lo.x, hi.x),
            pick(2, lo.y, hi.y),
            pick(4, lo.z, hi.z),
        )
    })
}

/// The least and greatest of a set along two directions.
fn extent(points: impl Iterator<Item = Vec3>, axes: &[Vec3; 3]) -> [[f64; 2]; 2] {
    let mut e = [[f64::INFINITY, f64::NEG_INFINITY]; 2];
    for p in points {
        for (e, a) in e.iter_mut().zip(axes) {
            let v = a.dot(p);
            *e = [e[0].min(v), e[1].max(v)];
        }
    }
    e
}

/// The box round every solid of `bodies`, by the kernel's measure. Empty where there is none.
pub fn bounds(ctx: &Ctx, bodies: &[Body]) -> Result<Aabb> {
    let mut all: Option<Aabb> = None;
    for b in bodies {
        if b.solid.solid_ids().next().is_some() {
            let one = ctx::measure::bbox(ctx, b.solid)?;
            match &mut all {
                Some(a) => a.union(&one),
                None => all = Some(one),
            }
        }
    }
    all.ok_or_else(|| springrep::Error::InvalidInput("there is nothing to draw".into()))
}

/// The room a view leaves round the solids for its caption and its two overall lengths.
const ROOM: Room = Room {
    left: 62.0,
    right: 18.0,
    top: 34.0,
    bottom: 48.0,
};

struct Room {
    left: f32,
    right: f32,
    top: f32,
    bottom: f32,
}

/// A part of the picture.
#[derive(Clone, Copy)]
struct Pane {
    at: [f32; 2],
    size: [f32; 2],
}

impl Pane {
    /// Pixels per mm at which something `size` mm across fills the pane.
    fn scale(&self, e: &[[f64; 2]; 2]) -> f64 {
        let free = [
            self.size[0] - ROOM.left - ROOM.right,
            self.size[1] - ROOM.top - ROOM.bottom,
        ];
        let fit = |k: usize| f64::from(free[k].max(10.0)) / (e[k][1] - e[k][0]).max(1e-6);
        fit(0).min(fit(1))
    }

    fn camera(&self, view: View, e: &[[f64; 2]; 2], scale: f64) -> Camera {
        Camera {
            axes: view.axes(),
            scale,
            middle: [(e[0][0] + e[0][1]) / 2.0, (e[1][0] + e[1][1]) / 2.0],
            center: [
                self.at[0] + (ROOM.left + self.size[0] - ROOM.right) / 2.0,
                self.at[1] + (ROOM.top + self.size[1] - ROOM.bottom) / 2.0,
            ],
        }
    }
}

/// `v` as written on a picture: to a thousandth, without trailing zeros.
pub fn figure(v: f64) -> String {
    let s = format!("{v:.3}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.into() }
}

struct Artist<'a> {
    ctx: &'a Ctx,
    picture: Picture,
    style: Style,
    bodies: Vec<Ready<'a>>,
    bounds: Aabb,
    notes: Vec<String>,
}

impl<'a> Artist<'a> {
    fn new(ctx: &'a Ctx, bodies: &'a [Body<'a>], style: Style, scale_at_most: f64) -> Result<Self> {
        // A quarter of a pixel: finer cannot be seen.
        let fine = (0.25 / scale_at_most).clamp(1e-3, 1.0);
        let mut ready = Vec::new();
        for body in bodies {
            let mesh = ctx::mesh::display::display_within(ctx, body.solid, fine, fine)?;
            let cut = mesh.ids.iter().map(|&f| {
                let names = &body.solid.face(f).names;
                names
                    .iter()
                    .any(|n| (n.feature.as_str(), n.face.as_str()) == CUT_FACE)
            });
            ready.push(Ready {
                body,
                cut: cut.collect(),
                mesh,
            });
        }
        Ok(Artist {
            ctx,
            picture: Picture::new(style.width, style.height),
            style,
            bodies: ready,
            bounds: bounds(ctx, bodies)?,
            notes: Vec::new(),
        })
    }

    /// Fills the faces of the bodies shown as `show`.
    fn faces(&self, camera: &Camera, show: Show) -> Layer {
        let mut layer = self.picture.layer();
        // Light from over the viewer's left shoulder, and some from everywhere.
        let [r, u, n] = camera.axes;
        let sun = (n * 0.8 + u * 0.5 - r * 0.35).unit_or_zero();
        for (k, b) in self.bodies.iter().enumerate() {
            if b.body.show != show {
                continue;
            }
            for (face, &cut) in b.mesh.faces.iter().zip(&b.cut) {
                let corners: Vec<Corner> = face
                    .positions
                    .iter()
                    .zip(&face.normals)
                    .map(|(p, m)| {
                        let v = |a: &[f32; 3]| Vec3::from_array(a.map(f64::from));
                        let (at, near) = camera.see(v(p));
                        let light = 0.52 + 0.56 * sun.dot(v(m)).max(0.0);
                        Corner {
                            at,
                            near,
                            light: if cut { 1.25 } else { light as f32 },
                        }
                    })
                    .collect();
                for t in &face.triangles {
                    let c = t.map(|i| corners[i as usize]);
                    self.picture
                        .triangle(&mut layer, c, b.body.color, k as u16, cut);
                }
            }
        }
        layer
    }

    /// A line of body `k`, solid where no other body is before it and dashed where hidden lines
    /// are asked for.
    fn stroke(
        &mut self,
        camera: &Camera,
        layer: &Layer,
        k: usize,
        points: &[Vec3],
        seen: bool,
        width: f32,
    ) {
        // Nearer by less than this is the line's own place, not something in front of it.
        let slack = (1.5 / camera.scale) as f32;
        let marked = self.bodies[k].body.show == Show::Marked;
        let ghost = self.bodies[k].body.show == Show::Ghost;
        let mut run = 0.0f32;
        for p in points.windows(2) {
            let ((a, na), (b, nb)) = (camera.see(p[0]), camera.see(p[1]));
            let length = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
            // In steps short enough to end near where another body begins.
            let steps = (length / 2.0).ceil().clamp(1.0, 4000.0) as usize;
            let part = |t: f32| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
            for s in 0..steps {
                let (t0, t1) = (s as f32 / steps as f32, (s + 1) as f32 / steps as f32);
                let tm = (t0 + t1) / 2.0;
                let near = na + (nb - na) * tm;
                let free = marked
                    || self
                        .picture
                        .cover(layer, part(tm))
                        .is_none_or(|(n, o)| o == k as u16 || o == NOBODY || n <= near + slack);
                let step = length / steps as f32;
                run += step;
                if seen && free {
                    let color = if ghost { QUIET } else { LINE };
                    self.picture.line(part(t0), part(t1), width, color);
                } else if self.style.hidden && !ghost && run % 9.0 < 5.0 {
                    self.picture.line(part(t0), part(t1), 0.9, HIDDEN);
                }
            }
        }
    }

    fn lines(&mut self, camera: &Camera, layer: &Layer) -> Result<()> {
        let looking = -camera.axes[2];
        let fine = (0.25 / camera.scale).clamp(1e-3, 1.0);
        let mut drawn: Vec<(usize, Vec<Vec3>, bool, f32)> = Vec::new();
        for (k, b) in self.bodies.iter().enumerate() {
            match ctx::draw::scene(self.ctx, &[b.body.solid], looking, fine, false) {
                Ok(pieces) => drawn.extend(pieces.into_iter().map(|p| {
                    let width = if p.kind == Kind::Outline { 1.7 } else { 1.4 };
                    (k, p.points, p.visible, width)
                })),
                Err(e) if self.ctx.is_canceled() => return Err(e),
                Err(e) => {
                    // The faces are still true; only which lines are hidden is not known.
                    self.notes.push(format!(
                        "{}: the edges are drawn without telling hidden ones ({e})",
                        b.body.name
                    ));
                    let edges = b.mesh.edges.iter().zip(&b.mesh.edge_split);
                    drawn.extend(
                        edges
                            .filter(|(_, split)| !**split)
                            .map(|(points, _)| (k, points.clone(), true, 1.0)),
                    );
                }
            }
        }
        // Hidden ones first, so that they never cross over a line that is seen.
        for seen in [false, true] {
            for (k, points, visible, width) in &drawn {
                if *visible == seen {
                    self.stroke(camera, layer, *k, points, seen, *width);
                }
            }
        }
        Ok(())
    }

    /// The overall lengths along the picture's two axes, as the kernel measures them.
    fn lengths(&mut self, camera: &Camera) {
        let e = extent(corners(&self.bounds), &camera.axes);
        let at = |r: f64, u: f64| {
            let p = camera.axes[0] * r + camera.axes[1] * u;
            camera.see(p).0
        };
        let (a, b) = (at(e[0][0], e[1][0]), at(e[0][1], e[1][1]));
        let tick = |p: &mut Picture, x: [f32; 2]| {
            p.line(
                [x[0] - 3.0, x[1] + 3.0],
                [x[0] + 3.0, x[1] - 3.0],
                1.2,
                QUIET,
            );
        };
        let p = &mut self.picture;
        let y = a[1] + 16.0;
        p.line([a[0], a[1] + 4.0], [a[0], y + 4.0], 0.8, QUIET);
        p.line([b[0], a[1] + 4.0], [b[0], y + 4.0], 0.8, QUIET);
        p.line([a[0], y], [b[0], y], 0.8, QUIET);
        tick(p, [a[0], y]);
        tick(p, [b[0], y]);
        p.text(
            [(a[0] + b[0]) / 2.0, y + 14.0],
            10.0,
            INK,
            Anchor::Middle,
            false,
            &figure(e[0][1] - e[0][0]),
        );
        let x = a[0] - 16.0;
        p.line([a[0] - 4.0, a[1]], [x - 4.0, a[1]], 0.8, QUIET);
        p.line([a[0] - 4.0, b[1]], [x - 4.0, b[1]], 0.8, QUIET);
        p.line([x, a[1]], [x, b[1]], 0.8, QUIET);
        tick(p, [x, a[1]]);
        tick(p, [x, b[1]]);
        p.text(
            [x - 5.0, (a[1] + b[1]) / 2.0],
            10.0,
            INK,
            Anchor::Middle,
            true,
            &figure(e[1][1] - e[1][0]),
        );
    }

    /// The way the axes run, in the pane's lower left corner.
    fn compass(&mut self, pane: &Pane, camera: &Camera) {
        let o = [pane.at[0] + 24.0, pane.at[1] + pane.size[1] - 22.0];
        let tints: [Rgb; 3] = [[196, 48, 48], [34, 138, 60], [44, 92, 200]];
        for ((axis, name), tint) in [(Vec3::X, "X"), (Vec3::Y, "Y"), (Vec3::Z, "Z")]
            .into_iter()
            .zip(tints)
        {
            let d = [
                camera.axes[0].dot(axis) as f32,
                camera.axes[1].dot(axis) as f32,
            ];
            if d[0].abs() + d[1].abs() < 0.05 {
                continue;
            }
            let tip = [o[0] + d[0] * 15.0, o[1] - d[1] * 15.0];
            self.picture.line(o, tip, 1.8, tint);
            let label = [o[0] + d[0] * 22.0, o[1] - d[1] * 22.0 + 3.5];
            self.picture
                .text(label, 7.0, tint, Anchor::Middle, false, name);
        }
    }

    fn pane(&mut self, pane: &Pane, view: View, scale: Option<f64>, title: &str) -> Result<Camera> {
        let axes = view.axes();
        // Aslant, the corners of the box reach further than the solid does.
        let e = if view.square() {
            extent(corners(&self.bounds), &axes)
        } else {
            let nodes = self.bodies.iter().flat_map(|b| &b.mesh.faces);
            let nodes = nodes.flat_map(|f| &f.positions);
            extent(nodes.map(|p| Vec3::from_array(p.map(f64::from))), &axes)
        };
        let camera = pane.camera(view, &e, scale.unwrap_or_else(|| pane.scale(&e)));
        let solid = self.faces(&camera, Show::Solid);
        self.picture.lay(&solid, 1.0, None);
        if self.bodies.iter().any(|b| b.body.show == Show::Ghost) {
            let ghost = self.faces(&camera, Show::Ghost);
            self.picture.lay(&ghost, 0.22, Some(&solid));
        }
        if self.bodies.iter().any(|b| b.body.show == Show::Marked) {
            let marked = self.faces(&camera, Show::Marked);
            self.picture.lay(&marked, 0.9, None);
        }
        self.lines(&camera, &solid)?;
        if view.square() {
            self.lengths(&camera);
        }
        self.compass(pane, &camera);
        self.picture.text(
            [pane.at[0] + 10.0, pane.at[1] + 20.0],
            10.0,
            INK,
            Anchor::Start,
            false,
            title,
        );
        Ok(camera)
    }

    /// `text` on a white tag with its middle at `at`.
    fn tag(&mut self, at: [f32; 2], size: f32, color: Rgb, text: &str) {
        let wide = crate::picture::text_width(text, size);
        let p = &mut self.picture;
        p.fill(
            [at[0] - wide / 2.0 - 2.0, at[1] - size / 2.0 - 2.0],
            [wide + 4.0, size + 4.0],
            WHITE,
        );
        let foot = [at[0], at[1] + size / 2.0];
        p.text(foot, size, color, Anchor::Middle, false, text);
    }

    fn notes(&mut self, camera: &Camera, notes: &Notes) {
        const SIZE: f32 = 9.0;
        for s in &notes.spans {
            let [a, b] = s.ends.map(|p| camera.see(p).0);
            self.picture.line(a, b, 2.6, s.color);
            // Beside the line, on whichever side is further up.
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let length = (dx * dx + dy * dy).sqrt().max(1e-3);
            let mut side = [-dy / length, dx / length];
            if side[1] > 0.0 {
                side = [-side[0], -side[1]];
            }
            let off = crate::picture::text_width(&s.text, SIZE) / 2.0 * side[0].abs() + 12.0;
            let at = [
                (a[0] + b[0]) / 2.0 + side[0] * off,
                (a[1] + b[1]) / 2.0 + side[1] * off,
            ];
            self.tag(at, SIZE, s.color, &s.text);
        }
        for m in &notes.marks {
            let (at, _) = camera.see(m.at);
            let to = [camera.axes[0].dot(m.toward), -camera.axes[1].dot(m.toward)];
            let length = (to[0] * to[0] + to[1] * to[1]).sqrt().max(1e-9);
            let way = to.map(|v| (v / length) as f32);
            let wide = crate::picture::text_width(&m.text, SIZE) / 2.0 + 4.0;
            let place = [at[0] + way[0] * wide, at[1] + way[1] * (SIZE / 2.0 + 4.0)];
            self.tag(place, SIZE, m.color, &m.text);
        }
    }

    /// The lines of `notes` along the foot of the picture, from `top` down.
    fn lines_of(&mut self, notes: &Notes, top: f32) {
        let wide = self.style.width as f32;
        self.picture.line([0.0, top], [wide, top], 0.8, HIDDEN);
        for (n, e) in notes.legend.iter().enumerate() {
            let y = top + LINE_HEIGHT * (n as f32 + 1.0);
            let mut x = 12.0;
            if let Some(c) = e.color {
                self.picture.fill([x, y - 9.0], [9.0, 9.0], c);
                x += 15.0;
            }
            self.picture
                .text([x, y], 8.5, INK, Anchor::Start, false, &e.text);
        }
    }

    /// The name of each body beside its colour, along the foot of the picture.
    fn legend(&mut self) {
        let (w, h) = (self.style.width as f32, self.style.height as f32);
        let mut x = w - 10.0;
        let y = h - 10.0;
        for b in self.bodies.iter().rev() {
            let name = b.body.name;
            let wide = crate::picture::text_width(name, 8.0) + 24.0;
            if name.is_empty() || x - wide < 60.0 {
                continue;
            }
            x -= wide;
            self.picture.fill([x, y - 9.0], [10.0, 10.0], b.body.color);
            self.picture
                .text([x + 14.0, y], 8.0, INK, Anchor::Start, false, name);
        }
    }
}

/// A picture, and what a reader of it should know.
#[derive(Clone, Debug)]
pub struct Shot {
    pub png: Vec<u8>,
    pub width: usize,
    pub height: usize,
    /// Pixels per mm of the square views on it.
    pub scale: f64,
    pub notes: Vec<String>,
}

fn title(view: View) -> &'static str {
    match view {
        View::Front => "FRONT",
        View::Back => "BACK",
        View::Left => "LEFT",
        View::Right => "RIGHT",
        View::Top => "TOP",
        View::Bottom => "BOTTOM",
        View::Iso => "ISO",
        View::IsoBack => "ISO FROM BACK",
        View::IsoBelow => "ISO FROM BELOW",
    }
}

fn checked(style: Style) -> Result<()> {
    let ok = |n: usize| (SIDE.0..=SIDE.1).contains(&n);
    if ok(style.width) && ok(style.height) {
        return Ok(());
    }
    Err(springrep::Error::InvalidInput(format!(
        "a picture's sides are {} to {} pixels, not {} by {}",
        SIDE.0, SIDE.1, style.width, style.height
    )))
}

/// `bodies` from one side. The bodies of a section come already cut, by [`cut_away`].
pub fn shot(
    ctx: &Ctx,
    bodies: &[Body],
    view: View,
    cut: Option<Cut>,
    style: Style,
) -> Result<Shot> {
    annotated(ctx, bodies, view, cut, style, &Notes::default())
}

/// How far apart the lines of a legend are, in pixels.
const LINE_HEIGHT: f32 = 16.0;

/// `bodies` from one side, as [`shot`], with `notes` on the picture and their legend under it.
pub fn annotated(
    ctx: &Ctx,
    bodies: &[Body],
    view: View,
    cut: Option<Cut>,
    style: Style,
    notes: &Notes,
) -> Result<Shot> {
    checked(style)?;
    // The names of the bodies have a line of their own below the legend.
    let named = usize::from(bodies.iter().any(|b| !b.name.is_empty()));
    let foot = match notes.legend.len() {
        0 => 0.0,
        n => LINE_HEIGHT * ((n + named) as f32 + 0.6),
    };
    let pane = Pane {
        at: [0.0, 0.0],
        size: [style.width as f32, style.height as f32 - foot],
    };
    let scale = pane.scale(&extent(corners(&bounds(ctx, bodies)?), &view.axes()));
    let mut a = Artist::new(ctx, bodies, style, scale * 1.5)?;
    let title = match cut {
        None => title(view).to_string(),
        Some(c) => format!(
            "SECTION {}={}  {}",
            c.axis.name(),
            figure(c.at),
            title(view)
        ),
    };
    let camera = a.pane(&pane, view, view.square().then_some(scale), &title)?;
    a.notes(&camera, notes);
    if foot > 0.0 {
        a.lines_of(notes, pane.size[1]);
    }
    a.legend();
    let tags: Vec<(&str, &str)> = notes.tags.iter().map(|(k, v)| (*k, v.as_str())).collect();
    Ok(Shot {
        png: a.picture.png(&tags),
        width: style.width,
        height: style.height,
        scale,
        notes: a.notes,
    })
}

/// Top, front, right side and one view aslant on one picture, the square ones to one scale.
pub fn sheet(ctx: &Ctx, bodies: &[Body], style: Style) -> Result<Shot> {
    checked(style)?;
    let half = [style.width as f32 / 2.0, style.height as f32 / 2.0];
    let pane = |x: f32, y: f32| Pane {
        at: [x * half[0], y * half[1]],
        size: half,
    };
    let all = bounds(ctx, bodies)?;
    let square = [
        (pane(0.0, 0.0), View::Top),
        (pane(0.0, 1.0), View::Front),
        (pane(1.0, 1.0), View::Right),
    ];
    let scale = square
        .iter()
        .map(|(p, v)| p.scale(&extent(corners(&all), &v.axes())))
        .fold(f64::INFINITY, f64::min);
    let mut a = Artist::new(ctx, bodies, style, scale * 1.5)?;
    for (p, v) in square {
        a.pane(&p, v, Some(scale), title(v))?;
    }
    a.pane(&pane(1.0, 0.0), View::Iso, None, title(View::Iso))?;
    let (w, h) = (style.width as f32, style.height as f32);
    a.picture.line([half[0], 0.0], [half[0], h], 0.8, HIDDEN);
    a.picture.line([0.0, half[1]], [w, half[1]], 0.8, HIDDEN);
    a.legend();
    // The same line of a body fails in every pane it is drawn in.
    a.notes.dedup();
    Ok(Shot {
        png: a.picture.png(&[]),
        width: style.width,
        height: style.height,
        scale,
        notes: a.notes,
    })
}
