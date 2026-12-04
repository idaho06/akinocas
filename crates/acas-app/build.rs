//! Gives the Windows executable a [`MAIN_STACK_BYTES`] main-thread stack instead of the default
//! 1 MiB (see src/stack.rs).

include!("src/stack.rs");

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed=src/stack.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let flag = if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
            format!("/STACK:{MAIN_STACK_BYTES}")
        } else {
            format!("-Wl,--stack,{MAIN_STACK_BYTES}")
        };
        println!("cargo::rustc-link-arg-bins={flag}");
    }
}
