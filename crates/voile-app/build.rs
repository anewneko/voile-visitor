use std::env;

const ICON: &str = "assets/voile-visitor.ico";

fn main() {
    println!("cargo::rerun-if-changed={ICON}");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut resource = winresource::WindowsResource::new();
    resource
        .set_icon(ICON)
        .set("FileDescription", "ヴワルビジター")
        .set("ProductName", "ヴワルビジター（Voile Visitor）")
        .set("OriginalFilename", "vwv.exe")
        .set("InternalName", "vwv");
    if let Err(error) = resource.compile_for("vwv") {
        println!("cargo::warning=無法嵌入應用程式圖示（需要 Windows SDK 的 rc.exe）：{error}");
    }
}
