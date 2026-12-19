fn main() {
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rerun-if-changed=packaging/app.ico");
        println!("cargo:rerun-if-changed=packaging/app.rc");
        let res = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("app.res");
        let rc = std::env::var_os("RC").unwrap_or_else(|| "rc.exe".into());
        let ok = std::process::Command::new(rc)
            .current_dir("packaging")
            .args(["/nologo", "/fo"])
            .arg(&res)
            .arg("app.rc")
            .status()
            .expect("Run inside a Windows SDK developer shell or set RC to rc.exe");
        assert!(ok.success(), "resource compiler failed");
        println!("cargo:rustc-link-arg={}", res.display());
        println!("cargo:rustc-link-arg=/MANIFEST:EMBED");
        println!("cargo:rustc-link-arg=/MANIFESTDEPENDENCY:type='win32' name='Microsoft.Windows.Common-Controls' version='6.0.0.0' processorArchitecture='*' publicKeyToken='6595b64144ccf1df' language='*'");
    }
    tonic_build::configure()
        .build_server(false)
        .compile_protos(&["proto/daemon.proto"], &["proto"])
        .expect("protoc 25+ is required");
}
