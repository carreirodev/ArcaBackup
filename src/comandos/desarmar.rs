//! `arca desarmar` — devolve o dispositivo ao estado inerte (C-1).
//!
//! # Por que isto e um comando, se o plano diz que desarmar nao e um
//!
//! O plano chama o desarmar de "o primeiro passo de todo comando", e continua
//! sendo: a E7 desarma antes de armar, e a E8 desarma depois de colher. Nada
//! disso muda. Ele ganha um comando proprio por dois motivos.
//!
//! O primeiro e o criterio de aceite da etapa: "rodar duas vezes seguidas da
//! o mesmo resultado". Sem comando, a unica forma de rodar duas vezes seria
//! por dentro de um comando que arma — e armar e a E7. A etapa que existe
//! para vir **antes** do armar nao pode depender dele para ser exercitada.
//!
//! O segundo e um caso de uso que o PRD ja descreve e nao atende. O §5.5
//! lista "sem `arca-fim.txt`, com job pendente — o boot nao aconteceu" como
//! desfecho possivel. Depois dele o dispositivo continua armado, e na E4 nao
//! havia nada a rodar: `arca resultado` ainda era a E8, e `arca backup`
//! armaria de novo. Um comando que so desarma e a resposta a "alguma coisa deu
//! errado e eu quero o dispositivo de volta ao normal".
//!
//! **A E8 chegou e aquele caso ganhou outra saida**, e este comando continua
//! valendo. O `arca resultado` de hoje atende a ausencia de desfecho: reporta
//! as causas de C-12, desarma e encerra o job. O que ele **nao** faz e
//! desarmar quando nao ha job nenhum a colher — misturar "colhi" com "arrumei"
//! tiraria de quem lê a saida a informacao de qual das duas aconteceu. E o
//! primeiro motivo acima nao muda: exercitar a idempotencia de C-1 sem armar
//! continua exigindo um comando que so desarma.
//!
//! # A tela e uma linha
//!
//! WPC-670, 08/12/2026: a tela diz so o que aconteceu e o que fazer; o porque
//! mora aqui. Ate ali ela trazia o caminho do `grub.cfg`, a marca de boot
//! unico com o GUID e uma frase por coisa desfeita. O caminho era a defesa
//! contra desarmar o dispositivo errado com dois na mesa, e essa defesa ja e
//! de C-10: com dois dispositivos conectados, o comando recusa antes de
//! chegar aqui. O que foi desfeito, peca por peca, continua no `arca.log`.
//!
//! A distincao que fica e a que a execucao real da E4 pediu: "desarmei" e "ja
//! estava inerte" sao respostas diferentes, e quem roda o comando depois de um
//! boot que nao aconteceu precisa das duas separadas.
//!
//! # O `estado.json` sobrevive a este comando, e tem de sobreviver
//!
//! Desarmar nao consulta estado nenhum (C-1) e nao escreve nele. Um
//! `arca desarmar` seguido de um `arca status` mostra "Boot unico: nao armado"
//! ao lado de um job **por colher** — o que lê como contradicao e nao e: o
//! dispositivo esta inerte, e o job continua registrado.
//!
//! Quem encerra o job e o `arca resultado`, ao colher, marcando o
//! `estado.json` como colhido (ADR-0008). O que **nao** pode acontecer e este
//! comando passar a apagar o arquivo para a tela ficar bonita: seria
//! consultar-e-decidir onde C-1 proibe, e apagaria a unica coisa que liga um
//! desfecho encontrado depois ao job que o produziu (C-11).

use crate::app::Contexto;
use crate::desarme::{self, Desarme, MarcaDeBootUnico};
use crate::dispositivo::{self, Dispositivo};
use crate::erro::Resultado;

pub fn executar(contexto: &Contexto) -> Resultado<()> {
    let dispositivo = dispositivo::encontrar(contexto.discos)?;
    let caminho = dispositivo.caminho_do_grub()?;

    if contexto.dry_run {
        print!("{}", montar_ensaio(&dispositivo));
        return Ok(());
    }

    let desarme = desarme::executar(contexto.arquivos, contexto.firmware, &caminho)?;

    contexto.registro.info(format!(
        "desarmado · {} · blocos removidos: {} · set default devolvido: {} · grub.cfg regravado: {} · boot unico: {}",
        desarme.caminho_do_grub.display(),
        desarme.blocos_removidos,
        desarme.default_devolvido,
        desarme.grub_regravado,
        match &desarme.boot_unico {
            MarcaDeBootUnico::NaoHavia => "nao havia".to_string(),
            MarcaDeBootUnico::Removida { entradas } => format!("removida de {}", entradas.join(", ")),
        }
    ));

    print!("{}", montar(&desarme));
    Ok(())
}

/// O que o desarmar tem a dizer, em texto: uma linha.
pub fn montar(desarme: &Desarme) -> String {
    if desarme.havia_job() {
        "Dispositivo desarmado.\n".to_string()
    } else {
        "Nada estava armado. O dispositivo continua inerte.\n".to_string()
    }
}

/// O que o `--dry-run` diz. Nada e escrito, nem no `grub.cfg` nem no firmware.
fn montar_ensaio(dispositivo: &Dispositivo) -> String {
    let onde = match dispositivo.boot.as_ref().and_then(|boot| boot.letra) {
        Some(letra) => format!(" em {letra}:"),
        None => String::new(),
    };
    format!("Ensaio: o dispositivo{onde} seria desarmado. Nada foi alterado.\n")
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::adaptadores::RelogioDoSistema;
    use crate::duplos::{
        ArquivosEmMemoria, ConsoleDeMentira, DiscosDeMentira, EntropiaDeMentira, FirmwareDeMentira,
        ParticionadorDeMentira, RelogioParado, SistemaDeMentira,
    };
    use crate::erro::Erro;
    use crate::registro::Registro;
    use std::path::PathBuf;

    const INERTE: &str = include_str!("../../recursos/capturas/grub-inerte-arcaboot.cfg");
    const ARMADA: &str = include_str!("../../recursos/capturas/grub-backup-arca-teste-03.cfg");

    const GRUB: &str = r"R:\boot\grub\grub.cfg";
    const ALVO: &str = "{f4057bd0-65a4-11f1-b0f1-aa4ed9bd2b34}";

    fn fwbootmgr(boot_unico: Option<&str>) -> String {
        let sequencia = match boot_unico {
            Some(alvo) => format!("bootsequence            {alvo}\r\n"),
            None => String::new(),
        };
        format!(
            "\r\nGerenciador de Inicialização de Firmware\r\n\
             ----------------------------------------\r\n\
             identificador           {{fwbootmgr}}\r\n\
             displayorder            {{bootmgr}}\r\n\
             {sequencia}timeout                 1\r\n"
        )
    }

    struct Bancada {
        arquivos: ArquivosEmMemoria,
        discos: DiscosDeMentira,
        firmware: FirmwareDeMentira,
        relogio: RelogioParado,
        sistema: SistemaDeMentira,
        entropia: EntropiaDeMentira,
        console: ConsoleDeMentira,

        /// A quinta porta. Este comando nao a usa — ela esta aqui porque o
        /// `Contexto` e um so, e o duplo **registra** o que lhe mandaram
        /// fazer: com ele na bancada, `particionou()` e uma pergunta que
        /// qualquer teste pode fazer.
        particionador: ParticionadorDeMentira,
        registro: Registro,
    }

    impl Bancada {
        fn nova(arquivos: ArquivosEmMemoria, firmware: FirmwareDeMentira) -> Bancada {
            Bancada::com_discos(arquivos, firmware, DiscosDeMentira::com_dispositivo())
        }

        fn com_discos(
            arquivos: ArquivosEmMemoria,
            firmware: FirmwareDeMentira,
            discos: DiscosDeMentira,
        ) -> Bancada {
            Bancada {
                arquivos,
                discos,
                firmware,
                relogio: RelogioParado::em("2026-08-22T11:42:03"),
                sistema: SistemaDeMentira::novo(),
                entropia: EntropiaDeMentira::com(&[0xa3, 0xf1, 0xc9, 0xe0, 0x7b, 0x2d, 0x48, 0x56]),
                console: ConsoleDeMentira::mudo(),
                particionador: ParticionadorDeMentira::desta_mesa(),
                registro: Registro::em(
                    std::env::temp_dir().join(format!(
                        "arca-desarmar-{}-{:?}",
                        std::process::id(),
                        std::thread::current().id()
                    )),
                    Box::new(RelogioDoSistema),
                ),
            }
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
    }

    impl Drop for Bancada {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(self.registro.caminho().parent().unwrap());
        }
    }

    fn desarme_de(caminho: &str, boot_unico: Option<Vec<&str>>) -> Desarme {
        Desarme {
            caminho_do_grub: PathBuf::from(caminho),
            blocos_removidos: 1,
            default_devolvido: true,
            grub_regravado: true,
            boot_unico: match boot_unico {
                Some(entradas) => MarcaDeBootUnico::Removida {
                    entradas: entradas.into_iter().map(str::to_string).collect(),
                },
                None => MarcaDeBootUnico::NaoHavia,
            },
        }
    }

    #[test]
    fn o_desarme_e_uma_linha_sem_caminho_nem_identificador() {
        // WPC-670: a tela diz so o que aconteceu. O caminho do `grub.cfg` e o
        // GUID da marca continuam no `arca.log`.
        let saida = montar(&desarme_de(GRUB, Some(vec![ALVO])));

        assert_eq!(saida, "Dispositivo desarmado.\n");
        assert!(!saida.contains(GRUB) && !saida.contains(ALVO), "{saida}");
    }

    #[test]
    fn sem_nada_armado_a_saida_diz_isso_em_vez_de_so_ok() {
        // Nenhum desfecho do ARCA e silencio (§5.5). "Ja estava inerte" e uma
        // informacao diferente de "desarmei", e quem roda o comando depois de
        // um boot que nao aconteceu precisa das duas separadas.
        let inerte = Desarme {
            blocos_removidos: 0,
            default_devolvido: false,
            grub_regravado: false,
            ..desarme_de(GRUB, None)
        };

        let saida = montar(&inerte);
        assert!(saida.contains("Nada estava armado"), "{saida}");
        assert!(!saida.contains("desarmado"), "{saida}");
    }

    #[test]
    fn o_set_default_sozinho_nao_e_relatado_como_receita_armada() {
        // Achado da execucao real da E4: com o `grub.cfg` que o Clonezilla
        // entrega — `set default="0"`, sem `menuentry` do ARCA nenhum — a
        // saida dizia "havia receita armada", e quem lia achava que o computador
        // estava a um reinicio de rodar um backup. A linha curta diz que
        // desarmou e nao fala de receita.
        let so_o_default = Desarme {
            blocos_removidos: 0,
            default_devolvido: true,
            ..desarme_de(GRUB, None)
        };

        let saida = montar(&so_o_default);
        assert_eq!(saida, "Dispositivo desarmado.\n");
        assert!(!saida.contains("receita"), "{saida}");
    }

    #[test]
    fn o_ensaio_diz_em_uma_linha_que_nada_foi_alterado() {
        let dispositivo =
            crate::dispositivo::encontrar(&DiscosDeMentira::com_dispositivo()).unwrap();
        let saida = montar_ensaio(&dispositivo);

        assert_eq!(saida.lines().count(), 1, "{saida}");
        assert!(saida.contains("Nada foi alterado"), "{saida}");
        assert!(!saida.contains("grub.cfg"), "{saida}");
    }

    #[test]
    fn o_comando_desarma_de_verdade_e_e_idempotente() {
        // O criterio de aceite da etapa, pelo comando inteiro: duas vezes
        // seguidas, mesmo resultado.
        let bancada = Bancada::nova(
            ArquivosEmMemoria::novo().com(GRUB, ARMADA),
            FirmwareDeMentira::novo()
                .respondendo("{fwbootmgr}", &fwbootmgr(Some(ALVO)))
                .respondendo_depois("{fwbootmgr}", &fwbootmgr(None)),
        );

        executar(&bancada.contexto(false)).expect("primeira passada");
        let depois_da_primeira = bancada.arquivos.conteudo_de(GRUB);
        assert_eq!(depois_da_primeira.as_deref(), Some(INERTE));

        executar(&bancada.contexto(false)).expect("segunda passada");
        assert_eq!(bancada.arquivos.conteudo_de(GRUB), depois_da_primeira);
    }

    #[test]
    fn o_ensaio_nao_escreve_nem_fala_com_o_firmware() {
        // `--dry-run` e flag de primeira classe em todo comando que escreve, e
        // este escreve nas duas fronteiras.
        let bancada = Bancada::nova(
            ArquivosEmMemoria::novo().com(GRUB, ARMADA),
            FirmwareDeMentira::novo().respondendo("{fwbootmgr}", &fwbootmgr(Some(ALVO))),
        );

        executar(&bancada.contexto(true)).expect("o ensaio roda");

        assert_eq!(
            bancada.arquivos.conteudo_de(GRUB).as_deref(),
            Some(ARMADA),
            "o ensaio reescreveu o grub.cfg"
        );
        assert!(
            bancada.firmware.executados.borrow().is_empty(),
            "o ensaio mandou o bcdedit fazer alguma coisa"
        );
    }

    #[test]
    fn sem_arcaboot_o_comando_recusa_em_vez_de_dizer_que_desarmou() {
        // O `grub.cfg` mora no `ARCABOOT`. Sem ele nao ha o que desarmar, e
        // dizer "ok" seria mentir sobre um dispositivo que pode estar armado.
        let bancada = Bancada::com_discos(
            ArquivosEmMemoria::novo(),
            FirmwareDeMentira::novo().respondendo("{fwbootmgr}", &fwbootmgr(None)),
            DiscosDeMentira::com_volumes(vec![crate::duplos::volume(
                dispositivo::ARCAVAULT,
                'E',
                1000,
                500,
            )]),
        );

        assert!(matches!(
            executar(&bancada.contexto(false)).unwrap_err(),
            Erro::ParticaoAusente { .. }
        ));
    }

    #[test]
    fn sem_dispositivo_o_comando_recusa() {
        let bancada = Bancada::com_discos(
            ArquivosEmMemoria::novo(),
            FirmwareDeMentira::novo().respondendo("{fwbootmgr}", &fwbootmgr(None)),
            DiscosDeMentira::default(),
        );

        assert!(matches!(
            executar(&bancada.contexto(false)).unwrap_err(),
            Erro::DispositivoAusente
        ));
    }
}
