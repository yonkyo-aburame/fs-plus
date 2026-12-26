fn main() {
    println!("cargo:rerun-if-changed=fsplus.js");
    tauri_build::build();
}
