fn main() {
    println!("cargo:rerun-if-changed=assets/media-presence.rc");
    println!("cargo:rerun-if-changed=assets/media-presence.ico");
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        embed_resource::compile("assets/media-presence.rc", embed_resource::NONE)
            .manifest_required()
            .expect("could not embed the Media Presence icon");
    }
}
