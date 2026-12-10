//! A versao do manifesto embutido acompanha a do `Cargo.toml`.
//!
//! O `recursos/arca.manifest` nasceu com `version="0.1.0.0"` e ficou assim
//! enquanto o pacote subia ate a `2.2.0`: ninguem le aquele campo na rotina, e
//! por isso ninguem o via envelhecer. E uma versao embutida no `arca.exe`, e
//! ela nao pode contradizer a do `--version`. Achado na analise de 10/12/2026
//! (WPC-704).
//!
//! O manifesto guarda quatro numeros e o `Cargo.toml` tres. O quarto e zero, e
//! o teste cobra isso tambem: um quarto numero que mudasse sozinho seria uma
//! versao que o pacote nao tem.

#[test]
fn a_versao_do_manifesto_e_a_do_pacote() {
    let manifesto = include_str!("../recursos/arca.manifest");
    let esperada = format!("version=\"{}.0\"", env!("CARGO_PKG_VERSION"));

    let identidade = manifesto
        .lines()
        .find(|linha| linha.contains("<assemblyIdentity"))
        .expect("o manifesto tem a identidade do executavel");

    assert!(
        identidade.contains(&esperada),
        "o manifesto diz `{}`, e o pacote e `{}`. Ao mudar a versao no \
         `Cargo.toml`, mude tambem `recursos/arca.manifest`",
        identidade.trim(),
        env!("CARGO_PKG_VERSION")
    );
}
