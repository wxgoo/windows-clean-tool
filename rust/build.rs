fn main() {
    println!("cargo:rerun-if-changed=build_resources.rc");
    println!("cargo:rerun-if-changed=assets/broom.ico");
    println!("cargo:rerun-if-changed=assets/wechat_donate.bmp");
    println!("cargo:rerun-if-changed=assets/alipay_donate.bmp");
    embed_resource::compile("build_resources.rc", embed_resource::NONE)
        .manifest_optional()
        .unwrap();
}
