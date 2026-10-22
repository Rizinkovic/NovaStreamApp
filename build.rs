fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/icon.ico");
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set("ProductName", "NovaStream Pro");
        res.set("FileDescription", "NovaStream Pro - Ultimate Downloader");
        res.set("CompanyName", "Rizinkovic");
        res.set("LegalCopyright", "Copyright (c) Song Richard (Rizinkovic)");
        // A missing icon/version resource must not break the build, but don't hide it either.
        if let Err(e) = res.compile() {
            println!("cargo:warning=could not embed Windows resources: {e}");
        }
    }
}
