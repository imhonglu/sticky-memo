fn main() {
    #[cfg(target_os = "windows")]
    {
        let mut res = winresource::WindowsResource::new();
        res.set("ProductName", "Sticky Memo");
        res.set("FileDescription", "Windows Native GPUI Sticky Memo");
        if let Err(err) = res.compile() {
            println!("cargo:warning=failed to compile Windows resource metadata: {err}");
        }
    }
}
