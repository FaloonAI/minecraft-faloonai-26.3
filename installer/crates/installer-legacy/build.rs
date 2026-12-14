fn main() {
    let manifest = std::path::Path::new("faloonai-installer.exe.manifest")
        .canonicalize()
        .expect("Не найден манифест faloonai-installer.exe.manifest");
    println!("cargo:rustc-link-arg-bins=/MANIFEST:EMBED");
    println!("cargo:rustc-link-arg-bins=/MANIFESTINPUT:{}", manifest.display());
    println!("cargo:rerun-if-changed=faloonai-installer.exe.manifest");
}
