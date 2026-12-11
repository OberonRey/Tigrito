// Incrusta el icono y los datos de versión en el .exe de Windows.
fn main() {
    println!("cargo:rerun-if-changed=assets/icono.ico");
    #[cfg(windows)]
    {
        let mut recurso = winresource::WindowsResource::new();
        recurso
            .set_icon("assets/icono.ico")
            .set("ProductName", "Tigrito")
            .set("FileDescription", "Tigrito")
            .set("LegalCopyright", "© 2026 Nicolas Matias Fuentes Hernandez · MIT");
        if let Err(e) = recurso.compile() {
            println!("cargo:warning=No se pudo incrustar el icono: {e}");
        }
    }
}
