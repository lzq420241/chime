#![allow(non_upper_case_globals)]
#![allow(non_camel_case_types)]
#![allow(non_snake_case)]
#![allow(clippy::all)]

include!(concat!(env!("OUT_DIR"), "/bindings.rs"));

#[cfg(all(target_arch = "x86_64", target_os = "macos"))]
mod intel_half;
#[cfg(all(target_arch = "x86_64", target_os = "macos"))]
pub use intel_half::*;
