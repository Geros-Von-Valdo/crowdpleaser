fn main() {
    // recompila o recurso de ícone do Windows quando os ícones mudam
    println!("cargo:rerun-if-changed=icons");
    println!("cargo:rerun-if-changed=tauri.conf.json");
    tauri_build::build()
}
