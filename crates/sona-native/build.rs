//! Packs the sample avatars, so that Sona has something to wear on the first start.

fn main() {
    for name in ["pip", "rusk"] {
        let folder = format!("../../avatars/{name}");
        println!("cargo::rerun-if-changed={folder}");
        let package =
            sona::Package::read_folder(folder.as_ref()).and_then(|package| package.zip()).expect("the avatar is readable");
        let target = std::path::Path::new(&std::env::var_os("OUT_DIR").expect("set by cargo")).join(name).with_extension("sona");
        std::fs::write(target, package).expect("the build folder is writable");
    }
}
