fn main() {
    println!("cargo:rerun-if-changed=resources/windows/app.rc");
    println!("cargo:rerun-if-changed=resources/windows/aster.ico");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        // GPUI 从当前 exe 加载编号 1 的图标,任务栏与资源管理器因此使用同一份资源。
        embed_resource::compile("resources/windows/app.rc", embed_resource::NONE)
            .manifest_required()
            .expect("无法将 Aster 图标嵌入 Windows 程序");
    }
}
