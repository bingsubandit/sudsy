fn main() {
    let src_dir = std::path::Path::new("src");
    let mut config = cc::Build::new();
    config
        .std("c11")
        .include(src_dir)
        .flag_if_supported("-Wno-unused-value");
    #[cfg(target_env = "msvc")]
    config.flag("-utf-8");
    for file in ["parser.c", "scanner.c"] {
        let path = src_dir.join(file);
        config.file(&path);
        println!("cargo:rerun-if-changed={}", path.display());
    }
    println!("cargo:rerun-if-changed=common/scanner.h");
    config.compile("tree-sitter-xml");
}
