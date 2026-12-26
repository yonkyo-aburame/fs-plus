//! Assemble le script de la page pour macOS, avec les mêmes fichiers que Windows.

use std::{env, fs, path::Path};

const PARTS: [(&str, &[&str]); 5] = [
    ("PC", &["pc.js"]),
    ("EFFORT", &["effort.js"]),
    ("QUOTE", &["quote.js"]),
    ("FOLLOW", &["follow.js"]),
    ("WORK", &["panel.js", "work.js"]),
];

/// Isole une partie : si elle échoue, le reste continue et l'erreur part dans le journal.
fn guard(name: &str, code: &str) -> String {
    format!(
        "try {{\n{code}\n}} catch (e) {{ window.chrome.webview.postMessage('fsplus:report:{name} : ' + (e?.stack ?? e)); }}\n"
    )
}

fn main() {
    let read = |path: &Path| {
        println!("cargo:rerun-if-changed={}", path.display());
        fs::read_to_string(path).expect("compiler d'abord glass/ avec mac/build.sh")
    };
    let src = Path::new("../loader/src");
    let pkg = Path::new("../glass/pkg");
    let mut page = read(&src.join("page.js"));
    for (name, files) in PARTS {
        let code: String = files.iter().map(|f| read(&src.join(f)) + "\n").collect();
        page = page.replace(&format!("/*{name}*/"), &guard(name, &code));
    }
    let page = page
        .replace("/*MODULE*/", &read(&pkg.join("glass_module.js")))
        .replace("/*GLUE*/", &read(&pkg.join("glass.js")));
    let out = env::var("OUT_DIR").unwrap();
    fs::write(Path::new(&out).join("page.js"), page).unwrap();
}
