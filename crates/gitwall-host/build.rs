fn main() {
    embed_resource::compile("assets/gitwall.rc", embed_resource::NONE).manifest_optional().unwrap();
    if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        // Shadow stacks: where the processor has them, Windows stops a function returning anywhere
        // but to its caller.
        println!("cargo:rustc-link-arg-bins=/CETCOMPAT");
        // The DLLs the exe imports come from System32 (LOAD_LIBRARY_SEARCH_SYSTEM32), never from
        // the exe's own folder.
        println!("cargo:rustc-link-arg-bins=/DEPENDENTLOADFLAG:0x800");
    }
}
