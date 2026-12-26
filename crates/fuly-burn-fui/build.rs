//! 为 Windows 可执行文件嵌入图标与版本资源；其他平台不参与构建。

fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");

    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut resource = winresource::WindowsResource::new();
        resource.set_icon("assets/icon.ico");
        resource.set("FileDescription", "fuly刻录");
        resource.set("ProductName", "fuly刻录");
        resource.set("OriginalFilename", "fuly-burn.exe");
        resource.compile().expect("嵌入 Windows 图标与版本资源失败");
    }
}
