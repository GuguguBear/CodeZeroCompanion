fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winres::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set("FileDescription", "CODE ZERO Field Companion");
        res.set("ProductName", "CODE ZERO Companion");
        res.set("CompanyName", "CODE ZERO");
        res.set("LegalCopyright", "CODE ZERO");
        res.set("FileVersion", "0.4.11.0");
        res.set("ProductVersion", "0.4.11.0");
        if let Err(error) = res.compile() {
            println!("cargo:warning=winres failed: {error}");
        }
    }
}
