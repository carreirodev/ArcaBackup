//! A limpeza: o que tirar do disco antes, e se saiu depois (WPC-677, LP-1 a
//! LP-4).
//!
//! # O caso
//!
//! No `CARR`, em 07/12/2026, a sondagem mostrou `zfs_member` na linha do disco
//! inteiro `nvme0n1`, sobra de um Linux anterior ao Windows. Com ela o
//! Clonezilla parou duas vezes pedindo Enter e a imagem saiu reprovada
//! (WPC-673). A mao, no terminal do Clonezilla,
//! `wipefs --all --types zfs_member /dev/nvme0n1` apagou 16 bytes num ponto
//! so, o Windows subiu, e o backup seguinte saiu aprovado. O `arca clean` faz
//! o mesmo pela receita.
//!
//! # Puro, como o resto da raiz de `src/`
//!
//! Quem lê a sondagem e quem pergunta ao WMI e o comando
//! ([`crate::comandos::clean`]); quem le a sondagem nova na volta e o
//! `arca resultado`. Aqui so se julga o que eles leram, e e isso que deixa as
//! recusas e as tres respostas da volta terem teste sem dispositivo.

use crate::blkdev::{DiscoDaImagem, NomeDoDisco};
use crate::receita::{Disco, SOBRA_QUE_SE_TIRA};
use std::fmt;

/// Por que o `arca clean` nao tem o que armar, num disco que a sondagem
/// nomeou.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NadaATirar {
    /// A linha do disco inteiro nao traz sobra nenhuma: e o caso de todo disco
    /// com tabela de particao.
    SemSobra { disco: String },

    /// Ha sobra, e nao e a que foi medida. O `--types` da receita nao a
    /// alcancaria, e o `wipefs` sairia com exito sem ter apagado nada.
    OutraSobra { disco: String, sobra: String },
}

impl fmt::Display for NadaATirar {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NadaATirar::SemSobra { disco } => write!(
                f,
                "o disco {disco} nao tem sobra de outro sistema: nao ha o que tirar"
            ),
            NadaATirar::OutraSobra { disco, sobra } => write!(
                f,
                "o disco {disco} tem uma sobra de outro sistema ({sobra}), e o ARCA so sabe tirar {SOBRA_QUE_SE_TIRA}"
            ),
        }
    }
}

/// A sobra que o `arca clean` tira do disco que a sondagem nomeou, ou por que
/// nao ha o que tirar (LP-2).
///
/// Recebe o disco ja nomeado: a descoberta e a de sempre do §4.5, e a recusa
/// de um disco por determinar e dela. O que esta funcao acrescenta e a
/// pergunta de LP-2 — ha sobra, e e a que se sabe tirar?
pub fn julgar_o_alvo(achado: &NomeDoDisco) -> Result<&str, NadaATirar> {
    let disco = achado.disco.to_string();
    match achado.sobra.as_deref() {
        None => Err(NadaATirar::SemSobra { disco }),
        Some(sobra) if sobra == SOBRA_QUE_SE_TIRA => Ok(sobra),
        Some(sobra) => Err(NadaATirar::OutraSobra {
            disco,
            sobra: sobra.to_string(),
        }),
    }
}

/// O que fazer com uma sobra, dito onde ela e vista: no pre-voo do backup, na
/// recusa dele e na colheita da sondagem.
///
/// Manda o `arca clean` so para a sobra que ele tira. Para outra, a recusa
/// dele seria a resposta, e a tela mandaria a pessoa ate uma porta fechada.
pub fn como_tirar(sobra: &str) -> &'static str {
    if sobra == SOBRA_QUE_SE_TIRA {
        "Para tira-la, rode:  arca clean"
    } else {
        "Tire-a fora do ARCA e rode:  arca sondar"
    }
}

/// O que a sondagem nova, gravada pela propria receita, diz do disco limpo
/// (LP-3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Depois {
    /// O disco esta na lista, e a linha dele nao traz sobra.
    Saiu,

    /// O disco esta na lista, e a sobra continua na linha dele.
    Ficou { sobra: String },

    /// O disco nao esta na lista, ou nao ha lista: o `lsblk` falhou, ou a
    /// receita nao chegou a ele. Nao e "saiu": ninguem olhou.
    NaoSeSabe,
}

/// Julga pela sondagem nova, e nunca pelo texto do `wipefs`.
///
/// O `--no-act` do `wipefs` escreve a mesma frase "were erased" do comando de
/// verdade (medido no `CARR`, em 07/12/2026), e o codigo de saida dele diz
/// que ele rodou, e nao o que ficou no disco. O que fica no disco e o que o
/// `lsblk` le depois, pela mesma coluna que fez o `arca backup` recusar.
///
/// O disco e procurado **pelo nome que a receita gravou**, e nao pelo modelo:
/// e aquele nome que o `wipefs` recebeu.
pub fn julgar_depois(discos: Option<&[DiscoDaImagem]>, disco: &Disco) -> Depois {
    let Some(linha) = discos
        .unwrap_or_default()
        .iter()
        .find(|visto| visto.nome == disco.como_texto())
    else {
        return Depois::NaoSeSabe;
    };
    match &linha.sobra {
        None => Depois::Saiu,
        Some(sobra) => Depois::Ficou {
            sobra: sobra.clone(),
        },
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::blkdev::{Fonte, Lista, Origem, ler, nome_do_disco};

    /// O `blkdev.list` que a sondagem gravou no `CARR`, com a sobra no disco
    /// inteiro. Ver `recursos/capturas/PROVENIENCIA.md`.
    const COM_SOBRA: &str = include_str!(
        "../recursos/capturas/blkdev-list-da-sondagem-2026-12-07-disco-com-zfs-member.txt"
    );
    const MODELO_DO_CARR: &str = "SAMSUNG MZVLW256HEHP-000L2";

    fn da_sondagem(texto: &str) -> Lista {
        Lista {
            fonte: Fonte::Sondagem { quando: None },
            texto: texto.to_string(),
        }
    }

    fn achado(texto: &str) -> NomeDoDisco {
        nome_do_disco(MODELO_DO_CARR, &[da_sondagem(texto)]).expect("o modelo casa")
    }

    /// A mesma lista com a coluna da sobra em branco, como o `lsblk` a
    /// escreveria depois de o `wipefs` apagar.
    fn limpa() -> String {
        COM_SOBRA.replace("zfs_member", "          ")
    }

    #[test]
    fn a_sobra_do_carr_e_a_que_se_tira() {
        let achado = achado(COM_SOBRA);
        assert!(matches!(achado.origem, Origem::LidoDaSondagem { .. }));
        assert_eq!(julgar_o_alvo(&achado), Ok("zfs_member"));
    }

    #[test]
    fn sem_sobra_nao_ha_o_que_tirar() {
        assert_eq!(
            julgar_o_alvo(&achado(&limpa())),
            Err(NadaATirar::SemSobra {
                disco: "nvme0n1".to_string()
            })
        );
    }

    #[test]
    fn outra_sobra_e_recusada_porque_nao_foi_medida() {
        // `ext4` tem a largura de `zfs_member` com espacos, e o `FSTYPE` cai
        // na mesma coluna.
        let outra = COM_SOBRA.replace("zfs_member", "ext4      ");
        let recusa = julgar_o_alvo(&achado(&outra)).unwrap_err();

        assert_eq!(
            recusa,
            NadaATirar::OutraSobra {
                disco: "nvme0n1".to_string(),
                sobra: "ext4".to_string()
            }
        );
        assert!(recusa.to_string().contains("so sabe tirar zfs_member"));
    }

    #[test]
    fn o_conselho_so_manda_o_arca_clean_para_a_sobra_que_ele_tira() {
        assert!(como_tirar("zfs_member").contains("arca clean"));
        assert!(!como_tirar("ext4").contains("arca clean"));
        assert!(como_tirar("ext4").contains("arca sondar"));
    }

    #[test]
    fn a_sondagem_nova_sem_a_sobra_diz_que_saiu() {
        let disco = Disco::novo("nvme0n1").unwrap();
        assert_eq!(julgar_depois(Some(&ler(&limpa())), &disco), Depois::Saiu);
    }

    #[test]
    fn a_sondagem_nova_com_a_sobra_diz_que_ficou() {
        let disco = Disco::novo("nvme0n1").unwrap();
        assert_eq!(
            julgar_depois(Some(&ler(COM_SOBRA)), &disco),
            Depois::Ficou {
                sobra: "zfs_member".to_string()
            }
        );
    }

    #[test]
    fn sem_o_disco_na_lista_nao_se_diz_que_saiu() {
        // O `lsblk` que falha deixa a mensagem dele no `blkdev.list`, e o
        // parser devolve lista vazia: ninguem olhou o disco.
        let disco = Disco::novo("nvme0n1").unwrap();
        assert_eq!(
            julgar_depois(Some(&ler("lsblk: unknown column: X\n")), &disco),
            Depois::NaoSeSabe
        );
        assert_eq!(julgar_depois(None, &disco), Depois::NaoSeSabe);

        // E outro disco limpo nao vale pelo que foi limpo.
        let outro = Disco::novo("nvme1n1").unwrap();
        assert_eq!(
            julgar_depois(Some(&ler(&limpa())), &outro),
            Depois::NaoSeSabe
        );
    }
}
