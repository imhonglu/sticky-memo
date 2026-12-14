//! Windows 실행 파일에 제품 이름, 파일 설명과 앱 아이콘을 리소스로 포함합니다.

#![forbid(unsafe_code)]

// 빌드 스크립트의 cfg는 호스트 기준이므로 Windows 네이티브 빌드에서만 winresource로 리소스를 컴파일합니다.
// https://doc.rust-lang.org/cargo/reference/build-scripts.html#inputs-to-the-build-script
#[cfg(target_os = "windows")]
fn main() -> std::io::Result<()> {
    const ICON_PATH: &str = "../../packaging/icons/app.ico";
    println!("cargo:rerun-if-changed={ICON_PATH}");

    let mut res = winresource::WindowsResource::new();
    res.set_icon(ICON_PATH);
    res.set("ProductName", "Sticky Memo");
    res.set("FileDescription", "Windows Native GPUI Sticky Memo");
    res.compile()
}

#[cfg(not(target_os = "windows"))]
fn main() {}
