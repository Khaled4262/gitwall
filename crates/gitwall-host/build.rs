fn main() {
    embed_resource::compile("assets/gitwall.rc", embed_resource::NONE).manifest_optional().unwrap();
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        // Shadow stacks: where the processor has them, Windows stops a function returning anywhere
        // but to its caller.
        println!("cargo:rustc-link-arg-bins=/CETCOMPAT");
    }
}
