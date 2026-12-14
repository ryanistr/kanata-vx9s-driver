fn main() {
    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=assets/vx9s.ico");
        winresource::WindowsResource::new()
            .set_icon("assets/vx9s.ico")
            .set("ProductName", "VX9S Standalone")
            .set("FileDescription", "VX9S Standalone")
            .set("CompanyName", "ryanistr")
            .set("OriginalFilename", "VX9S-Standalone.exe")
            .compile()
            .expect("Windows application resources");
    }
}
