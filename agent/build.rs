fn main() {
    println!("cargo:rerun-if-changed=../src-tauri/icons/icon.ico");
    winresource::WindowsResource::new()
        .set_icon("../src-tauri/icons/icon.ico")
        .compile()
        .unwrap();
}
