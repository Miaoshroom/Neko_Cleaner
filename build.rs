// Slint 编在这里
fn main() {
    // 告诉 Cargo 这些文件变化时必须重新运行构建脚本
    println!("cargo:rerun-if-changed=ui/app.slint");
    println!("cargo:rerun-if-changed=resources/background.png");
    println!("cargo:rerun-if-changed=resources/icon.png");

    // 把 Slint 中引用的图片资源嵌进二进制
    let config = slint_build::CompilerConfiguration::new()
        .embed_resources(slint_build::EmbedResourcesKind::EmbedFiles);

    // 编译 slint
    slint_build::compile_with_config("ui/app.slint", config).expect("failed to compile Slint UI");
}
