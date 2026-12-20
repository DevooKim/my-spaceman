#[expect(
    clippy::disallowed_methods,
    reason = "Cargo passes target configuration to build scripts via environment variables"
)]
fn main() {
    // My Spaceman versions itself apart from upstream (src/fork.rs).
    println!("cargo:rerun-if-changed=fork/VERSION");
    let version = std::fs::read_to_string("fork/VERSION").unwrap_or_default();
    let version = version.trim();
    if version.split('.').count() != 3
        || !version.split('.').all(|part| part.parse::<u32>().is_ok())
    {
        eprintln!("fork/VERSION must hold MAJOR.MINOR.PATCH, not '{version}'");
        std::process::exit(1);
    }
    println!("cargo:rustc-env=MY_SPACEMAN_VERSION={version}");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("macos") {
        return;
    }

    println!("cargo:rerun-if-changed=native/permission_guide.m");
    println!("cargo:rustc-link-lib=framework=AppKit");
    println!("cargo:rustc-link-lib=framework=ApplicationServices");
    println!("cargo:rustc-link-lib=framework=CoreGraphics");
    println!("cargo:rustc-link-lib=framework=CoreImage");
    println!("cargo:rustc-link-lib=framework=QuartzCore");

    cc::Build::new()
        .file("native/permission_guide.m")
        .flag("-fobjc-arc")
        .compile("spaceman_permission_guide");
}
