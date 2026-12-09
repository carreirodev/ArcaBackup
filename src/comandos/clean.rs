//! `arca clean` — tirar do disco a sobra de outro sistema, pelo Clonezilla
//! (WPC-677, LP-1 a LP-4).
//!
//! # O caso, e o que ja tinha sido medido a mao
//!
//! No `CARR`, a sondagem mostrou `zfs_member` na linha do disco inteiro, e o
//! `arca backup` passou a recusar (WPC-673). Em 07/12/2026, no terminal do
//! Clonezilla do proprio dispositivo, `wipefs --all --types zfs_member
//! /dev/nvme0n1` apagou 16 bytes num ponto so, a tabela de particao ficou, o
//! Windows subiu, e o backup seguinte saiu aprovado. Este comando arma uma
//! receita que faz exatamente isso, e sonda o disco de novo.
//!
//! # Ele arma como os outros quatro
//!
//! Desarma (C-1), imprime o que ja aconteceu, recusa o dispositivo partido
//! entre dois discos (C-10) e o computador nao apresentado, julga o alvo,
//! pergunta, arma, avisa C-9 e reinicia. O ARCA continua sem escrever em disco
//! (S-1): quem grava os 16 bytes e o `wipefs`, do outro lado do reinicio.
//!
//! # O disco e o do backup, nomeado so pela sondagem
//!
//! A descoberta e a do `arca backup` — o disco do Windows, pelo modelo, no
//! `blkdev.list` (§4.5) —, com uma fonte so: a sondagem deste computador. A
//! sobra que se tira e a que a lista de **agora** mostra; uma imagem antiga
//! descreve o disco de quando o backup foi feito, e foi uma imagem reprovada
//! por esta sobra que a trouxe a tona. Sem sondagem, recusa (LP-2).
//!
//! # A confirmacao pede o nome do disco
//!
//! S-2 pede o alvo por extenso, e o alvo aqui e o disco que o `wipefs` recebe:
//! `nvme0n1`, que esta na tela logo acima. E o mesmo argumento do
//! `arca prepare`, que pede o modelo do disco que vai apagar
//! ([`crate::confirmacao::pedir_texto`]).

use crate::app::Contexto;
use crate::armar;
use crate::blkdev::{self, NomeDoDisco};
use crate::computador::NumeroDaPlaca;
use crate::desarme::{self, Desarme};
use crate::dispositivo::{self, Dispositivo};
use crate::erro::{Erro, Resultado};
use crate::formato::{dia_e_hora, gigabytes, linha};
use crate::limpeza;
use crate::portas::DiscoFisico;
use crate::prevoo;
use crate::receita::{Disco, Operacao, Pedido, Receita, Selo};

pub fn executar(contexto: &Contexto) -> Resultado<()> {
    let dispositivo = dispositivo::encontrar(contexto.discos)?;
    let raiz_do_vault = dispositivo.raiz_do_vault()?;
    let caminho_do_grub = dispositivo.caminho_do_grub()?;

    // As consultas ao WMI antes do desarme, pelo motivo do `arca sondar`: se
    // uma delas falhar depois dele, o erro sobe antes do cabecalho e a noticia
    // de que o desarme aconteceu se perde.
    let discos = contexto.discos.discos_fisicos()?;
    let origem = super::backup::disco_de_origem(&discos, &dispositivo)?;
    let do_windows = contexto.sistema.computador()?;

    // C-1, incondicionalmente e como primeiro passo: este comando arma.
    let desarme = if contexto.dry_run {
        None
    } else {
        Some(desarme::executar(
            contexto.arquivos,
            contexto.firmware,
            &caminho_do_grub,
        )?)
    };
    print!("{}", montar_o_cabecalho(&dispositivo, desarme.as_ref()));

    prevoo::julgar_o_dispositivo(&dispositivo, &discos).map_err(Erro::PreVooRecusou)?;

    // O computador nao apresentado nao tem sondagem neste dispositivo nem
    // entrada de boot no firmware: a recusa e a dos outros comandos que armam
    // (WPC-665), e manda rodar `arca sondar`.
    let placa = crate::computador::exigir_que_esteja_apresentado(
        &do_windows,
        contexto.arquivos,
        contexto.firmware,
        &raiz_do_vault,
    )?;

    // LP-2: as tres recusas, todas antes da confirmacao, e no ensaio tambem.
    let sondagem = crate::sondagem::ler(contexto.arquivos, &raiz_do_vault, &placa)
        .ok_or(Erro::LimpezaSemSondagem)?;
    let quando = match &sondagem.fonte {
        blkdev::Fonte::Sondagem { quando } => *quando,
        blkdev::Fonte::Imagem(_) => None,
    };
    let achado = blkdev::nome_do_disco(&origem.modelo, std::slice::from_ref(&sondagem)).map_err(
        |porque| Erro::DiscoDeOrigemPorDeterminar {
            porque: porque.to_string(),
        },
    )?;
    let sobra = limpeza::julgar_o_alvo(&achado).map_err(Erro::NadaATirar)?;

    contexto.registro.info(format!(
        "limpeza: origem {} · disco {achado} · sobra {sobra}",
        origem.modelo
    ));

    print!(
        "{}",
        montar_o_alvo(&achado, origem, sobra, dia_e_hora(quando).as_str())
    );

    if contexto.dry_run {
        print!("{}", ensaio_da_receita(&achado.disco, &placa)?);
        return Ok(());
    }

    print!("{}", montar_o_que_vai_acontecer(&achado.disco, sobra));

    // S-2: o nome do disco por extenso, uma tentativa so. A recusa vem antes
    // de qualquer escrita, e o dispositivo continua inerte.
    crate::confirmacao::pedir_texto(
        contexto,
        "Digite o nome do disco para confirmar",
        achado.disco.como_texto(),
    )?;

    let armado = armar::executar(
        contexto.arquivos,
        contexto.firmware,
        contexto.entropia,
        contexto.relogio,
        &armar::Pedir {
            dispositivo: &dispositivo,
            operacao: Operacao::Limpeza,
            // A limpeza nao opera sobre imagem nenhuma, e nomeia o disco que o
            // `wipefs` recebe. Quem cobra a coerencia e `Receita::montar`.
            nome: None,
            disco: Some(&achado.disco),
            computador: &placa,
        },
    )?;

    contexto.registro.info(format!(
        "armada limpeza de {} ({sobra}) · selo {} · desfecho em {}",
        achado.disco, armado.selo, armado.pasta_do_desfecho
    ));

    print!("{}", montar_o_armado(&armado));

    contexto.sistema.reiniciar().inspect_err(|_| {
        eprintln!(
            "\nO computador nao reiniciou, e o dispositivo ficou armado.\n\
             Reinicie para tirar a sobra, ou desfaca com:  arca desarmar"
        );
    })
}

/// O dispositivo e o desarme, antes de qualquer recusa poder cortar a saida.
pub fn montar_o_cabecalho(dispositivo: &Dispositivo, desarme: Option<&Desarme>) -> String {
    let mut saida = format!(
        "\nDispositivo ARCA: {} ({}) · {} livres\n\n",
        dispositivo::ARCAVAULT,
        dispositivo
            .vault
            .letra
            .map_or("sem letra".to_string(), |letra| format!("{letra}:")),
        gigabytes(dispositivo.vault.livre_bytes)
    );
    saida.push_str(&desarme::linha_do_desarme(desarme));
    saida
}

/// O disco, a sobra que a sondagem viu, e de quando e a sondagem.
///
/// O disco aparece pelo nome do Linux e pelo modelo, porque e o que a pessoa
/// reconhece e o que ela vai digitar. A
/// data da sondagem fica porque a sobra e dela: uma lista de dias atras e o
/// que a pessoa precisa saber que esta sendo usada.
pub fn montar_o_alvo(
    achado: &NomeDoDisco,
    origem: &DiscoFisico,
    sobra: &str,
    quando: &str,
) -> String {
    let mut saida = String::new();
    saida.push_str(&linha(
        "Disco",
        // O disco e o modelo, sem o tamanho: com o modelo do `CARR`
        // (`SAMSUNG MZVLW256HEHP-000L2`) o tamanho levava a linha alem das 80
        // colunas, e e o nome e o modelo que a pessoa confere e digita.
        &format!("{} · {}", achado.disco, origem.modelo),
    ));
    saida.push_str(&linha(
        "Sobra de outro sistema",
        &format!("{sobra} · no disco inteiro"),
    ));
    saida.push_str(&linha("Lista de discos", &format!("sondagem de {quando}")));
    saida
}

/// O que a limpeza faz, dito antes da pergunta: o que e apagado, o que nao e,
/// e que o computador reinicia.
///
/// "A tabela de particao e os arquivos nao sao tocados" e o que o `--types`
/// garante e o que o `CARR` mostrou: depois do `wipefs`, as duas `gpt` e o
/// `PMBR` continuavam na listagem, e o Windows subiu.
pub fn montar_o_que_vai_acontecer(disco: &Disco, sobra: &str) -> String {
    format!(
        "\nO Clonezilla apaga so a sobra ({sobra}) do disco {disco}.\n\
         A tabela de particao e os arquivos nao sao tocados.\n\
         O computador reinicia e volta ao Windows sozinho. Salve o que estiver aberto.\n\n"
    )
}

/// O que se imprime depois de armado, com o aviso de C-9 no fim.
pub fn montar_o_armado(armado: &armar::Armado) -> String {
    let mut saida = String::from("\n");
    saida.push_str(&armar::montar_as_linhas(armado));
    saida.push_str(armar::montar_o_que_vem_pela_frente());
    saida.push_str(armar::montar_o_fim(Operacao::Limpeza));
    saida
}

/// A receita inteira, so no `--dry-run`.
fn ensaio_da_receita(disco: &Disco, placa: &NumeroDaPlaca) -> Resultado<String> {
    // O selo de verdade nasce ao armar. Este e de ensaio, e a saida o diz.
    let receita = Receita::montar(&Pedido {
        operacao: Operacao::Limpeza,
        nome: None,
        disco: Some(disco.clone()),
        computador: placa.clone(),
        selo: Selo::de_ensaio(),
    })
    .map_err(Erro::ReceitaRecusada)?;

    Ok(format!(
        "\nEnsaio: nada foi armado. A receita, com selo de ensaio:\n\n{}\n",
        receita.comando()
    ))
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::adaptadores::RelogioDoSistema;
    use crate::duplos::{
        ArquivosEmMemoria, ConsoleDeMentira, DiscosDeMentira, EntropiaDeMentira, FirmwareDeMentira,
        NOME_DO_WPC_NO_DISPOSITIVO, PLACA_DO_WPC, ParticionadorDeMentira, RelogioParado,
        SistemaDeMentira,
    };
    use crate::limpeza::NadaATirar;
    use crate::registro::Registro;

    struct Bancada {
        arquivos: ArquivosEmMemoria,
        discos: DiscosDeMentira,
        firmware: FirmwareDeMentira,
        relogio: RelogioParado,
        sistema: SistemaDeMentira,
        entropia: EntropiaDeMentira,
        console: ConsoleDeMentira,
        particionador: ParticionadorDeMentira,
        registro: Registro,
    }

    impl Bancada {
        /// O `WPC` apresentado, com a sondagem dada e o dispositivo inerte.
        fn com_a_sondagem(blkdev: Option<&str>) -> Bancada {
            let mut arquivos = ArquivosEmMemoria::novo()
                .com(NOME_DO_WPC_NO_DISPOSITIVO, "WPC\n")
                .com(r"R:\boot\grub\grub.cfg", GRUB_INERTE);
            if let Some(texto) = blkdev {
                arquivos = arquivos.com(da_sondagem_do_wpc(), texto);
            }
            Bancada {
                arquivos,
                discos: DiscosDeMentira::com_dispositivo(),
                firmware: FirmwareDeMentira::novo()
                    .respondendo("firmware", FIRMWARE_PT)
                    .modelando_o_fwbootmgr(&["{bootmgr}"]),
                relogio: RelogioParado::em("2026-12-08T21:10:00"),
                sistema: SistemaDeMentira::novo(),
                entropia: EntropiaDeMentira::com(&[0xa3, 0xf1, 0xc9, 0xe0, 0x7b, 0x2d, 0x48, 0x56]),
                console: ConsoleDeMentira::mudo(),
                particionador: ParticionadorDeMentira::desta_mesa(),
                registro: Registro::em(
                    std::env::temp_dir().join(format!(
                        "arca-clean-{}-{:?}",
                        std::process::id(),
                        std::thread::current().id()
                    )),
                    Box::new(RelogioDoSistema),
                ),
            }
        }

        fn digitando(mut self, linhas: &[&str]) -> Bancada {
            self.console = ConsoleDeMentira::respondendo(linhas);
            self
        }

        fn contexto(&self, dry_run: bool) -> Contexto<'_> {
            Contexto {
                dry_run,
                registro: &self.registro,
                firmware: &self.firmware,
                discos: &self.discos,
                arquivos: &self.arquivos,
                relogio: &self.relogio,
                sistema: &self.sistema,
                entropia: &self.entropia,
                console: &self.console,
                particionador: &self.particionador,
            }
        }

        /// Nada foi armado: nem estado, nem receita, nem boot unico, nem
        /// reinicio. O desarmar de C-1 escreve no firmware e tem de escrever.
        fn nada_foi_armado(&self) {
            assert!(
                self.arquivos.conteudo_de(r"R:\arca\estado.json").is_none(),
                "gravou estado de job"
            );
            assert_eq!(
                self.arquivos
                    .conteudo_de(r"R:\boot\grub\grub.cfg")
                    .as_deref(),
                Some(GRUB_INERTE),
                "armou o grub.cfg"
            );
            let escritas = self.firmware.executados();
            assert!(
                escritas.iter().all(
                    |argumentos| argumentos.first().map(String::as_str) == Some("/deletevalue")
                ),
                "escreveu no firmware alem do desarmar de C-1: {escritas:?}"
            );
            assert_eq!(self.sistema.reinicios(), 0);
        }

        fn recusou_antes_da_confirmacao(&self) {
            assert_eq!(
                self.console.lidas.get(),
                0,
                "pediu a confirmacao antes de saber que ia recusar"
            );
            self.nada_foi_armado();
        }
    }

    impl Drop for Bancada {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(self.registro.caminho().parent().unwrap());
        }
    }

    fn da_sondagem_do_wpc() -> String {
        format!(r"E:\ARCA-LOGS\sondagem-{PLACA_DO_WPC}\blkdev.list")
    }

    const GRUB_INERTE: &str = include_str!("../../recursos/capturas/grub-inerte-arcaboot.cfg");
    const FIRMWARE_PT: &str = include_str!("../../recursos/capturas/bcdedit-enum-firmware-pt.txt");

    /// A sondagem do `WPC` dos duplos com a sobra do `CARR` na linha do disco
    /// do Windows.
    const COM_SOBRA: &str = concat!(
        "KNAME     NAME          SIZE TYPE FSTYPE     MOUNTPOINT     MODEL\n",
        "sda       sda         238.5G disk                           KGSSE100256\n",
        "nvme0n1   nvme0n1     465.8G disk zfs_member                KINGSTON SNV3S500G\n",
    );

    #[test]
    fn sem_lista_de_discos_deste_computador_recusa_antes_da_confirmacao() {
        // LP-2: o computador esta apresentado, e a sondagem dele nao deixou
        // `blkdev.list`. A sobra que se tira e a que a lista de agora mostra.
        let bancada = Bancada::com_a_sondagem(None).digitando(&["nvme0n1"]);

        assert!(matches!(
            executar(&bancada.contexto(false)),
            Err(Erro::LimpezaSemSondagem)
        ));
        bancada.recusou_antes_da_confirmacao();
    }

    #[test]
    fn sem_sobra_no_disco_nao_ha_o_que_tirar() {
        let limpa = COM_SOBRA.replace("zfs_member", "          ");
        let bancada = Bancada::com_a_sondagem(Some(&limpa)).digitando(&["nvme0n1"]);

        match executar(&bancada.contexto(false)).unwrap_err() {
            Erro::NadaATirar(NadaATirar::SemSobra { disco }) => assert_eq!(disco, "nvme0n1"),
            outro => panic!("esperava nada a tirar, veio {outro}"),
        }
        bancada.recusou_antes_da_confirmacao();
    }

    #[test]
    fn a_sobra_que_nao_foi_medida_e_recusada() {
        // So o `zfs_member` foi medido. Outra sobra nao seria alcancada pelo
        // `--types`, e a limpeza sairia com exito sem ter apagado nada.
        let outra = COM_SOBRA.replace("zfs_member", "ext4      ");
        let bancada = Bancada::com_a_sondagem(Some(&outra)).digitando(&["nvme0n1"]);

        let erro = executar(&bancada.contexto(false)).unwrap_err();
        assert!(
            matches!(&erro, Erro::NadaATirar(NadaATirar::OutraSobra { sobra, .. }) if sobra == "ext4"),
            "{erro}"
        );
        assert!(erro.to_string().ends_with("Nada foi armado"), "{erro}");
        bancada.recusou_antes_da_confirmacao();
    }

    #[test]
    fn as_recusas_valem_tambem_no_ensaio() {
        let bancada = Bancada::com_a_sondagem(None);
        assert!(matches!(
            executar(&bancada.contexto(true)),
            Err(Erro::LimpezaSemSondagem)
        ));
    }

    #[test]
    fn a_confirmacao_e_o_nome_do_disco_por_extenso() {
        // S-2: o alvo por extenso. `s`, o prefixo e outro disco sao recusados,
        // e todos deixam o dispositivo como estava.
        for digitado in ["s", "sim", "nvme0", "NVME0N1", "sda", ""] {
            let bancada = Bancada::com_a_sondagem(Some(COM_SOBRA)).digitando(&[digitado]);

            match executar(&bancada.contexto(false)) {
                Err(Erro::ConfirmacaoNaoBate { esperado, .. }) => {
                    assert_eq!(esperado, "nvme0n1");
                }
                outro => panic!("`{digitado}` foi aceito: {outro:?}"),
            }
            bancada.nada_foi_armado();
        }
    }

    #[test]
    fn com_a_confirmacao_certa_arma_a_limpeza_e_reinicia() {
        let bancada = Bancada::com_a_sondagem(Some(COM_SOBRA)).digitando(&["nvme0n1"]);

        executar(&bancada.contexto(false)).expect("arma e reinicia");

        let estado = bancada
            .arquivos
            .conteudo_de(r"R:\arca\estado.json")
            .expect("estado gravado");
        assert!(estado.contains("\"comando\": \"limpeza\""), "{estado}");
        assert!(estado.contains("\"disco\": \"nvme0n1\""), "{estado}");
        assert!(estado.contains("\"nome\": \"\""), "{estado}");

        let grub = bancada
            .arquivos
            .conteudo_de(r"R:\boot\grub\grub.cfg")
            .expect("grub gravado");
        assert!(
            grub.contains("if wipefs --all --types zfs_member /dev/nvme0n1 > "),
            "{grub}"
        );
        assert!(grub.contains("ARCA_SELO=a3f1c9e07b2d4856"), "{grub}");
        assert_eq!(bancada.sistema.reinicios(), 1);
    }

    #[test]
    fn o_ensaio_mostra_a_receita_e_nao_arma() {
        let bancada = Bancada::com_a_sondagem(Some(COM_SOBRA));

        executar(&bancada.contexto(true)).expect("o ensaio passa");

        assert_eq!(bancada.console.lidas.get(), 0);
        assert!(
            bancada
                .arquivos
                .conteudo_de(r"R:\arca\estado.json")
                .is_none()
        );
        assert_eq!(bancada.sistema.reinicios(), 0);
    }

    // ─────────── a etiqueta do Windows nao recusa (WPC-693) ───────────

    impl Bancada {
        /// A mesma bancada, com o disco do dispositivo etiquetado pelo
        /// Windows como `Removable Media`.
        fn com_midia_removivel(mut self) -> Bancada {
            self.discos.discos = crate::duplos::discos_desta_mesa_com_midia_removivel();
            self
        }
    }

    #[test]
    fn a_limpeza_arma_num_dispositivo_que_o_windows_chama_de_midia_removivel() {
        // Ate 09/12/2026 o `arca clean` recusava este dispositivo antes da
        // confirmacao, junto com os outros comandos que armam. A etiqueta
        // nunca teve medicao por tras, e um pendrive preparado e um
        // dispositivo: quem julga e a releitura do `armar`.
        let bancada = Bancada::com_a_sondagem(Some(COM_SOBRA))
            .com_midia_removivel()
            .digitando(&["nvme0n1"]);

        executar(&bancada.contexto(false)).expect("arma e reinicia");

        assert!(
            bancada
                .arquivos
                .conteudo_de(r"R:\arca\estado.json")
                .is_some_and(|estado| estado.contains("\"comando\": \"limpeza\""))
        );
        assert_eq!(bancada.sistema.reinicios(), 1);
    }

    #[test]
    fn o_ensaio_da_limpeza_passa_com_midia_removivel() {
        let bancada = Bancada::com_a_sondagem(Some(COM_SOBRA)).com_midia_removivel();

        executar(&bancada.contexto(true)).expect("o ensaio passa");

        assert_eq!(bancada.sistema.reinicios(), 0);
    }

    #[test]
    fn a_tela_diz_o_disco_a_sobra_e_o_que_nao_e_tocado() {
        let discos = DiscosDeMentira::com_dispositivo();
        let todos = crate::portas::Discos::discos_fisicos(&discos).unwrap();
        let origem = todos
            .iter()
            .find(|disco| disco.modelo == "KINGSTON SNV3S500G")
            .unwrap();
        let achado = blkdev::nome_do_disco(
            &origem.modelo,
            &[blkdev::Lista {
                fonte: blkdev::Fonte::Sondagem { quando: None },
                texto: COM_SOBRA.to_string(),
            }],
        )
        .unwrap();

        let alvo = montar_o_alvo(&achado, origem, "zfs_member", "07/12 20:51");
        let antes = montar_o_que_vai_acontecer(&achado.disco, "zfs_member");

        assert!(alvo.contains("nvme0n1 · KINGSTON SNV3S500G\n"), "{alvo}");

        // O modelo do `CARR`, o computador em que a sobra apareceu, e o mais
        // longo visto: a linha do disco tem de caber nele (revisao da WPC-677).
        let mut do_carr = origem.clone();
        do_carr.modelo = "SAMSUNG MZVLW256HEHP-000L2".to_string();
        let no_carr = montar_o_alvo(&achado, &do_carr, "zfs_member", "07/12 20:51");
        for linha in no_carr.lines() {
            assert!(linha.chars().count() <= 80, "linha longa: {linha}");
        }
        assert!(alvo.contains("zfs_member · no disco inteiro"), "{alvo}");
        assert!(alvo.contains("sondagem de 07/12 20:51"), "{alvo}");
        assert!(
            antes.contains("apaga so a sobra (zfs_member) do disco nvme0n1"),
            "{antes}"
        );
        assert!(
            antes.contains("A tabela de particao e os arquivos nao sao tocados"),
            "{antes}"
        );
        assert!(antes.contains("volta ao Windows sozinho"), "{antes}");

        // WPC-670: nada de identificador de regra nem linha longa.
        for tela in [&alvo, &antes] {
            for proibido in ["(LP-", "(S-", "WPC-", "wipefs", "ADR-"] {
                assert!(!tela.contains(proibido), "`{proibido}` na tela:\n{tela}");
            }
            for linha in tela.lines() {
                assert!(linha.chars().count() <= 80, "linha longa: {linha}");
            }
        }
    }

    #[test]
    fn depois_de_armado_a_tela_avisa_que_reinicia_sozinho() {
        let aviso = armar::montar_o_fim(Operacao::Limpeza);
        assert!(aviso.contains("reinicia sozinho"), "{aviso}");
        assert!(aviso.contains("arca resultado"), "{aviso}");
    }
}
