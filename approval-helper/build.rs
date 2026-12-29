fn main() {
    cxx_qt_build::CxxQtBuilder::new()
        .qt_module("Gui")
        .qt_module("Qml")
        .qt_module("Quick")
        .qt_module("Widgets")
        .qml_module(cxx_qt_build::QmlModule {
            uri: "com.lunaris.approval",
            version_major: 1,
            version_minor: 0,
            rust_files: &["src/bridge.rs"],
            qml_files: &[] as &[&str],
            qrc_files: &[] as &[&str],
        })
        .cc_builder(|cc| {
            cc.include("src");
            cc.file("src/qt_app.cpp");
        })
        .qrc("qml/resources.qrc")
        .build();

    // macOS: Lunaris.app keeps Qt in Contents/Frameworks (macdeployqt,
    // scripts/packaging/macos/make-app.sh; the helper is an app inside it and
    // finds Qt by an rpath that script adds), and room is left for
    // macdeployqt to rewrite the library paths.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo:rustc-link-arg=-Wl,-rpath,@executable_path/../Frameworks");
        println!("cargo:rustc-link-arg=-Wl,-headerpad_max_install_names");
    }

    // Windows: ShellExecuteExW (the agent's commands run as administrator).
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rustc-link-lib=shell32");
        println!("cargo:rustc-link-lib=user32");
    }

    for f in [
        "qml/Main.qml",
        "qml/ApprovalDialog.qml",
        "qml/ManageWindow.qml",
        "qml/Theme.qml",
        "qml/MonoMark.qml",
        "qml/PermissionWindow.qml",
        "qml/qmldir",
        "qml/resources.qrc",
        "qml/icons/icon.png",
        "qml/icons/tray-mono.png",
        "qml/icons/tray-mono@2x.png",
        "qml/icons/tray-mono-16.png",
        "qml/icons/tray-mono-20.png",
        "qml/icons/tray-mono-24.png",
        "qml/icons/tray-mono-32.png",
        "qml/icons/tray-mono-40.png",
        "qml/icons/tray-mono-48.png",
        "qml/icons/tray-mono-64.png",
        "src/qt_app.cpp",
        "src/qt_app.h",
    ] {
        println!("cargo:rerun-if-changed={f}");
    }
}
