//! A superficie de linha de comando (secao 8 do PRD).
//!
//! Todos os comandos existem aqui desde a E0, e **desde a E10 todos fazem o
//! trabalho**. Ate aqui os que ainda nao tinham etapa construida respondiam
//! dizendo qual etapa os entregava — mais util do que nao existirem, e e o que
//! fez a fundacao ser executavel de verdade desde o primeiro dia.

use clap::{Parser, Subcommand};
use std::path::PathBuf;

/// O que o `--version` responde: a versão do `Cargo.toml` mais o commit de onde
/// este binário veio, carimbado pelo `build.rs`.
///
/// Existe porque o `arca.exe` mora em dois lugares — o `target\release\` do `C:`
/// e o `arca\arca.exe` do `ARCABOOT` (§4.1) — e eles envelhecem em ritmos
/// diferentes. Sem o carimbo, os dois respondiam `arca 0.1.0` e não havia como
/// saber qual era mais novo sem procurar strings dentro do executável.
pub const VERSAO: &str = env!("ARCA_VERSAO");

// A ajuda do clap tem uma linha por comando e por opcao desde a WPC-670
// (08/12/2026), sem identificador de regra: o `///` vira o texto do `--help`,
// e por isso o porque de cada decisao mora nos comentarios `//`.
#[derive(Parser, Debug, PartialEq, Eq)]
#[command(
    name = "arca",
    version = VERSAO,
    about = "Backup, restauracao e verificacao de disco com o Clonezilla",
    disable_help_subcommand = true
)]
pub struct Cli {
    /// Mostra o que seria feito, sem fazer nada.
    #[arg(long, global = true)]
    pub dry_run: bool,

    /// Nao segura a janela ao terminar. Para quem chama o ARCA de um script.
    #[arg(long, global = true, hide = true)]
    pub sem_pausa: bool,

    #[command(subcommand)]
    pub comando: Comando,
}

/// A flag que dispensa a pausa final.
///
/// E flag de linha de comando, e nao variavel de ambiente, porque o processo
/// que o UAC eleva **nao herda o ambiente de quem o chamou**: quem o cria e o
/// servico AppInfo. O que atravessa a elevacao e a linha de comando, que e
/// justamente o assunto de C-7.
pub const SEM_PAUSA: &str = "--sem-pausa";

impl Cli {
    /// Se a janela deve ser segurada ao terminar, lido dos argumentos
    /// **brutos**.
    ///
    /// Le dos brutos, e nao de um `Cli`, porque a decisao tambem vale quando o
    /// `clap` recusou a linha de comando — que e exatamente quando ha uma
    /// mensagem que o usuario precisa ler antes de a janela sumir.
    pub fn pausa_pedida(brutos: &[String]) -> bool {
        !brutos.iter().any(|argumento| argumento == SEM_PAUSA)
    }
}

#[derive(Subcommand, Debug, PartialEq, Eq)]
pub enum Comando {
    /// Transforma um disco em dispositivo ARCA. Apaga o disco.
    Prepare {
        /// Numero do disco no Windows. Sem ele, o ARCA mostra a lista.
        //
        // # A obrigatoriedade saiu da superficie e continua no comando
        //
        // P1 revisado: *o ARCA destroi dados quando o usuario nomeou o alvo e
        // confirmou por escrito, e nunca por deducao*. O menu **nao deduz**:
        // ele oferece, e escolher continua sendo trabalho de quem esta na
        // frente da tela. Com um candidato so ele nao auto-seleciona, e o
        // Enter vazio nao escolhe nada — ver
        // `crate::preparacao::Oferta::escolher_pelo_numero` e o ADR-0024.
        //
        // **E o indice nao e identidade**, o que torna a confirmacao de S-2
        // necessaria por cima dele nos dois caminhos: medido em 23/08/2026, o
        // dispositivo desta mesa era o disco 1 e virou o disco 2 quando um
        // segundo SSD foi conectado. Por isso a confirmacao pede o **modelo**,
        // que a tela acabou de imprimir, e nao o numero — digitado aqui ou
        // escolhido na lista.
        #[arg(long, value_name = "INDICE")]
        dispositivo: Option<u32>,

        /// Instala o Clonezilla deste arquivo, sem baixar nada.
        //
        // PR-2. E o que salva quando o computador que precisa preparar o
        // dispositivo e justamente a que esta sem Windows — e sem rede.
        #[arg(long, value_name = "CAMINHO")]
        iso: Option<PathBuf>,
    },

    /// Copia o disco deste computador para uma imagem nova. Reinicia.
    Backup {
        /// Nome da imagem, sem espaco nem acento.
        #[arg(value_name = "NOME")]
        nome: String,
    },

    /// Mostra como terminou o ultimo comando que reiniciou o computador.
    Resultado,

    /// Lista as imagens do dispositivo.
    List,

    /// Grava uma imagem de volta no disco. Apaga o disco. Reinicia.
    //
    // **Nao ha flag de destino**, e a ausencia e decisao. O `--destino
    // <indice>` existiu da E9 ate 23/08/2026 e saiu com o ADR-0015: o unico
    // destino valido e o disco de que a imagem veio, e sem destino divergente
    // a flag passa a ser um jeito de apontar um disco para apagar — que e o
    // que P1 revisado proibe.
    Restore {
        /// Nome da imagem. Sem ele, o ARCA mostra a lista.
        //
        // Dado, ele pula a lista; a confirmacao por extenso (R-3, S-2)
        // continua obrigatoria nos dois caminhos.
        #[arg(value_name = "NOME")]
        nome: Option<String>,
    },

    /// Confere se uma imagem esta integra.
    Verify {
        /// Nome da imagem.
        #[arg(value_name = "NOME")]
        nome: String,

        /// Confere pelo Clonezilla. Reinicia.
        #[arg(long)]
        completo: bool,
    },

    /// Lista os discos deste computador e volta ao Windows. Reinicia.
    //
    // # Por que ele nao tem argumento nenhum
    //
    // Os comandos que armam sobre uma imagem a nomeiam. A sondagem nao
    // opera sobre imagem nenhuma — ela pergunta *"que discos ha neste
    // computador?"* —, e ela existe justamente para o dispositivo que **ainda
    // nao tem imagem** (§4.5, P-26). Um argumento aqui seria um valor que
    // receita nenhuma usa.
    Sondar,

    /// Tira do disco a sobra de outro sistema. Reinicia.
    //
    // # Sem argumento, como o `sondar`
    //
    // O disco e a sobra saem da sondagem deste computador, e nao de quem
    // digita: `nvme0n1` e um nome do Linux, e no Windows nao ha contra o que
    // conferi-lo (a mesma razao do `arca backup` nao perguntar o disco). A
    // confirmacao pede o nome por extenso, depois de mostra-lo (S-2, LP-4).
    Clean,

    /// Mostra o dispositivo, as imagens e se ha algo armado.
    Status,

    /// Desarma o dispositivo, se algo ficou armado.
    //
    // Desarmar continua sendo o primeiro passo de todo comando que arma
    // (C-1). Ele ganha um comando proprio para o caso em que o boot nao
    // aconteceu e o dispositivo ficou armado sem nada a colher — ver o
    // modulo `crate::comandos::desarmar`.
    Desarmar,
}

impl Comando {
    /// O nome pelo qual o comando aparece na linha de comando e no registro.
    pub fn nome(&self) -> &'static str {
        match self {
            Comando::Prepare { .. } => "prepare",
            Comando::Backup { .. } => "backup",
            Comando::Resultado => "resultado",
            Comando::List => "list",
            Comando::Restore { .. } => "restore",
            Comando::Verify { .. } => "verify",
            Comando::Sondar => "sondar",
            Comando::Clean => "clean",
            Comando::Status => "status",
            Comando::Desarmar => "desarmar",
        }
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn analisar(argumentos: &[&str]) -> Cli {
        Cli::try_parse_from(argumentos).expect("linha de comando valida")
    }

    #[test]
    fn dry_run_e_global_e_vale_antes_do_comando() {
        let cli = analisar(&["arca", "--dry-run", "backup", "2026-08-22_Apps"]);
        assert!(cli.dry_run);
        assert_eq!(
            cli.comando,
            Comando::Backup {
                nome: "2026-08-22_Apps".to_string()
            }
        );
    }

    #[test]
    fn dry_run_e_global_e_vale_depois_do_comando() {
        let cli = analisar(&["arca", "backup", "2026-08-22_Apps", "--dry-run"]);
        assert!(cli.dry_run);
    }

    #[test]
    fn sem_dry_run_a_flag_fica_desligada() {
        assert!(!analisar(&["arca", "backup", "nome"]).dry_run);
    }

    #[test]
    fn todos_os_comandos_do_prd_existem() {
        assert_eq!(
            analisar(&["arca", "prepare", "--dispositivo", "1"])
                .comando
                .nome(),
            "prepare"
        );
        assert_eq!(analisar(&["arca", "backup", "n"]).comando.nome(), "backup");
        assert_eq!(analisar(&["arca", "resultado"]).comando.nome(), "resultado");
        assert_eq!(analisar(&["arca", "list"]).comando.nome(), "list");
        assert_eq!(analisar(&["arca", "restore"]).comando.nome(), "restore");
        assert_eq!(analisar(&["arca", "verify", "n"]).comando.nome(), "verify");
        assert_eq!(analisar(&["arca", "sondar"]).comando.nome(), "sondar");
        assert_eq!(analisar(&["arca", "clean"]).comando.nome(), "clean");
        assert_eq!(analisar(&["arca", "status"]).comando.nome(), "status");
        assert_eq!(analisar(&["arca", "desarmar"]).comando.nome(), "desarmar");
    }

    #[test]
    fn restore_sem_nome_e_o_caminho_da_lista_numerada() {
        assert_eq!(
            analisar(&["arca", "restore"]).comando,
            Comando::Restore { nome: None }
        );
    }

    #[test]
    fn restore_aceita_o_nome_e_pula_a_lista() {
        assert_eq!(
            analisar(&["arca", "restore", "2026-08-22_Apps"]).comando,
            Comando::Restore {
                nome: Some("2026-08-22_Apps".to_string()),
            }
        );
    }

    #[test]
    fn nao_ha_como_apontar_um_disco_de_destino() {
        // ADR-0015: o unico destino valido e o disco de origem, e o ARCA o
        // acha sozinho pelo modelo (§4.5). O `--destino <indice>` existiu da
        // E9 ate 23/08/2026 e saiu junto com o destino divergente — sem ele,
        // a flag seria um jeito de apontar um disco para apagar.
        //
        // O teste vale como recusa **da superficie**: um script antigo que a
        // passasse recebe erro de uso, e nao um argumento ignorado em
        // silencio.
        for tentativa in [
            vec!["arca", "restore", "--destino", "0"],
            vec!["arca", "restore", "2026-08-22_Apps", "--destino", "1"],
        ] {
            assert!(
                Cli::try_parse_from(&tentativa).is_err(),
                "{tentativa:?} devia ser recusado"
            );
        }
    }

    #[test]
    fn prepare_aceita_iso_local() {
        let cli = analisar(&[
            "arca",
            "prepare",
            "--dispositivo",
            "1",
            "--iso",
            r"D:\clonezilla.zip",
        ]);
        assert_eq!(
            cli.comando,
            Comando::Prepare {
                dispositivo: Some(1),
                iso: Some(PathBuf::from(r"D:\clonezilla.zip"))
            }
        );
    }

    #[test]
    fn prepare_sem_dispositivo_e_o_caminho_da_lista_numerada() {
        // Ate 25/08/2026 o `--dispositivo` era obrigatorio na superficie, e o
        // teste que ficava aqui exigia que `arca prepare` fosse recusado pelo
        // `clap`. Ele saiu com o ADR-0024, e o que ele defendia **nao** saiu:
        // P1 revisado continua valendo, e quem o cumpre passa a ser o comando,
        // que oferece a lista e nao deduz nada dela (nem com um candidato so).
        //
        // A superficie recusar a linha nunca foi a defesa — a defesa e nao
        // haver caminho por onde o ARCA escolha o disco sozinho.
        assert_eq!(
            analisar(&["arca", "prepare"]).comando,
            Comando::Prepare {
                dispositivo: None,
                iso: None
            }
        );
        assert_eq!(
            analisar(&["arca", "prepare", "--iso", "x.zip"]).comando,
            Comando::Prepare {
                dispositivo: None,
                iso: Some(PathBuf::from("x.zip"))
            }
        );
    }

    #[test]
    fn o_dispositivo_e_indice_e_nao_letra_nem_rotulo() {
        // §7.1: `arca prepare` e o unico comando que **nao** se localiza pelos
        // rotulos, porque no disco que ele vai preparar eles ainda nao
        // existem. Aceitar `--dispositivo ARCAVAULT` seria pedir pelo caminho
        // que este comando nao tem.
        for tentativa in ["ARCAVAULT", "E:", "sda", "disco1"] {
            assert!(
                Cli::try_parse_from(["arca", "prepare", "--dispositivo", tentativa]).is_err(),
                "`{tentativa}` devia ser recusado"
            );
        }
    }

    #[test]
    fn verify_aceita_completo() {
        let cli = analisar(&["arca", "verify", "2026-08-22_Apps", "--completo"]);
        assert_eq!(
            cli.comando,
            Comando::Verify {
                nome: "2026-08-22_Apps".to_string(),
                completo: true
            }
        );
    }

    #[test]
    fn backup_exige_nome() {
        assert!(Cli::try_parse_from(["arca", "backup"]).is_err());
    }

    #[test]
    fn sondar_nao_aceita_argumento_nenhum() {
        // A sondagem nao opera sobre imagem nenhuma — ela pergunta *"que discos
        // ha neste computador?"* —, e ela existe justamente para o dispositivo que
        // ainda nao tem imagem. Um nome aqui seria um valor que receita nenhuma
        // usa, e a superficie o recusa em vez de ignorar em silencio.
        assert_eq!(analisar(&["arca", "sondar"]).comando, Comando::Sondar);
        assert!(Cli::try_parse_from(["arca", "sondar", "2026-08-22_Apps"]).is_err());
    }

    #[test]
    fn sondar_aceita_o_dry_run() {
        // Ele arma, entao `--dry-run` e de primeira classe nele como nos outros
        // tres: imprime a receita e nao arma nada (S-2).
        assert!(analisar(&["arca", "sondar", "--dry-run"]).dry_run);
    }

    #[test]
    fn comando_e_obrigatorio() {
        assert!(Cli::try_parse_from(["arca"]).is_err());
        assert!(Cli::try_parse_from(["arca", "--dry-run"]).is_err());
    }

    #[test]
    fn a_pausa_e_o_padrao_e_a_flag_a_dispensa() {
        let com_flag: Vec<String> = ["arca.exe", "status", SEM_PAUSA]
            .iter()
            .map(|a| a.to_string())
            .collect();
        let sem_flag: Vec<String> = ["arca.exe", "status"]
            .iter()
            .map(|a| a.to_string())
            .collect();

        assert!(!Cli::pausa_pedida(&com_flag));
        assert!(Cli::pausa_pedida(&sem_flag));
    }

    #[test]
    fn a_flag_de_pausa_e_aceita_em_qualquer_comando() {
        // Ela tem de ser aceita pelo `clap` tambem, senao a linha inteira e
        // recusada e o comando nao roda.
        assert!(analisar(&["arca", "status", SEM_PAUSA]).sem_pausa);
        assert!(analisar(&["arca", SEM_PAUSA, "backup", "n"]).sem_pausa);
        assert!(!analisar(&["arca", "status"]).sem_pausa);
    }

    #[test]
    fn version_curto_circuita_sem_comando() {
        let erro = Cli::try_parse_from(["arca", "--version"]).unwrap_err();
        assert_eq!(erro.kind(), clap::error::ErrorKind::DisplayVersion);
    }

    /// O carimbo do `build.rs` é o que distingue o binário do `target\release\`
    /// do binário do `ARCABOOT` (§4.1), e eles envelhecem em ritmos diferentes.
    ///
    /// Até 24/08/2026 os dois respondiam `arca 0.1.0`, e descobrir que o do
    /// dispositivo estava três consertos atrás exigiu procurar strings dentro do
    /// executável. Este teste existe para que voltar ao `version` simples do
    /// clap — que é uma linha a menos e parece inofensivo — não passe calado.
    #[test]
    fn a_versao_carimba_de_onde_o_binario_veio() {
        let pacote = env!("CARGO_PKG_VERSION");

        assert!(
            VERSAO.starts_with(pacote),
            "a versao do pacote abre a linha: `{VERSAO}`"
        );
        assert!(
            VERSAO.len() > pacote.len(),
            "sem carimbo, `--version` nao distingue dois binarios: `{VERSAO}`"
        );
        assert!(
            VERSAO.contains('(') && VERSAO.ends_with(')'),
            "o carimbo vem entre parenteses: `{VERSAO}`"
        );
    }

    /// De nada adianta o carimbo existir se a tela não o imprime — e o `version`
    /// do clap aceita tanto a constante quanto o `CARGO_PKG_VERSION` sem
    /// reclamar de nenhum dos dois.
    #[test]
    fn o_version_imprime_o_carimbo() {
        let erro = Cli::try_parse_from(["arca", "--version"]).unwrap_err();
        let tela = erro.to_string();

        assert!(
            tela.contains(VERSAO),
            "a tela do `--version` traz o carimbo inteiro.\n  tela: {tela}\n  carimbo: {VERSAO}"
        );
    }

    /// WPC-670: o `--help` de cada comando e curto, sem identificador de regra
    /// e sem linha que passe de 80 colunas. O porque mora nos comentarios.
    #[test]
    fn a_ajuda_e_curta_e_nao_mostra_identificador_de_regra() {
        use clap::CommandFactory;

        let mut raiz = Cli::command();
        let mut telas = vec![("arca".to_string(), raiz.render_long_help().to_string())];
        for comando in raiz.get_subcommands_mut() {
            telas.push((
                comando.get_name().to_string(),
                comando.render_long_help().to_string(),
            ));
        }

        for (nome, tela) in telas {
            for proibido in ["(C-", "(S-", "(PR-", "ADR-", "§", "P1", "WPC-", "E9", "E10"] {
                assert!(
                    !tela.contains(proibido),
                    "`{nome} --help` traz `{proibido}`:\n{tela}"
                );
            }
            assert!(
                tela.lines().all(|linha| linha.chars().count() <= 80),
                "`{nome} --help` passa de 80 colunas:\n{tela}"
            );
            // A raiz lista todos os comandos, e por isso fica fora da conta.
            assert!(
                nome == "arca" || tela.lines().count() <= 20,
                "`{nome} --help` ficou comprido:\n{tela}"
            );
        }
    }
}
