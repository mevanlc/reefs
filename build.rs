use std::{
    env, fs,
    io::{self, Write},
    path::{MAIN_SEPARATOR, Path, PathBuf},
};

fn main() -> io::Result<()> {
    println!("cargo:rerun-if-changed=config.kdl");
    println!("cargo:rerun-if-changed=art");

    let mut files = vec![PathBuf::from("config.kdl")];
    collect_kdls(Path::new("art"), &mut files)?;
    files.sort();

    let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo sets OUT_DIR"));
    let mut manifest = fs::File::create(out_dir.join("default_kdls.rs"))?;
    writeln!(manifest, "&[")?;
    for file in files {
        let path = file.to_str().expect("bundled KDL paths are UTF-8");
        let path = path.replace(MAIN_SEPARATOR, "/");
        writeln!(
            manifest,
            "    ({path:?}, include_bytes!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/\", {path:?}))),"
        )?;
    }
    writeln!(manifest, "]")?;

    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        winresource::WindowsResource::new()
            .set_icon("art/app-icon.ico")
            .compile()
            .expect("failed to embed Windows application icon");
    }
    Ok(())
}

fn collect_kdls(dir: &Path, files: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        let path = entry.path();
        if file_type.is_dir() {
            collect_kdls(&path, files)?;
        } else if file_type.is_file() && path.extension().is_some_and(|ext| ext == "kdl") {
            files.push(path);
        }
    }
    Ok(())
}
