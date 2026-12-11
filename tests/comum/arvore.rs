//! Os fontes que as varreduras de arquitetura leem.
//!
//! Morava copiado em `s1_nenhum_acesso_raw.rs`, `b10_nada_e_apagado.rs` e
//! `s6_o_tempo_nao_decide.rs` ate 10/12/2026, quando a revisao da WPC-704
//! achou as copias. Cada arquivo de `tests/` e um crate proprio, e quem precisa
//! disto o inclui com `#[path]`: um modulo por funcao, para nenhum crate
//! carregar o que nao usa.

use std::path::{Path, PathBuf};

/// Os `.rs` debaixo de `diretorio`, em qualquer profundidade.
pub fn fontes(diretorio: &Path, encontrados: &mut Vec<PathBuf>) {
    let leitura = std::fs::read_dir(diretorio)
        .unwrap_or_else(|erro| panic!("nao consegui ler {}: {erro}", diretorio.display()));

    for entrada in leitura {
        let caminho = entrada.expect("entrada de diretorio").path();
        if caminho.is_dir() {
            fontes(&caminho, encontrados);
        } else if caminho.extension().is_some_and(|ext| ext == "rs") {
            encontrados.push(caminho);
        }
    }
}
