fn main() {
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/dictator.ico");
        res.set("ProductName", "Dictator");
        res.set("FileDescription", "Dictator — local push-to-talk dictation");
        res.set("CompanyName", "it&.");
        let _ = res.compile();
    }
}
