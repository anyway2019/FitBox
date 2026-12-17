fn main() {
    #[cfg(windows)]
    {
        let mut resource = winres::WindowsResource::new();
        if let Ok(rc_path) = std::env::var("FITBOX_RC_PATH") {
            if let Some(bin_dir) = std::path::Path::new(&rc_path).parent() {
                if let Some(bin_dir) = bin_dir.to_str() {
                    resource.set_toolkit_path(bin_dir);
                }
            }
        }
        resource.set_icon("../../assets/icons/fitbox.ico");
        resource.set("ProductName", "FitBox");
        resource.set("FileDescription", "FitBox FIT Activity Analyzer");
        resource.set("CompanyName", "FitBox Contributors");
        resource.set("LegalCopyright", "Copyright (c) FitBox Contributors");
        resource.set("OriginalFilename", "fitbox.exe");
        resource.set("FileVersion", env!("CARGO_PKG_VERSION"));
        resource.set("ProductVersion", env!("CARGO_PKG_VERSION"));
        resource
            .compile()
            .expect("failed to compile Windows resources");
    }
}
