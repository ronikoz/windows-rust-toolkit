fn main() {
    let manifest = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../viewer.manifest");
    println!("cargo:rustc-link-arg-bin=network-viewer=/MANIFEST:EMBED");
    println!(
        "cargo:rustc-link-arg-bin=network-viewer=/MANIFESTINPUT:{}",
        manifest.display()
    );
    println!("cargo:rerun-if-changed={}", manifest.display());
}
