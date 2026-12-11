//! O corte dos modulos de teste, que as varreduras de B-10 e de S-6 fazem
//! antes de olhar o codigo de producao.
//!
//! Havia uma copia em cada uma ate 10/12/2026, e elas ja tinham divergido: a de
//! S-6 juntava as linhas num texto so, e a recusa dela dizia um numero de
//! linha que nao era o do arquivo (revisao da WPC-704). O teste do corte mora
//! em `b10_nada_e_apagado.rs`, `o_corte_tira_so_os_modulos_de_teste`.

/// As linhas do arquivo fora dos modulos de teste, com o numero que tinham.
///
/// A convencao deste repositorio poe o `#[cfg(test)] mod testes` no fim de
/// cada arquivo, e teste que limpa o proprio diretorio temporario nao e o que
/// B-10 governa. Ate 10/12/2026 o corte era no **primeiro** `#[cfg(test)]`, e
/// o de `src/nome.rs` esta numa funcao no meio do codigo de producao: tudo
/// depois dela escapava (WPC-704). Agora sai so o modulo que o atributo
/// marca — do atributo ate o `}` na coluna zero que o fecha —, e o que vier
/// depois dele volta a ser varrido.
///
/// O corte erra para o lado barulhento. Um `}` sozinho numa string do teste
/// encerra o modulo antes da hora, e o resto dele passa a ser varrido: o
/// teste reprova algo que devia aceitar, e nunca o contrario.
pub fn linhas_de_producao(conteudo: &str) -> Vec<(usize, &str)> {
    let linhas: Vec<&str> = conteudo.lines().collect();
    let mut producao = Vec::new();
    let mut i = 0;

    while i < linhas.len() {
        if linhas[i] == "#[cfg(test)]" {
            // Outros atributos e comentarios podem vir entre ele e o modulo:
            // `src/adaptadores/windows/sistema.rs` tem `#[cfg(windows)]` ali.
            let mut item = i + 1;
            while item < linhas.len()
                && (linhas[item].starts_with("#[") || linhas[item].starts_with("//"))
            {
                item += 1;
            }
            let declaracao = linhas.get(item).copied().unwrap_or_default();
            let e_modulo = ["mod ", "pub mod ", "pub(crate) mod "]
                .iter()
                .any(|inicio| declaracao.starts_with(inicio));

            if e_modulo && declaracao.trim_end().ends_with('{') {
                let fim = (item + 1..linhas.len())
                    .find(|&j| linhas[j] == "}")
                    .unwrap_or_else(|| {
                        panic!(
                            "o modulo de testes da linha {} nao fecha com um `}}` na coluna \
                             zero, e cortar ate o fim do arquivo esconderia o que vem depois",
                            item + 1
                        )
                    });
                i = fim + 1;
                continue;
            }
            if e_modulo {
                // `mod testes;`, num arquivo proprio: so a declaracao sai.
                i = item + 1;
                continue;
            }
        }
        producao.push((i + 1, linhas[i]));
        i += 1;
    }

    producao
}
