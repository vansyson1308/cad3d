//! Parts and still assemblies from a declared model, `hsa.parametric-model/v1`: parameters with
//! units, sketches of closed loops, features made of them, and where each part stands. All geometry
//! is the kernel's; what it refuses is told by the feature it belongs to, and never drawn.

pub mod build;
mod chance;
pub mod conclusion;
pub mod diff;
pub mod dxf;
pub mod edit;
pub mod expr;
pub mod handed;
pub mod journey;
pub mod judged;
pub mod model;
pub mod motion;
pub mod moving;
mod openings;
pub mod package;
pub mod picture;
pub mod places;
pub mod problem;
pub mod proof;
pub mod record;
pub mod requirements;
pub mod resolve;
mod rest;
pub mod review;
pub mod rolling;
pub mod scope;
pub mod setting;
pub mod sketch;
pub mod step;
pub mod summary;
pub mod sweep;
pub mod target;
pub mod walk;
mod words;
