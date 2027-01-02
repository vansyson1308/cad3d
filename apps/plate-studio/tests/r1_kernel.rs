//! The first proof the app rests on: the sample plate built, checked, measured, written as STEP,
//! read back and meshed by the kernel itself.

use std::f64::consts::PI;

use plate_studio::kernel::{Failure, Kernel, Springrep, build, verify_step};
use plate_studio::model::{PlateSpec, holes, sample_spec};
use springrep::{
    ctx::Ctx,
    math::{Frame, Vec2, Vec3},
    measure,
    profile::Profile,
    topo::Brep,
};

#[test]
fn r1_builds_checks_exports_reads_back_and_meshes() {
    let spec = sample_spec();
    let built = build(&Springrep, &Ctx::new(), &spec, "R1").expect("the sample builds");
    let want = 8.0 * (9600.0 - 100.0 * PI);
    for v in [&built.solid, &built.step_read_back] {
        assert_eq!(v.measured.solids, 1);
        assert_eq!(v.measured.through_holes, 8);
        assert_eq!(v.measured.holes.len(), 8);
        assert!((v.measured.volume - want).abs() < 1e-6, "{v:?}");
        assert!((v.measured.volume - 74286.725877).abs() < 1e-5);
        assert_eq!(v.measured.bbox_min.map(|x| x.round()), [-60.0, -40.0, 0.0]);
        assert_eq!(v.measured.bbox_max.map(|x| x.round()), [60.0, 40.0, 8.0]);
    }
    assert!(built.step.starts_with("ISO-10303-21;"));
    assert_eq!(&built.shown.glb[..4], b"glTF");
    assert_eq!(built.shown.faces.len(), 14);
    println!(
        "volume {:.6}  deviation {:?}  step {} bytes  glb {} bytes  {} triangles  {:?}",
        built.solid.measured.volume,
        built.step_read_back.deviation,
        built.step.len(),
        built.shown.glb.len(),
        built.shown.triangles,
        built.timings,
    );
}

/// Off-centre patterns and a turned B: a Y taken downwards, or a turn taken the wrong way, puts a
/// hole where the read-back does not find it.
#[test]
fn off_centre_plate_keeps_x_and_y_apart_through_step() {
    let mut spec = sample_spec();
    spec.a.center_x = -7.5;
    spec.a.center_y = 4.25;
    spec.b.center_x = 6.0;
    spec.b.center_y = -3.5;
    spec.b.pitch_x = 40.0;
    spec.b.pitch_y = 22.0;
    spec.b.rotation = 90;
    let built = build(&Springrep, &Ctx::new(), &spec, "lech").expect("it builds");
    let mut flipped = spec.clone();
    flipped.a.center_y = -4.25;
    flipped.b.center_y = 3.5;
    assert!(matches!(
        verify_step(&Ctx::new(), &built.step, &flipped),
        Err(Failure::Mismatch { .. })
    ));
    let mut wrong_way = spec.clone();
    wrong_way.b.rotation = 0;
    assert!(verify_step(&Ctx::new(), &built.step, &wrong_way).is_err());
    let ne = holes(&spec).into_iter().find(|h| h.id == "B.NE").unwrap();
    assert_eq!((ne.x, ne.y), (6.0 - 11.0, -3.5 + 20.0));
}

/// The sample plate with B.NE alone moved 0.05 mm to the right.
fn with_one_hole_moved(ctx: &Ctx) -> springrep::Result<Brep> {
    let spec = sample_spec();
    let rims = holes(&spec).into_iter().flat_map(|h| {
        let x = if h.id == "B.NE" { h.x + 0.05 } else { h.x };
        Profile::named_circle(Vec2::new(x, h.y), h.d, &h.id).loops
    });
    let profile = Profile::rect(Vec2::ZERO, 120.0, 80.0).with_holes(rims);
    let base = Frame::new(Vec3::ZERO, Vec3::Z, Vec3::X)?;
    springrep::ctx::sweep::extrude(ctx, &profile, &base, 8.0, "plate")
}

/// A plate with one hole moved has the volume of the plate asked for. The volume says nothing; the
/// axes read back from the STEP do.
#[test]
fn a_moved_hole_of_the_same_volume_is_caught_on_read_back() {
    struct WritesOneHoleMoved;
    impl Kernel for WritesOneHoleMoved {
        fn solid(&self, ctx: &Ctx, spec: &PlateSpec) -> springrep::Result<Brep> {
            Springrep.solid(ctx, spec)
        }
        fn step(&self, ctx: &Ctx, _: &Brep, name: &str) -> springrep::Result<String> {
            Springrep.step(ctx, &with_one_hole_moved(ctx)?, name)
        }
    }
    let spec = sample_spec();
    let ctx = Ctx::new();
    let right = measure::volume(&Springrep.solid(&ctx, &spec).unwrap());
    let wrong = measure::volume(&with_one_hole_moved(&ctx).unwrap());
    assert!(((right - wrong) / right).abs() < 1e-12, "{right} {wrong}");
    match build(&WritesOneHoleMoved, &ctx, &spec, "R1") {
        Err(Failure::Mismatch { stage, reasons }) => {
            assert_eq!(stage, "Đọc lại STEP");
            assert_eq!(reasons.len(), 1, "{reasons:?}");
            assert!(reasons[0].contains("B.NE"), "{reasons:?}");
        }
        other => panic!("not caught: {:?}", other.map(|b| b.timings)),
    }
}

/// Gaps down to the size the review still calls sound: whatever arithmetic lets through at a rule
/// of 0, the kernel builds and reads back.
#[test]
fn what_the_review_calls_sound_the_kernel_builds() {
    for gap in [1e-1, 1e-2, 1e-3, 1e-4, 1e-5, 1e-6] {
        let mut spec = sample_spec();
        spec.rules.min_hole_gap = 0.0;
        spec.a.pitch_y = 40.0;
        spec.b.pitch_x = 80.0 - 2.0 * (7.0 + gap);
        assert!(plate_studio::evaluate::review(&spec).shape_ok);
        let built = build(&Springrep, &Ctx::new(), &spec, "mong");
        assert!(built.is_ok(), "gap {gap}: {:?}", built.err());
    }
}
