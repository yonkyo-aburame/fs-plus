//! Ouvre le site officiel dans une fenêtre et y ajoute le script de FS Plus.
//! Le site n'a accès à aucune commande de l'application.

use tauri::{Url, WebviewUrl, WebviewWindowBuilder};

const SCRIPT: &str = include_str!("../fsplus.js");

fn main() {
    tauri::Builder::default()
        .setup(|app| {
            let site: Url = "https://ia.francestudent.org/".parse()?;
            WebviewWindowBuilder::new(app, "main", WebviewUrl::External(site))
                .title("FS Plus")
                .inner_size(1200.0, 820.0)
                .initialization_script(SCRIPT)
                .on_navigation(|url| ["https", "about", "blob"].contains(&url.scheme()))
                .build()?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("ouverture de FS Plus");
}
