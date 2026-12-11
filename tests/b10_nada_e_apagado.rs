//! B-10 como propriedade verificavel da arquitetura.
//!
//! "Nunca apagar nada" nao e uma promessa guardada num comentario: e uma
//! propriedade do codigo, e este teste a cobra a cada build.
//!
//! O ARCA lê o dispositivo e escreve receita, estado e log. Nunca remove uma
//! imagem, nunca remove um residuo, nunca remove um `arca-fim.txt` — nem
//! quando parece obvio que aquilo e lixo. Um residuo se apaga a mao, depois
//! de olhar, porque so quem olhou sabe se aqueles 36 GB sao rastro de um
//! backup interrompido ou a unica copia que sobrou de alguma coisa.
//!
//! # Apagar, e escrever por cima
//!
//! Ate 10/12/2026 a varredura so procurava exclusao, e so pelos nomes do Rust
//! e do Win32 (WPC-704). Escrever por cima nao aparecia: um `fs::rename` sobre
//! um arquivo que existe leva o que estava la, e a rotacao do `arca.log` faz
//! exatamente isso com a geracao anterior. Um `Remove-Item` num script do
//! PowerShell embutido tambem nao, porque nenhuma marca era de PowerShell.
//!
//! Substituir nao e apagar — e a distincao que o ADR-0008 fez para o
//! `estado.json` colhido, e que `src/portas/arquivos.rs` estende ao `copiar` e
//! ao `renomear`. Mas so e verdade para o que se substitui, e quem diz o que se
//! substitui e cada lugar que chama. Por isso a varredura acha **todo** lugar
//! que apaga ou escreve por cima, e os aceitos estao listados em
//! [`sancoes`], um a um, com o porque: um lugar novo reprova o build ate
//! ganhar a sua linha, e a linha aparece no diff.
//!
//! # O que fica de fora, e por que
//!
//! - **Os chamadores de `escrever_atomico`.** O contrato da porta e trocar um
//!   arquivo pela versao seguinte dele mesmo — receita, estado, nome do
//!   computador —, e e o que o ARCA escreve; listar cada um seria listar cada
//!   gravacao.
//! - **O que a receita roda no Clonezilla** (`wipefs`, o `arca-fim.txt`
//!   truncado no inicio de cada receita). Aquilo e Linux, do outro lado do
//!   reinicio, e o PRD ja diz o que o `wipefs` muda em S-1 e em B-10, na
//!   nota logo depois de LP-4.
//! - **Os apelidos do PowerShell** (`rm`, `del`, `ri`). Duas letras casariam
//!   com metade do portugues, e os scripts deste repositorio escrevem o
//!   cmdlet por extenso.

use std::path::{Path, PathBuf};

/// Uma forma de apagar ou de escrever por cima, como a varredura a procura.
struct Marca {
    /// Como [`sancoes`] se refere a ela.
    chave: &'static str,
    /// O texto procurado, em minusculas. O PowerShell nao distingue caixa, e
    /// o Rust, que distingue, nao tem duas grafias de nenhuma destas.
    texto: String,
}

/// As formas pelas quais uma exclusao ou uma substituicao entraria no codigo.
/// Montadas em pedacos para que a varredura nao encontre a si mesma.
fn marcas() -> Vec<Marca> {
    let marca = |chave, pedacos: &[&str]| Marca {
        chave,
        texto: pedacos.concat().to_lowercase(),
    };
    vec![
        // Apagar: as quatro de sempre, pelo Rust e pelo Win32.
        marca("apagar arquivo", &["remove_", "file"]),
        marca("apagar pasta", &["remove_", "dir"]),
        marca("apagar arquivo pelo Win32", &["Delete", "File"]),
        marca("apagar pasta pelo Win32", &["Remove", "Directory"]),
        // Apagar, de dentro de um script do PowerShell.
        marca("apagar pelo PowerShell", &["Remove", "-Item"]),
        marca("apagar pelo .NET", &["]::", "Delete("]),
        // Escrever por cima: renomear, copiar e truncar.
        marca("renomear", &["re", "name"]),
        marca("copiar", &["fs::", "copy"]),
        marca("mover pelo Win32", &["Move", "File"]),
        marca("copiar pelo Win32", &["Copy", "File"]),
        marca("substituir pelo Win32", &["Replace", "File"]),
        marca("criar truncando", &["File::", "create"]),
        marca("gravar truncando", &["fs::", "write"]),
        marca("abrir truncando", &["truncate", "(true)"]),
        marca("copiar pelo PowerShell", &["Copy", "-Item"]),
        marca("mover pelo PowerShell", &["Move", "-Item"]),
        marca("gravar pelo PowerShell", &["Set", "-Content"]),
        marca("redirecionar pelo PowerShell", &["Out", "-File"]),
        // Escrever por cima pela porta: o adaptador e um so, e quem decide o
        // que se substitui e quem chama.
        marca("renomear pela porta", &[".renomear", "("]),
        marca("copiar pela porta", &[".copiar", "("]),
        // Apagar o disco inteiro.
        marca("limpar o disco", &["Clear", "-Disk"]),
        marca("remover particao", &["Remove", "-Partition"]),
        marca("formatar", &["Format", "-Volume"]),
    ]
}

/// Ate onde uma sancao alcanca.
enum Alcance {
    /// Uma linha, e exatamente uma: a que contem este trecho, com `{}` no
    /// lugar da marca. Uma segunda linha igual no mesmo arquivo reprova — ela
    /// pode ser a mesma chamada sobre outra coisa.
    Linha(&'static str),
    /// O arquivo inteiro: a marca e o oficio dele, e nenhum outro a alcanca.
    Arquivo,
}

struct Sancao {
    arquivo: &'static str,
    marca: &'static str,
    alcance: Alcance,
    porque: &'static str,
}

/// Todo lugar de `src/` que apaga ou escreve por cima, e por que pode.
fn sancoes() -> Vec<Sancao> {
    use Alcance::{Arquivo, Linha};
    const ESCRITA: &str = "src/adaptadores/arquivos_do_sistema.rs";
    const PREPARE: &str = "src/comandos/prepare.rs";
    const PARTICIONADOR: &str = "src/adaptadores/windows/particionador.rs";
    const DUPLOS: &str = "src/duplos.rs";

    vec![
        // Ate 10/12/2026 a excecao era "qualquer linha que diga `temporario`",
        // e um `// nao e temporario` no fim de qualquer exclusao a liberava.
        Sancao {
            arquivo: ESCRITA,
            marca: "apagar arquivo",
            alcance: Linha("fs::{}(&temporario)"),
            porque: "a unica exclusao do ARCA: o temporario da propria escrita atomica, depois \
                     que a renomeacao falhou. Ele foi criado ali, nao existia antes e nao \
                     interessa a ninguem",
        },
        Sancao {
            arquivo: ESCRITA,
            marca: "criar truncando",
            alcance: Linha("fs::{}(&temporario)"),
            porque: "o temporario da escrita atomica, vizinho do destino. Se um desligamento \
                     deixou um, ele e o rascunho de uma escrita que nao terminou",
        },
        Sancao {
            arquivo: ESCRITA,
            marca: "renomear",
            alcance: Linha("fs::{}(&temporario, caminho)"),
            porque: "a escrita atomica: o temporario toma o lugar da versao anterior do mesmo \
                     arquivo, e substituir nao e apagar (ADR-0008)",
        },
        Sancao {
            arquivo: ESCRITA,
            marca: "renomear",
            alcance: Linha("fs::{}(origem, destino)"),
            porque: "`Arquivos::renomear`, o adaptador: o que ele substitui e decidido por \
                     quem chama, e cada chamador esta nesta lista",
        },
        Sancao {
            arquivo: ESCRITA,
            marca: "copiar",
            alcance: Linha("{}(origem, destino)"),
            porque: "`Arquivos::copiar`, o adaptador: o que ele substitui e decidido por quem \
                     chama, e cada chamador esta nesta lista",
        },
        Sancao {
            arquivo: "src/registro.rs",
            marca: "renomear",
            alcance: Linha("fs::{}(&self.caminho, anterior)"),
            porque: "a rotacao do `arca.log` a 1 MB, que o README lista entre os arquivos do \
                     `C:`: a geracao corrente vira `arca.log.anterior`, por cima da que havia. \
                     O registro e descartavel — quem julga e o `estado.json` —, e duas \
                     geracoes bastam para o ultimo problema",
        },
        Sancao {
            arquivo: PREPARE,
            marca: "renomear pela porta",
            alcance: Linha("{}&parcial, &pacote::guardado_em(pasta))"),
            porque: "o `.parcial` que passou no SHA256 vira o pacote guardado (PR-7, WPC-134). \
                     O unico destino substituido e um pacote guardado que nao bateu com o \
                     SHA256, e um arquivo que nao bate nao e o pacote",
        },
        Sancao {
            arquivo: PREPARE,
            marca: "copiar pela porta",
            alcance: Linha("{}iso, &parcial)"),
            porque: "o `--iso` que passou no SHA256 vai para o `.parcial` da pasta do ARCA no \
                     PC, por cima de um download pela metade (PR-2, ADR-0029)",
        },
        Sancao {
            arquivo: PREPARE,
            marca: "copiar pela porta",
            alcance: Linha("{}local, &copia)"),
            porque: "a copia do pacote no `ARCAVAULT` (PR-3), num disco que o proprio \
                     `arca prepare` acabou de particionar: nao havia nada ali",
        },
        Sancao {
            arquivo: PREPARE,
            marca: "copiar pela porta",
            alcance: Linha("{}&eu, &destino)"),
            porque: "o binario do ARCA no `ARCABOOT`, no mesmo disco recem-particionado",
        },
        Sancao {
            arquivo: DUPLOS,
            marca: "copiar pela porta",
            alcance: Linha("self.dentro{}origem, destino)"),
            porque: "o `ArquivosQueRecusam` passa adiante ao `ArquivosEmMemoria`, que guarda \
                     os arquivos num mapa: nao ha disco",
        },
        Sancao {
            arquivo: DUPLOS,
            marca: "renomear pela porta",
            alcance: Linha("self.dentro{}origem, destino)"),
            porque: "o `ArquivosQueRecusam` passa adiante ao `ArquivosEmMemoria`, que guarda \
                     os arquivos num mapa: nao ha disco",
        },
        // Os tres por arquivo, e nao por linha: as mensagens do particionador
        // citam os cmdlets para dizer o que o script faz, e o que importa aqui
        // e que nenhum outro arquivo os alcance.
        Sancao {
            arquivo: PARTICIONADOR,
            marca: "limpar o disco",
            alcance: Arquivo,
            porque: PREPARAR,
        },
        Sancao {
            arquivo: PARTICIONADOR,
            marca: "remover particao",
            alcance: Arquivo,
            porque: PREPARAR,
        },
        Sancao {
            arquivo: PARTICIONADOR,
            marca: "formatar",
            alcance: Arquivo,
            porque: PREPARAR,
        },
    ]
}

const PREPARAR: &str = "preparar comeca apagando a tabela de particao (GLOSSARY.md, Preparar; \
                        PR-5): a unica operacao do ARCA que destroi dados sem reiniciar, que so \
                        escreve depois do plano impresso e da confirmacao digitada (PR-4, S-2), \
                        e que mora atras da porta `Particionador`";

/// Uma linha de producao em que a varredura achou uma marca.
#[derive(Debug)]
struct Achado {
    arquivo: String,
    numero: usize,
    linha: String,
    marca: &'static str,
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
fn linhas_de_producao(conteudo: &str) -> Vec<(usize, &str)> {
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

/// Onde, num arquivo, a varredura acha uma marca.
///
/// Comentario fica de fora, e e a unica coisa que fica: uma linha que comeca
/// com `//` nao roda, e o comentario que explica uma substituicao aceita
/// nomeia a primitiva que ela usa — `arquivos_do_sistema.rs` faz isso tres
/// vezes. Cobrar sancao da explicacao seria cobrar o porque de quem ja o
/// escreveu. (S-1 conta mencao, e tem razao: la o nome escrito ja e o
/// caminho.)
fn achados(arquivo: &str, conteudo: &str, marcas: &[Marca]) -> Vec<Achado> {
    let mut achados = Vec::new();
    for (numero, linha) in linhas_de_producao(conteudo) {
        if linha.trim_start().starts_with("//") {
            continue;
        }
        let minuscula = linha.to_lowercase();
        for marca in marcas {
            if minuscula.contains(&marca.texto) {
                achados.push(Achado {
                    arquivo: arquivo.to_string(),
                    numero,
                    linha: linha.trim().to_string(),
                    marca: marca.chave,
                });
            }
        }
    }
    achados
}

/// Se a sancao cobre o achado.
fn cobre(sancao: &Sancao, achado: &Achado, marcas: &[Marca]) -> bool {
    if sancao.arquivo != achado.arquivo || sancao.marca != achado.marca {
        return false;
    }
    match sancao.alcance {
        Alcance::Arquivo => true,
        Alcance::Linha(trecho) => {
            let marca = marcas
                .iter()
                .find(|marca| marca.chave == sancao.marca)
                .unwrap_or_else(|| {
                    panic!("a sancao cita uma marca que nao existe: {}", sancao.marca)
                });
            achado
                .linha
                .to_lowercase()
                .contains(&trecho.to_lowercase().replace("{}", &marca.texto))
        }
    }
}

/// O que reprova: achado sem sancao, e sancao que nao cobre o que diz cobrir.
fn violacoes(achados: &[Achado], sancoes: &[Sancao], marcas: &[Marca]) -> Vec<String> {
    let mut violacoes = Vec::new();

    for achado in achados {
        if !sancoes.iter().any(|sancao| cobre(sancao, achado, marcas)) {
            violacoes.push(format!(
                "{}:{}: {} — {}, sem sancao",
                achado.arquivo, achado.numero, achado.linha, achado.marca
            ));
        }
    }

    // Uma sancao que nao cobre mais nada sai da lista: deixada la, ela
    // aceitaria em silencio o proximo que escrevesse a mesma linha.
    for sancao in sancoes {
        let cobertos: Vec<&Achado> = achados
            .iter()
            .filter(|achado| cobre(sancao, achado, marcas))
            .collect();
        let certo = match sancao.alcance {
            Alcance::Linha(_) => cobertos.len() == 1,
            Alcance::Arquivo => !cobertos.is_empty(),
        };
        if !certo {
            violacoes.push(format!(
                "a sancao de {} para `{}` ({}) cobre {} linha(s): {:?}",
                sancao.arquivo,
                sancao.marca,
                sancao.porque,
                cobertos.len(),
                cobertos
                    .iter()
                    .map(|achado| achado.numero)
                    .collect::<Vec<_>>()
            ));
        }
    }

    violacoes
}

#[test]
fn nada_no_codigo_apaga_nem_escreve_por_cima_sem_porque() {
    let manifesto = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut arquivos = Vec::new();
    fontes(&manifesto.join("src"), &mut arquivos);

    assert!(!arquivos.is_empty(), "a varredura precisa achar fontes");

    let marcas = marcas();
    let mut todos = Vec::new();

    for arquivo in &arquivos {
        let conteudo = std::fs::read_to_string(arquivo).expect("fonte legivel");
        let relativo = arquivo
            .strip_prefix(manifesto)
            .expect("fonte dentro do repositorio")
            .to_string_lossy()
            .replace('\\', "/");
        todos.extend(achados(&relativo, &conteudo, &marcas));
    }

    let violacoes = violacoes(&todos, &sancoes(), &marcas);
    assert!(
        violacoes.is_empty(),
        "B-10 violado — o ARCA nunca apaga nada, e o que ele substitui tem porque escrito \
         em `sancoes()`:\n{}",
        violacoes.join("\n")
    );
}

#[test]
fn a_porta_do_sistema_de_arquivos_nao_oferece_exclusao() {
    // O dominio so fala com a porta. Sem metodo de exclusao no contrato,
    // nenhum comando consegue apagar nada nem por engano — e acrescentar um
    // seria uma mudanca visivel, discutida, e nao um `remove` perdido no meio
    // de uma funcao.
    let porta = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/portas/arquivos.rs");
    let conteudo = std::fs::read_to_string(&porta).expect("a porta existe");

    for verbo in ["apagar", "remover", "excluir", "delete", "descartar"] {
        let assinatura = format!("fn {verbo}");
        assert!(
            !conteudo.contains(&assinatura),
            "a porta declara `{assinatura}`, e B-10 diz que o ARCA nunca apaga nada"
        );
    }
}

/// Uma linha de Rust ou de script com `{chave}` no lugar de cada marca, para
/// que as amostras abaixo nunca casem com este arquivo. A marca entra em
/// minusculas, como [`marcas`] a guarda; `{apagar pelo PowerShell, com caixa}`
/// e a unica que entra como o PowerShell a escreve.
fn amostra(modelo: &str) -> String {
    let mut linha = modelo.replace(
        "{apagar pelo PowerShell, com caixa}",
        &("Remove".to_string() + "-Item"),
    );
    for marca in marcas() {
        linha = linha.replace(&format!("{{{}}}", marca.chave), &marca.texto);
    }
    linha
}

/// As linhas de uma amostra que nenhuma sancao cobre.
fn sem_sancao(arquivo: &str, conteudo: &str) -> Vec<usize> {
    let marcas = marcas();
    let sancoes = sancoes();
    achados(arquivo, conteudo, &marcas)
        .iter()
        .filter(|achado| !sancoes.iter().any(|sancao| cobre(sancao, achado, &marcas)))
        .map(|achado| achado.numero)
        .collect()
}

#[test]
fn a_excecao_do_temporario_e_aquela_linha_e_mais_nenhuma() {
    // Uma varredura que nunca dispara passa em silencio, e uma excecao larga
    // demais tambem: estas sao as linhas que a regra de antes deixava passar.
    let escrita = "src/adaptadores/arquivos_do_sistema.rs";
    let a_de_verdade = amostra("                let _ = fs::{apagar arquivo}(&temporario);");

    // No lugar dela, ela passa.
    assert_eq!(sem_sancao(escrita, &a_de_verdade), Vec::<usize>::new());

    // A mesma linha, em outro arquivo.
    assert_eq!(sem_sancao("src/comandos/backup.rs", &a_de_verdade), [1]);

    // Outra exclusao no arquivo certo, com a palavra que bastava.
    let com_a_palavra = amostra("    fs::{apagar arquivo}(&imagem)?; // o temporario ja foi");
    assert_eq!(
        sem_sancao(escrita, &format!("{a_de_verdade}\n{com_a_palavra}")),
        [2]
    );

    // A linha de verdade, duas vezes: cada uma passaria sozinha, e a sancao
    // reprova por cobrir duas.
    let marcas = marcas();
    let duas = format!("{a_de_verdade}\n{a_de_verdade}");
    let violacoes = violacoes(&achados(escrita, &duas, &marcas), &sancoes(), &marcas);
    assert!(
        violacoes
            .iter()
            .any(|violacao| violacao.contains("`apagar arquivo`") && violacao.contains("cobre 2")),
        "{violacoes:#?}"
    );
}

#[test]
fn a_varredura_ve_substituicao_e_powershell() {
    let marcas = marcas();
    for modelo in [
        // A rotacao do `arca.log`, em outro lugar.
        "        let _ = fs::{renomear}(&self.caminho, anterior);",
        // Um `Remove-Item` num script, nas duas caixas, e o do .NET.
        "{apagar pelo PowerShell, com caixa} -LiteralPath $pasta -Recurse -Force",
        "    {apagar pelo PowerShell} $alvo",
        "[System.IO.File{apagar pelo .NET}$alvo)",
        "Get-Content $a | {redirecionar pelo PowerShell} $b",
        // Truncar e escrever por cima.
        "    std::{gravar truncando}(&caminho, \"\")?;",
        "    let arquivo = std::fs::{criar truncando}(&caminho)?;",
        // A porta, chamada de um comando que nao esta na lista.
        "    contexto.arquivos{copiar pela porta}&origem, &destino)?;",
    ] {
        // Nao `== [1]`: o `Remove-Item` contem o `Move-Item`, e a linha sai
        // duas vezes. Acusar duas vezes o que nao tem sancao nao custa nada.
        let linha = amostra(modelo);
        assert!(
            !sem_sancao("src/comandos/backup.rs", &linha).is_empty(),
            "a varredura deixou passar: {linha}"
        );
    }

    for modelo in [
        // As assinaturas da porta, que nao chamam nada.
        "    fn copiar(&self, origem: &Path, destino: &Path) -> Resultado<()>;",
        "    fn renomear(&self, origem: &Path, destino: &Path) -> Resultado<()>;",
        "fn copiar_do_bootmgr(ferramenta: &dyn Firmware) -> Resultado<String> {",
        // O que os scripts e o registro ja escrevem, e que nao apaga nada.
        "$p1 = New-Partition -DiskNumber $n -UseMaximumSize | Out-Null",
        "            let _ = arquivo.write_all(linha.as_bytes());",
        // Comentario nao roda.
        "        // `fs::{renomear}` usa `{mover pelo Win32}Ex` e substitui o destino",
    ] {
        let linha = amostra(modelo);
        let achados = achados("src/comandos/backup.rs", &linha, &marcas);
        assert!(
            achados.is_empty(),
            "a varredura acusou o que nao apaga: {linha} — {achados:?}"
        );
    }
}

#[test]
fn o_corte_tira_so_os_modulos_de_teste() {
    let arquivo = amostra(
        "\
impl Nome {
    #[cfg(test)]
    pub fn sem_julgar_para_teste(bruto: &str) -> Nome {
        Nome(bruto.to_string())
    }
}

fn depois_do_atributo_na_funcao() {
    fs::{apagar arquivo}(&imagem);
}

#[cfg(test)]
#[cfg(windows)]
mod testes {
    fn limpa() {
        fs::{apagar arquivo}(&pasta);
    }
}

#[cfg(test)]
mod outros;

fn depois_dos_testes() {
    fs::{apagar arquivo}(&residuo);
}

#[cfg(test)]
mod antes_da_primeira_pergunta {
    fn limpa_tambem() {
        fs::{apagar arquivo}(&pasta);
    }
}
",
    );

    // O `#[cfg(test)]` da funcao, como o de `src/nome.rs`, nao corta nada; o
    // que vem depois do modulo de testes volta a ser varrido.
    assert_eq!(
        sem_sancao("src/nome.rs", &arquivo),
        [9, 24],
        "o corte escondeu producao ou deixou teste para tras"
    );
}
