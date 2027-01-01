//! Plate Studio: a local workbench that reviews the nominal geometry of an adapter plate, a
//! rectangle with two patterns of four round through holes, on the springrep kernel. It also keeps
//! LightDock projects, small lamp enclosures of real solids, digits of seven turning bars, and parts
//! and still assemblies designed freely from a declared model.

#![forbid(unsafe_code)]

pub mod agent;
pub mod approval;
pub mod approve;
pub mod calls;
pub mod claims;
pub mod clock;
pub mod desk;
pub mod diff;
pub mod digit_api;
pub mod digits;
pub mod dock_api;
pub mod docks;
pub mod dxf;
pub mod edit;
pub mod evaluate;
pub mod exports;
pub mod feed;
pub mod halves;
pub mod http;
pub mod import;
pub mod jobs;
pub mod kernel;
pub mod key;
pub mod model;
pub mod model_api;
pub mod models;
pub mod motion_api;
pub mod num;
pub mod origins;
pub mod package;
pub mod path_api;
pub mod place;
pub mod project;
pub mod proposal;
pub mod scans;
pub mod search;
pub mod server;
pub mod sheet;
pub mod shelf;
pub mod source;
pub mod sources;
pub mod store;
pub mod texts;
pub mod traces;
pub mod verdict;
