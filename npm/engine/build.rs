fn main() {
    // The default of 1 MB isn't enough for a plugin that nests deeply, and JavaScript can't recover from running out.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("wasi") {
        println!("cargo::rustc-link-arg-bins=-zstack-size=8388608");
    }
}
