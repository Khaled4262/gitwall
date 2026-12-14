fn main() {
    embed_resource::compile("assets/gitwall.rc", embed_resource::NONE).manifest_optional().unwrap();
}
