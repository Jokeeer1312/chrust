use std::{env, fs, path::PathBuf};

fn main() {
    // Icono del ejecutable (el de la ventana lo pone la aplicación).
    println!("cargo:rerun-if-changed=assets/chrust.ico");
    embed_resource::compile("assets/chrust.rc", embed_resource::NONE)
        .manifest_optional()
        .unwrap();
    println!("cargo:rerun-if-changed=vendor/WebView2Loader.dll");
    println!("cargo:rerun-if-changed=filters/chrust-shield.txt");

    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let dll = manifest.join("vendor").join("WebView2Loader.dll");
    if !dll.exists() {
        println!("cargo:warning=No se encontro vendor/WebView2Loader.dll");
        return;
    }

    // OUT_DIR = target/<perfil>/build/<paquete>/<hash>/out
    // El directorio del perfil es el padre de "build".
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    if let Some(profile_dir) = out_dir
        .ancestors()
        .find(|path| path.file_name().and_then(|name| name.to_str()) == Some("build"))
        .and_then(|build_dir| build_dir.parent())
    {
        let dest = profile_dir.join("WebView2Loader.dll");
        if let Err(err) = fs::copy(&dll, &dest) {
            println!("cargo:warning=No se pudo copiar WebView2Loader.dll: {err}");
        }
    }
}
