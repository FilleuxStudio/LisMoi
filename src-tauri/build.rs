fn main() {
    // Message clair si le moteur de voix n'a pas encore été compilé (sinon Tauri affiche une erreur peu parlante).
    let target = std::env::var("TARGET").unwrap_or_default();
    let exe = if target.contains("windows") { ".exe" } else { "" };
    let missing: Vec<String> = ["zonos3-server", "zonos3-server-cpu", "spk-encoder-cli"]
        .iter()
        .map(|b| format!("binaries/{b}-{target}{exe}"))
        .filter(|p| !std::path::Path::new(p).exists())
        .collect();
    if !missing.is_empty() {
        eprintln!(
            "\n\nLe moteur de voix n'est pas encore compilé (fichiers manquants : {}).\n\
             Lancez d'abord, depuis la racine du projet :\n\n    bash scripts/build-engine.sh\n\n\
             puis attendez le message « Binaires prêts » (10 à 30 minutes la première fois).\n",
            missing.join(", ")
        );
        std::process::exit(1);
    }
    tauri_build::build()
}
