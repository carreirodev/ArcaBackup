//! A etapa E1 contra o dispositivo de verdade.
//!
//! Os duplos provam que a regra esta certa; este arquivo prova que ela
//! encontra o hardware. Sao coisas diferentes, e a E1 e a primeira etapa que
//! precisa das duas: um `ARCAVAULT` que o `GetVolumeInformationW` devolvesse
//! com um NUL grudado no fim passaria em todo teste com duplo e nao acharia
//! dispositivo nenhum.
//!
//! Nada aqui escreve no dispositivo — nem log (§ "Ainda nao" da E1). E nada
//! aqui precisa de elevacao: ler `E:\` e leitura de arquivo comum. Quem exige
//! privilegio administrativo e o `arca.exe`, pelo manifesto, e este binario de
//! teste nao o carrega.
//!
//! Sem o dispositivo conectado, os testes passam dizendo que pularam. O
//! criterio de aceite da E1 e a execucao do `arca list`, nao este arquivo.

#![cfg(windows)]

use arca::adaptadores::ArquivosDoSistema;
use arca::adaptadores::windows::sistema::SistemaDoWindows;
use arca::adaptadores::windows::volumes::VolumesDoWindows;
use arca::comandos::list;
use arca::computador::Donos;
use arca::dispositivo::{self, Dispositivo};
use arca::erro::Erro;
use arca::imagens::{self, Especie};
use arca::portas::Arquivos;
use arca::portas::Sistema;

/// O dispositivo, ou nada quando ele nao esta plugado.
fn dispositivo_conectado() -> Option<Dispositivo> {
    match dispositivo::encontrar(&VolumesDoWindows) {
        Ok(dispositivo) => Some(dispositivo),
        Err(Erro::DispositivoAusente) => {
            eprintln!("pulado: nenhum dispositivo ARCA conectado");
            None
        }
        Err(outro) => panic!("a descoberta falhou por outro motivo: {outro}"),
    }
}

#[test]
fn o_dispositivo_e_achado_pelo_rotulo_e_tem_caminho() {
    let Some(dispositivo) = dispositivo_conectado() else {
        return;
    };

    assert_eq!(
        dispositivo.vault.rotulo.as_deref(),
        Some(dispositivo::ARCAVAULT)
    );
    assert_eq!(dispositivo.vault.sistema_de_arquivos, "NTFS");
    assert!(dispositivo.vault.total_bytes > 0);

    let raiz = dispositivo.raiz_do_vault().expect("o vault tem letra");
    assert!(raiz.exists(), "{} nao existe", raiz.display());
}

#[test]
fn o_que_a_listagem_chama_de_imagem_tem_md5sums_de_verdade() {
    let Some(dispositivo) = dispositivo_conectado() else {
        return;
    };
    let raiz = dispositivo.raiz_do_vault().unwrap();
    let pastas = imagens::enumerar(&ArquivosDoSistema, &raiz).expect("o vault e legivel");

    // **Um `ARCAVAULT` vazio deixou de ser impossível na E10.** Este teste
    // nasceu na E1, quando todo dispositivo desta mesa tinha imagens porque
    // fora preparado à mão com elas dentro — e `o dispositivo tem imagens` era
    // uma afirmação sobre o mundo, não sobre o código.
    //
    // Desde que o `arca prepare` cria dispositivos, um recém-nascido é vazio
    // por construção: ele nem consegue fazer a primeira imagem, porque o nome
    // do disco no Linux sai do `blkdev.list` de dentro de uma imagem (§4.5) e o
    // primeiro backup é pelo menu do Clonezilla (§6.4).
    //
    // O teste sai cedo **dizendo isso**. Um teste de hardware que sai calado é
    // indistinguível de um que passou, e o que ele prova — que o `MD5SUMS`
    // separa imagem de resíduo (B-3) — continua provado assim que houver o que
    // enumerar.
    if pastas.is_empty() {
        eprintln!(
            "  (o {} em {} esta VAZIO — nada a enumerar.\n   \
             E um estado legitimo desde a E10, e nao uma falha: `arca prepare` cria\n   \
             dispositivos sem imagem. Este teste nao conferiu nada.)",
            arca::dispositivo::ARCAVAULT,
            raiz.display()
        );
        return;
    }

    for pasta in &pastas {
        let caminho = raiz.join(&pasta.nome);
        assert!(caminho.exists(), "{caminho:?} sumiu");

        let tem_md5sums = caminho.join("MD5SUMS").exists();
        match pasta.especie {
            // B-3: o `MD5SUMS` e o que separa imagem de residuo, e este e o
            // unico teste que confere isso contra o sistema de arquivos.
            Especie::Imagem { .. } => assert!(tem_md5sums, "{} sem MD5SUMS", pasta.nome),
            Especie::Residuo => assert!(!tem_md5sums, "{} tem MD5SUMS", pasta.nome),
        }

        assert!(
            pasta.tamanho_bytes > 0 || matches!(pasta.especie, Especie::Residuo),
            "{} e imagem e mediu zero byte",
            pasta.nome
        );
    }
}

#[test]
fn as_pastas_de_servico_do_dispositivo_ficam_fora_da_listagem() {
    let Some(dispositivo) = dispositivo_conectado() else {
        return;
    };
    let raiz = dispositivo.raiz_do_vault().unwrap();
    let pastas = imagens::enumerar(&ArquivosDoSistema, &raiz).unwrap();

    // `ARCA-LOGS` esta no §4 do PRD e existe neste dispositivo. Se ela
    // aparecesse como residuo, a listagem estaria oferecendo ao usuario que
    // apagasse os desfechos de todos os backups.
    for servico in ["ARCA-LOGS", "System Volume Information", "$RECYCLE.BIN"] {
        assert!(
            !pastas.iter().any(|pasta| pasta.nome == servico),
            "{servico} apareceu na listagem"
        );
    }
}

#[test]
fn a_saida_tem_a_forma_do_paragrafo_5_4() {
    // Sobre a listagem agrupada, a unica que o `arca list` mostra desde a
    // WPC-666. Ate a WPC-728 (13/12/2026) este teste usava a sem grupos, que
    // nenhuma tela mostrava mais e saiu. Cada linha e achada pelo nome, e nao
    // pela posicao: a ordem e a dos grupos, e entre eles ha titulos.
    let Some(dispositivo) = dispositivo_conectado() else {
        return;
    };
    let raiz = dispositivo.raiz_do_vault().unwrap();
    let pastas = imagens::enumerar(&ArquivosDoSistema, &raiz).unwrap();
    let do_windows = SistemaDoWindows.computador().expect("o WMI responde");
    let donos = Donos::ler(&ArquivosDoSistema, &raiz, &do_windows).unwrap();

    let nomes: Vec<String> = pastas.iter().map(|pasta| pasta.nome.clone()).collect();
    let saida = list::montar_por_computador(
        &donos.agrupar(pastas),
        dispositivo.vault.livre_bytes,
        list::Descricoes::Mostrar,
    );
    eprintln!("\n{saida}");

    let linhas: Vec<&str> = saida.lines().collect();
    assert_eq!(
        linhas.first().copied(),
        Some(if nomes.is_empty() {
            "Nenhuma imagem em ARCAVAULT."
        } else {
            "Imagens em ARCAVAULT:"
        })
    );

    // A linha da imagem comeca com dois espacos e o nome; as da descricao de
    // L-3, com seis, e nao sao o que este teste afirma.
    for nome in &nomes {
        let linha = linhas
            .iter()
            .find(|linha| linha.starts_with(&format!("  {nome} ")))
            .unwrap_or_else(|| panic!("`{nome}` sem linha:\n{saida}"));
        assert_eq!(
            linha.matches(" · ").count(),
            2,
            "faltou separador em: {linha}"
        );
    }

    assert_eq!(linhas.get(linhas.len() - 2).copied(), Some(""), "{saida}");
    assert!(
        linhas.last().is_some_and(|fim| fim.ends_with(" GB livres")),
        "o espaco livre tem de fechar a listagem"
    );
}

#[test]
fn a_listagem_agrupada_mostra_cada_pasta_uma_vez_e_o_espaco_no_fim() {
    // A tela do `arca list` desde a WPC-666, com o WMI e o dispositivo de
    // verdade. O teste acima cobre a forma de cada linha; este cobre que o
    // agrupamento nao esconde nem repete pasta nenhuma.
    let Some(dispositivo) = dispositivo_conectado() else {
        return;
    };
    let raiz = dispositivo.raiz_do_vault().unwrap();
    let pastas = imagens::enumerar(&ArquivosDoSistema, &raiz).unwrap();
    let do_windows = SistemaDoWindows.computador().expect("o WMI responde");
    let donos = Donos::ler(&ArquivosDoSistema, &raiz, &do_windows).unwrap();

    let nomes: Vec<String> = pastas.iter().map(|pasta| pasta.nome.clone()).collect();
    let saida = list::montar_por_computador(
        &donos.agrupar(pastas),
        dispositivo.vault.livre_bytes,
        list::Descricoes::Omitir,
    );
    eprintln!("\n{saida}");

    for nome in &nomes {
        let vezes = saida
            .lines()
            .filter(|linha| linha.starts_with(&format!("  {nome} ")))
            .count();
        assert_eq!(vezes, 1, "`{nome}` apareceu {vezes} vez(es):\n{saida}");
    }
    assert_eq!(saida.matches(" livres").count(), 1, "{saida}");
    assert!(saida.ends_with(" livres\n"), "{saida}");
}

#[test]
fn a_leitura_do_dispositivo_nao_deixa_rastro() {
    // A E1 so lê. Nada de `arca-*.tmp`, nada de pasta nova, nada de log no
    // dispositivo — o registro do lado Windows mora em `%LOCALAPPDATA%`.
    let Some(dispositivo) = dispositivo_conectado() else {
        return;
    };
    let raiz = dispositivo.raiz_do_vault().unwrap();

    let antes = ArquivosDoSistema.listar(&raiz).unwrap();
    let _ = imagens::enumerar(&ArquivosDoSistema, &raiz).unwrap();
    let depois = ArquivosDoSistema.listar(&raiz).unwrap();

    let nomes = |entradas: &[arca::portas::Entrada]| -> Vec<String> {
        entradas.iter().map(|entrada| entrada.nome()).collect()
    };
    assert_eq!(nomes(&antes), nomes(&depois));
}

#[test]
fn todo_info_dmi_do_dispositivo_diz_de_qual_computador_a_imagem_e() {
    // A restauracao recusa a imagem sem dono legivel (WPC-667), e por isso um
    // `Info-dmi.txt` que o Clonezilla gravou e o parser nao lê seria uma
    // imagem que nao restaura em lugar nenhum. E a imagem deste computador
    // lida como de outro seria recusada no proprio computador de onde saiu.
    //
    // A captura do repositorio e anonimizada (07/12/2026): ela prova a forma
    // do arquivo, e nao que o numero lido e o que o Windows responde. Essa
    // metade e daqui, contra o dispositivo conectado, e o numero nao e
    // impresso nem gravado em lugar nenhum.
    let Some(dispositivo) = dispositivo_conectado() else {
        return;
    };
    let raiz = dispositivo.raiz_do_vault().unwrap();
    let do_windows = SistemaDoWindows.computador().expect("o WMI responde");
    let desta_placa = do_windows.numero_da_placa.trim().to_ascii_lowercase();

    for pasta in imagens::enumerar(&ArquivosDoSistema, &raiz).unwrap() {
        let arquivo = raiz.join(&pasta.nome).join(imagens::INFO_DMI);
        if !arquivo.exists() {
            eprintln!("{}: sem {}", pasta.nome, imagens::INFO_DMI);
            continue;
        }

        let placa = pasta.placa.as_ref().unwrap_or_else(|| {
            panic!(
                "`{}` tem {} e o parser nao achou o numero da placa nele",
                pasta.nome,
                imagens::INFO_DMI
            )
        });

        // O texto cru, e nao o parser, decide se o arquivo e deste
        // computador: e o parser que esta sendo julgado.
        let texto = ArquivosDoSistema.ler_texto_alheio(&arquivo).unwrap();
        let traz_esta_placa =
            !desta_placa.is_empty() && texto.to_ascii_lowercase().contains(&desta_placa);
        if traz_esta_placa {
            assert!(
                placa.como_texto().eq_ignore_ascii_case(&desta_placa),
                "`{}` traz o numero desta placa, e o parser leu outro",
                pasta.nome
            );
        }
        eprintln!(
            "{}: lido{}",
            pasta.nome,
            if traz_esta_placa {
                " (este computador)"
            } else {
                ""
            }
        );
    }
}
