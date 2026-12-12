fn main() {
    println!("cargo:rustc-link-arg-bin=event-viewer=/MANIFEST:EMBED");
    println!("cargo:rustc-link-arg-bin=event-viewer=/MANIFESTINPUT:viewer.manifest");
    println!("cargo:rerun-if-changed=viewer.manifest");
}
