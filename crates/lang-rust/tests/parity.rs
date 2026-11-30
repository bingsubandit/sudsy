//! Private parity run: formats the files of `$RP_DIR/list.tsv` into `$RP_DIR/out`.

use provider_api::LanguageProvider;
use provider_api::SourceFile;
use provider_api::format::format_file;

#[test]
#[ignore]
fn parity_dump() {
    let dir = std::path::PathBuf::from(std::env::var("RP_DIR").unwrap());
    let p = lang_rust::provider();
    let options = p.option_schema().defaults();
    let list = std::fs::read_to_string(dir.join("list.tsv")).unwrap();
    let (mut bytes, mut time) = (0usize, std::time::Duration::ZERO);
    for line in list.lines() {
        let mut it = line.splitn(3, '\t');
        let (i, _ed, path) = (it.next().unwrap(), it.next().unwrap(), it.next().unwrap());
        let Ok(text) = std::fs::read_to_string(path) else {
            continue;
        };
        let file = SourceFile::new("a.rs", 1, &text);
        let t = std::time::Instant::now();
        let r = std::panic::catch_unwind(|| {
            format_file(&p, &file, &options, &core_format::DirectiveTable::default())
        });
        time += t.elapsed();
        bytes += text.len();
        let out = match r {
            Ok(Ok(s)) => s,
            Ok(Err(e)) => format!("ERROR {e}"),
            Err(_) => "PANIC".to_string(),
        };
        std::fs::write(dir.join("out").join(format!("{i}.rs")), out).unwrap();
    }
    eprintln!("format time {time:?} for {bytes} bytes");
}
