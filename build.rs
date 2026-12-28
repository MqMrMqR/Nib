fn main() {
    println!("cargo:rerun-if-changed=assets/Nib.ico");
    winresource::WindowsResource::new()
        .set_icon("assets/Nib.ico")
        .set("FileDescription", "Nib • Desktop ink")
        .set("ProductName", "Nib")
        .compile()
        .expect("Install the Windows SDK resource compiler");
}
