//! The icon and the version of the application, on Windows.

fn main() {
    println!("cargo:rerun-if-changed=../../installer/assets/boreal.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut resource = winresource::WindowsResource::new();
    resource
        .set_icon("../../installer/assets/boreal.ico")
        .set("ProductName", "Boréal")
        .set("FileDescription", "Boréal")
        .set("LegalCopyright", "Copyright (C) 2026 BigDaveP");
    if let Err(error) = resource.compile() {
        panic!("the application's icon: {error}");
    }
}
