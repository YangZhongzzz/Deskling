fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        println!("cargo:rerun-if-changed=assets/icon.ico");
        println!("cargo:rerun-if-changed=assets/settings.rc");
        res.set_icon("assets/icon.ico");
        res.append_rc_content(include_str!("assets/settings.rc"));
        res.set("FileDescription", "Deskling");
        res.set("ProductName", "Deskling");
        res.compile().expect("failed to embed Windows resources");
    }
}
