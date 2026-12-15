//! Windows: the program's icon and its manifest. macOS: where it finds Qt.
//!
//! The manifest asks for no administrator rights (`asInvoker`): the client
//! only shows streams. Earlier versions were also the host agent and asked for
//! them, to send input to elevated windows of this computer; that is
//! lunaris-agent's now.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=icons/icon.ico");
    println!("cargo:rerun-if-changed=windows/app.manifest");
    // macOS: the viewer's app keeps Qt in Contents/Frameworks: the program
    // looks there, and room is left for macdeployqt to rewrite the library
    // paths. Inside Lunaris.app (scripts/packaging/macos/make-app.sh) it uses
    // the outer app's Qt instead, by an rpath that script adds.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo:rustc-link-arg=-Wl,-rpath,@executable_path/../Frameworks");
        println!("cargo:rustc-link-arg=-Wl,-headerpad_max_install_names");
    }
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut res = winresource::WindowsResource::new();
    res.set_icon("icons/icon.ico");
    res.set_manifest_file("windows/app.manifest");
    res.set("ProductName", "Lunaris Client");
    res.set("FileDescription", "Lunaris Client");
    if let Err(e) = res.compile() {
        panic!("The Windows resources (icon, manifest) could not be compiled: {}", e);
    }
}
