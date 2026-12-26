//! Assemble le script de la page : contrôle du PC, suivi, mode Work, verre et chargeur.

use std::{env, fs, path::Path};

/// Échappe un texte pour une chaîne JavaScript entre guillemets.
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 16);
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            '\u{2028}' => out.push_str("\\u2028"),
            '\u{2029}' => out.push_str("\\u2029"),
            c => out.push(c),
        }
    }
    out
}

/// Isole une partie du script : si elle échoue, le reste de FS Plus continue de marcher
/// et l'erreur part dans le journal.
fn guard(name: &str, code: &str) -> String {
    format!(
        "// {name}\ntry {{\n{code}\n}} catch (e) {{\n  try {{ window.chrome.webview.postMessage('fsplus:report:{name} : ' + ((e && e.stack) || e)); }} catch (_) {{}}\n}}\n"
    )
}

fn main() {
    let pkg = Path::new("../glass/pkg");
    let (glue, module) = (pkg.join("glass.js"), pkg.join("glass_module.js"));
    println!("cargo:rerun-if-changed={}", glue.display());
    println!("cargo:rerun-if-changed={}", module.display());
    println!("cargo:rerun-if-changed=../loader/src/page.js");
    println!("cargo:rerun-if-changed=../loader/src/pc.js");
    println!("cargo:rerun-if-changed=../loader/src/effort.js");
    println!("cargo:rerun-if-changed=../loader/src/quote.js");
    println!("cargo:rerun-if-changed=../loader/src/follow.js");
    println!("cargo:rerun-if-changed=src/shim.js");
    println!("cargo:rerun-if-changed=src/work/work.css");
    for part in ["logic.js", "ui.js", "app.js"] {
        println!("cargo:rerun-if-changed=src/work/{part}");
    }
    let read = |path: &Path| {
        fs::read_to_string(path).expect("construire d'abord le verre (glass/pkg), voir mac/build.sh")
    };
    let work_dir = Path::new("src/work");
    let mut work = String::new();
    if work_dir.is_dir() {
        let css = fs::read_to_string(work_dir.join("work.css")).unwrap_or_default();
        work.push_str(&format!("window.__fspWorkCss = \"{}\";\n", escape(&css)));
        for part in ["logic.js", "ui.js", "app.js"] {
            if let Ok(source) = fs::read_to_string(work_dir.join(part)) {
                work.push_str(&source);
                work.push('\n');
            }
        }
    }
    let page = read(Path::new("../loader/src/page.js"))
        .replace("/*PC*/", &guard("pc", &read(Path::new("../loader/src/pc.js"))))
        .replace("/*EFFORT*/", &guard("effort", &read(Path::new("../loader/src/effort.js"))))
        .replace("/*QUOTE*/", &guard("demander", &read(Path::new("../loader/src/quote.js"))))
        .replace("/*FOLLOW*/", &guard("suivi", &read(Path::new("../loader/src/follow.js"))))
        .replace("/*WORK*/", &guard("mode Work", &work))
        .replace("/*MODULE*/", &read(&module))
        .replace("/*GLUE*/", &read(&glue));
    fs::write(
        Path::new(&env::var("OUT_DIR").unwrap()).join("page.js"),
        page,
    )
    .unwrap();
}
