/*
 * Compilation des modules C++ via la crate cc.
 * Le standard est porte par .std() pour etre reconnu par MSVC comme par GCC.
 * La crate cc emet deja les directives de liaison de la bibliotheque statique.
 */
use std::env;
use std::path::PathBuf;

fn main() {
    // Reexecuter le script de build si un module C++ change.
    let manifest_dir =
        PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR manquant"));
    let cpp_dir = manifest_dir.join("src/cpp_modules");
    println!("cargo:rerun-if-changed={}", cpp_dir.display());

    // Les quatre modules C++ sont compiles dans une seule bibliotheque statique.
    cc::Build::new()
        .cpp(true)
        .std("c++17")
        .file(cpp_dir.join("file_service.cpp"))
        .file(cpp_dir.join("wiki_links.cpp"))
        .file(cpp_dir.join("markdown_tables.cpp"))
        .file(cpp_dir.join("license.cpp"))
        .compile("cpp_modules");
}
