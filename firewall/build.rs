fn main() {
    let manifest = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../viewer.manifest");
    println!("cargo:rustc-link-arg-bin=firewall-viewer=/MANIFEST:EMBED");
    println!(
        "cargo:rustc-link-arg-bin=firewall-viewer=/MANIFESTINPUT:{}",
        manifest.display()
    );
    println!("cargo:rerun-if-changed={}", manifest.display());
}
