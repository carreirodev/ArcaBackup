//! S-6 como propriedade verificavel da arquitetura.
//!
//! O requisito diz que o ARCA nunca compara uma data escrita pelo Windows com
//! outra escrita pelo Linux para decidir se um desfecho pertence a um job.
//! Isso ja foi um comentario, e o comentario nao impediu: uma trava construida
//! sobre comparacao de datas reprovou um backup perfeito neste projeto
//! (§4.3, ADR-0001). O Clonezilla lê o RTC — hora local do Windows — como se
//! fosse UTC e roda 3 h adiantado, permanentemente (P-7).
//!
//! Ha data no ARCA, e ela e legitima: `arca list` mostra `21/08` ao lado de
//! cada imagem, e `crate::portas::Entrada` carrega o `modificado_em` do
//! sistema de arquivos. O que este teste cobra nao e ausencia de data — e que
//! **o codigo que decide nao alcance nenhuma**.
//!
//! Duas frentes, e a segunda e a que importa mais:
//!
//! 1. `MomentoDoArmar` guarda texto e nao se ordena: nao deriva `PartialOrd`
//!    nem `Ord`, e ninguem os escreve a mao. Ate 10/12/2026 so o `derive` era
//!    conferido, e um `impl PartialOrd for MomentoDoArmar` de quatro linhas
//!    em qualquer arquivo de `src/` fazia `armado_em < outra_coisa` compilar
//!    do mesmo jeito (WPC-704).
//! 2. **Os modulos que julgam nao mencionam tempo em forma nenhuma.** Sao tres,
//!    e ate 10/12/2026 so o primeiro era varrido (WPC-704): `src/desfecho.rs`
//!    julga a quem um `arca-fim.txt` pertence; `src/colheita.rs` colhe o job
//!    de outro computador e decide se ele se encerra; `src/comandos/resultado.rs`
//!    colhe o deste, escolhe a pasta e a sondagem do job e decide o codigo de
//!    saida. Nao e disciplina: e que o tipo nao esta la para ser usado.
//!
//! O texto do momento nao e defesa sozinho. `como_texto` devolve
//! `2026-08-22T18:14:03-03:00`, e `<` entre dois desses compila — e, no mesmo
//! fuso, ordena por data, como string. Por isso a segunda frente tambem
//! proibe o `armado_em` nos modulos que julgam.
//!
//! # Uma terceira frente nasceu na E12, e ela **nao** e uma varredura daqui
//!
//! `src/blkdev.rs` decide **qual disco entra numa receita destrutiva**, e a
//! sondagem pôs um `DateTime` dentro de `Origem` — a hora em que ela rodou, que
//! a tela imprime. A regra que se escreve sem pensar seria *"a fonte mais
//! recente ganha"*, e ela seria errada duas vezes: a sondagem ganha **por ser
//! sondagem** (ela descreve o computador de agora por construcao), e comparar o
//! `mtime` de uma imagem com o de uma sondagem seria comparar uma data escrita
//! pelo Clonezilla — 3 h adiantada, P-7 — com uma escrita pelo Windows.
//!
//! Ali a varredura por texto nao serve: o tipo **precisa** estar no arquivo. O
//! que guarda a propriedade e um teste de comportamento em `src/blkdev.rs` —
//! `a_precedencia_e_por_fonte_e_nunca_pela_data` —, que põe uma sondagem de
//! 2020 contra uma imagem de hoje e cobra que a sondagem ganhe.

use std::path::{Path, PathBuf};

fn fonte(caminho: &str) -> String {
    let alvo = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(caminho);
    std::fs::read_to_string(&alvo)
        .unwrap_or_else(|erro| panic!("nao consegui lê {}: {erro}", alvo.display()))
}

fn fontes(diretorio: &Path, encontrados: &mut Vec<PathBuf>) {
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

/// O codigo do arquivo sem os seus modulos de teste: o mesmo corte de
/// `tests/b10_nada_e_apagado.rs`, que explica o desenho e testa os casos.
///
/// Um teste que constroi um momento a partir de um relogio parado nao e o que
/// S-6 governa. Ate 10/12/2026 o corte era no primeiro `#[cfg(test)]`, e o
/// que viesse depois de um atributo desses numa funcao escapava (WPC-704).
fn sem_os_testes(conteudo: &str) -> String {
    let linhas: Vec<&str> = conteudo.lines().collect();
    let mut producao = Vec::new();
    let mut i = 0;

    while i < linhas.len() {
        if linhas[i] == "#[cfg(test)]" {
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
                            "o modulo de testes da linha {} nao fecha com um `}}` na coluna zero",
                            item + 1
                        )
                    });
                i = fim + 1;
                continue;
            }
            if e_modulo {
                i = item + 1;
                continue;
            }
        }
        producao.push(linhas[i]);
        i += 1;
    }

    producao.join("\n")
}

/// Os `derive` que estao logo acima de uma declaracao.
fn derives_de(fonte: &str, declaracao: &str) -> String {
    let posicao = fonte
        .find(declaracao)
        .unwrap_or_else(|| panic!("`{declaracao}` nao existe mais: este teste ficou para tras"));

    // Trinta caracteres a mais que o maior `derive` deste repositorio, o que
    // basta para pegar o bloco inteiro sem alcancar a declaracao anterior.
    let inicio = posicao.saturating_sub(120);
    fonte[inicio..posicao].to_string()
}

/// Os cabecalhos de `impl` de um fonte — do `impl` ate o `{` —, com o espaco
/// normalizado, para que um cabecalho quebrado em duas linhas pelo `rustfmt`
/// nao escape.
fn cabecalhos_de_impl(fonte: &str) -> Vec<String> {
    let texto = fonte.split_whitespace().collect::<Vec<_>>().join(" ");
    let identificador = |caractere: char| caractere.is_alphanumeric() || caractere == '_';

    texto
        .match_indices("impl")
        .filter(|&(posicao, _)| {
            let antes = texto[..posicao].chars().next_back();
            let depois = texto[posicao + "impl".len()..].chars().next();
            !antes.is_some_and(identificador) && matches!(depois, Some(' ' | '<'))
        })
        .map(|(posicao, _)| {
            let resto = &texto[posicao..];
            let fim = resto.find(['{', ';']).unwrap_or(resto.len());
            resto[..fim].trim().to_string()
        })
        .collect()
}

/// Se o cabecalho da ao momento do armar uma ordem — ou uma subtracao, que e
/// a mesma comparacao com outro nome.
fn ordena_o_momento(cabecalho: &str) -> bool {
    let Some((traco, alvo)) = cabecalho.split_once(" for ") else {
        return false;
    };
    let palavras = |texto: &str| -> Vec<String> {
        texto
            .split(|caractere: char| !(caractere.is_alphanumeric() || caractere == '_'))
            .filter(|palavra| !palavra.is_empty())
            .map(str::to_string)
            .collect()
    };
    let do_traco = palavras(traco);
    let ordena = do_traco
        .iter()
        .any(|palavra| ["PartialOrd", "Ord", "Sub"].contains(&palavra.as_str()));
    // Dos dois lados: `impl PartialOrd<MomentoDoArmar> for String` faz o
    // `texto < momento` compilar tanto quanto o contrario.
    let do_momento = do_traco
        .iter()
        .chain(palavras(alvo).iter())
        .any(|palavra| palavra == "MomentoDoArmar");
    ordena && do_momento
}

/// O tempo em forma de codigo: os tipos, o relogio e o momento do armar.
///
/// So formas de codigo — `.agora()`, e nao "agora"; `.armado_em`, e nao
/// `armado_em` —, porque os modulos que julgam explicam em portugues por que
/// nao olham a hora, e `src/desfecho.rs` cita o campo num `///` justamente
/// para dizer que nao o alcanca.
fn marcas_do_tempo() -> [&'static str; 12] {
    [
        "chrono",
        "DateTime",
        "SystemTime",
        "Instant",
        "Local",
        // O relogio do Windows, pela porta (`contexto.relogio.agora()`) e pelo
        // construtor do momento (`MomentoDoArmar::agora`).
        "Relogio",
        ".relogio",
        ".agora()",
        "::agora(",
        // A data de um arquivo pelo `std`, sem passar pela porta.
        ".modified(",
        // O momento do armar: texto ISO, que se ordena como string.
        "MomentoDoArmar",
        ".armado_em",
    ]
}

/// Se cada `modificado_em` da linha so entra como argumento de `dia_e_mes`.
fn a_data_so_vira_texto(linha: &str) -> bool {
    const CAMPO: &str = "modificado_em";
    linha.match_indices(CAMPO).all(|(posicao, _)| {
        let caminho = linha[..posicao].trim_end_matches(|caractere: char| {
            caractere.is_alphanumeric() || "_.".contains(caractere)
        });
        caminho.ends_with("dia_e_mes(") && linha[posicao + CAMPO.len()..].starts_with(')')
    })
}

#[test]
fn o_momento_do_armar_nao_pode_ser_ordenado() {
    // Derivar `Ord` aqui e uma linha, e depois dela `armado_em < outra_coisa`
    // compila. Com `PartialEq` nao ha problema — comparar dois momentos
    // escritos pelo **mesmo** relogio nao e o que S-6 proibe, e o teste de ida
    // e volta do `estado.json` precisa disso.
    let fonte = sem_os_testes(&fonte("src/estado.rs"));
    let derives = derives_de(&fonte, "pub struct MomentoDoArmar");

    for proibido in ["PartialOrd", "Ord"] {
        assert!(
            !derives.contains(proibido),
            "`MomentoDoArmar` deriva `{proibido}`, e ai `armado_em < qualquer coisa` compila. \
             S-6 proibe que o tempo decida (§4.3, ADR-0001). O bloco encontrado foi:\n{derives}"
        );
    }
}

#[test]
fn ninguem_escreve_a_mao_a_ordem_do_momento_do_armar() {
    // O `impl` pode morar em qualquer modulo do crate, e nao so em
    // `src/estado.rs`: a varredura e de `src/` inteiro, testes inclusive.
    let mut arquivos = Vec::new();
    fontes(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut arquivos,
    );
    assert!(!arquivos.is_empty(), "a varredura precisa achar fontes");

    let mut violacoes = Vec::new();
    for arquivo in &arquivos {
        let conteudo = std::fs::read_to_string(arquivo).expect("fonte legivel");
        for cabecalho in cabecalhos_de_impl(&conteudo) {
            if ordena_o_momento(&cabecalho) {
                violacoes.push(format!("{}: {cabecalho}", arquivo.display()));
            }
        }
    }

    assert!(
        violacoes.is_empty(),
        "o momento do armar ganhou ordem escrita a mao, e ai `armado_em < qualquer coisa` \
         compila. S-6 proibe que o tempo decida (§4.3, ADR-0001):\n{}",
        violacoes.join("\n")
    );
}

#[test]
fn nada_no_estado_devolve_um_tempo_comparavel() {
    // O tipo guarda texto justamente para que nao haja saida. Um acessor
    // devolvendo `DateTime` desfaria a defesa inteira sem que nenhum `derive`
    // mudasse — e e assim que uma protecao morre: por conveniencia.
    let fonte = sem_os_testes(&fonte("src/estado.rs"));

    for assinatura in [
        "-> DateTime",
        "-> chrono::",
        "-> SystemTime",
        "-> Option<DateTime",
    ] {
        assert!(
            !fonte.contains(assinatura),
            "`src/estado.rs` tem uma funcao `{assinatura}`: o momento do armar voltou a ser \
             comparavel, e S-6 depende de ele nao ser"
        );
    }
}

#[test]
fn o_modulo_que_julga_o_desfecho_nao_alcanca_o_tempo() {
    // A garantia forte. `desfecho.rs` decide se um `arca-fim.txt` pertence ao
    // job pendente, e os outros dois modulos que julgam lhe perguntam isso. Ele
    // nao importa `chrono`, nao lê `modificado_em` nem para mostrar, e nao
    // conhece `SystemTime`: o que liga um job ao seu desfecho e o selo, e nao
    // ha alternativa a mao.
    let fonte = sem_os_testes(&fonte("src/desfecho.rs"));

    for marca in marcas_do_tempo().into_iter().chain(["modificado_em"]) {
        assert!(
            !fonte.contains(marca),
            "`src/desfecho.rs` menciona `{marca}`. Quem julga a quem um desfecho pertence nao \
             pode alcancar o tempo: o Clonezilla roda 3 h adiantado, de forma permanente (P-7), \
             e uma trava construida sobre datas ja reprovou um backup perfeito"
        );
    }

    // E o selo tem de estar la, senao este teste passaria num arquivo vazio.
    assert!(
        fonte.contains("Selo"),
        "`src/desfecho.rs` deixou de falar em selo: e ele que faz o julgamento (C-11)"
    );
}

#[test]
fn quem_colhe_o_desfecho_nao_alcanca_o_tempo() {
    // Os dois perguntam ao `desfecho.rs` a quem o `arca-fim.txt` pertence, mas
    // o que fazem com a resposta e julgamento tambem: encerrar o job, escolher
    // a pasta e a sondagem que sao dele, dizer o codigo de saida.
    //
    // E os dois montam a tela, que mostra a data da pasta ao lado do nome. A
    // linha passa no formatador: a data so entra nestes arquivos como
    // argumento de `formato::dia_e_mes`, que a devolve como texto para a tela
    // — `05/12`, sem ano e com o dia na frente, que nao se ordena nem como data
    // nem como string. Qualquer outro uso de `modificado_em` — uma comparacao,
    // um `.map`, um `let`, um padrao que o desmonte — e a data chegando a uma
    // decisao. Separar por funcao (o `montar` pode, o `executar` nao) seria
    // mais fino e mais fragil: uma funcao nova que julgasse ficaria fora da
    // lista ate alguem lembrar dela.
    for caminho in ["src/colheita.rs", "src/comandos/resultado.rs"] {
        let fonte = sem_os_testes(&fonte(caminho));

        for marca in marcas_do_tempo() {
            assert!(
                !fonte.contains(marca),
                "`{caminho}` menciona `{marca}`. Quem colhe um desfecho nao pode alcancar o \
                 tempo: o Clonezilla roda 3 h adiantado, de forma permanente (P-7)"
            );
        }

        for (numero, linha) in fonte.lines().enumerate() {
            assert!(
                a_data_so_vira_texto(linha),
                "`{caminho}`, linha {} de producao: `modificado_em` fora de `dia_e_mes`. A data \
                 de uma pasta so entra aqui para virar texto de tela (P-7, S-6):\n{}",
                numero + 1,
                linha.trim()
            );
        }

        // E a pergunta ao selo tem de estar la, senao este teste passaria
        // num arquivo que deixou de julgar.
        assert!(
            fonte.contains("desfecho::encontrar("),
            "`{caminho}` deixou de perguntar ao `desfecho.rs`: quem julga agora, e como?"
        );
    }
}

#[test]
fn o_formatador_da_data_devolve_texto() {
    // A linha de `quem_colhe_o_desfecho_nao_alcanca_o_tempo` passa no
    // `dia_e_mes` porque ele devolve texto de tela. Se um dia devolver outra
    // coisa, a porta que aquela varredura deixa aberta passa a dar no tempo.
    let fonte = fonte("src/formato.rs");
    let assinatura = fonte
        .lines()
        .find(|linha| linha.contains("fn dia_e_mes("))
        .expect("`dia_e_mes` saiu de `src/formato.rs`: este teste ficou para tras");

    assert!(
        assinatura.contains("-> String"),
        "`dia_e_mes` deixou de devolver `String`: {assinatura}"
    );
}

#[test]
fn a_varredura_de_impl_pega_a_ordem_escrita_a_mao() {
    // Uma varredura que nunca dispara passa em silencio.
    for fonte in [
        "impl PartialOrd for MomentoDoArmar {\n    fn partial_cmp(&self, outro: &Self)",
        "impl std::cmp::Ord for crate::estado::MomentoDoArmar {",
        "impl<'a> PartialOrd<&'a str> for MomentoDoArmar {",
        "impl PartialOrd<MomentoDoArmar> for String {",
        "impl std::ops::Sub for MomentoDoArmar {",
        // Quebrado em duas linhas.
        "impl PartialOrd\n    for MomentoDoArmar\n{",
    ] {
        assert!(
            cabecalhos_de_impl(fonte)
                .iter()
                .any(|cabecalho| ordena_o_momento(cabecalho)),
            "a varredura deixou passar: {fonte}"
        );
    }

    for fonte in [
        "impl fmt::Display for MomentoDoArmar {",
        "impl PartialOrd for Tamanho {",
        "pub struct MomentoDoArmar(String);\n\nimpl MomentoDoArmar {",
        "/// A implementacao de `Ord` para o `MomentoDoArmar` nao existe de proposito.",
    ] {
        assert!(
            !cabecalhos_de_impl(fonte)
                .iter()
                .any(|cabecalho| ordena_o_momento(cabecalho)),
            "a varredura acusou o que nao ordena: {fonte}"
        );
    }
}

#[test]
fn a_data_so_entra_para_virar_texto() {
    // As tres formas de hoje, em `resultado.rs`, `list.rs` e `verify.rs`.
    for linha in [
        "            dia_e_mes(pasta.modificado_em),",
        "        formato::dia_e_mes(pasta.modificado_em),",
        "    format!(\"{} · {}\", pasta.nome, dia_e_mes(pasta.modificado_em))",
    ] {
        assert!(
            a_data_so_vira_texto(linha),
            "acusou a data na tela: {linha}"
        );
    }

    for linha in [
        "    if pasta.modificado_em > Some(quando_armou) {",
        "    let quando = pasta.modificado_em;",
        "        .max_by_key(|pasta| pasta.modificado_em)",
        "    dia_e_mes(pasta.modificado_em.max(outra.modificado_em))",
        "        Pasta { modificado_em, .. } => {",
    ] {
        assert!(
            !a_data_so_vira_texto(linha),
            "deixou passar a data numa decisao: {linha}"
        );
    }
}

#[test]
fn o_corte_tira_o_modulo_de_testes_e_so_ele() {
    let producao = sem_os_testes(
        "\
impl Nome {
    #[cfg(test)]
    pub fn sem_julgar_para_teste(bruto: &str) -> Nome {
        Nome(bruto.to_string())
    }
}

fn depois_do_atributo_na_funcao() {}

#[cfg(test)]
mod testes {
    use crate::duplos::RelogioParado;
}

fn depois_dos_testes() {}
",
    );

    assert!(
        producao.contains("depois_do_atributo_na_funcao"),
        "{producao}"
    );
    assert!(producao.contains("depois_dos_testes"), "{producao}");
    assert!(!producao.contains("RelogioParado"), "{producao}");
}

#[test]
fn o_teste_aponta_para_arquivos_que_existem() {
    // Uma varredura que nao acha o alvo passa em silencio, que e a pior forma
    // de um teste de arquitetura falhar.
    for caminho in [
        "src/estado.rs",
        "src/desfecho.rs",
        "src/colheita.rs",
        "src/comandos/resultado.rs",
        "src/formato.rs",
    ] {
        assert!(
            Path::new(env!("CARGO_MANIFEST_DIR")).join(caminho).exists(),
            "{caminho} nao existe: este teste esta guardando um arquivo que saiu do lugar"
        );
    }
}
