//! Packs the sample avatar, so that Sona has something to wear on the first start.

fn main() {
    let folder = "../../avatars/pip";
    println!("cargo::rerun-if-changed={folder}");
    let package = sona::Package::read_folder(folder.as_ref()).and_then(|package| package.zip()).expect("avatars/pip is readable");
    let target = std::path::Path::new(&std::env::var_os("OUT_DIR").expect("set by cargo")).join("pip.sona");
    std::fs::write(target, package).expect("the build folder is writable");
}
