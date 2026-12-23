const ICON_RESOURCE: &str = "../../packaging/icons/omegaterm.rc";
const ICON_FOLDER: &str = "../../packaging/icons";

fn main() {
    println!("cargo::rerun-if-changed={ICON_FOLDER}");
    embed_resource::compile_for(ICON_RESOURCE, ["omegaterm"], embed_resource::NONE)
        .manifest_optional()
        .unwrap();
}
