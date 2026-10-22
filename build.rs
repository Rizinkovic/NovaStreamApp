fn main() {
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set("ProductName", "NovaStream Pro");
        res.set("FileDescription", "NovaStream Pro - Ultimate Downloader");
        res.set("CompanyName", "Rizinkovic");
        res.set("LegalCopyright", "Copyright (c) Song Richard (Rizinkovic)");
        let _ = res.compile();
    }
}
