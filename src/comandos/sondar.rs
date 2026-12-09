//! `arca sondar` — descobrir os discos desta maquina sem fazer backup nem
//! restauracao (E12, SD-1 a SD-6).
//!
//! # O buraco que ele fecha, em uma frase
//!
//! O §4.5 diz que o nome do disco no Linux sai do `blkdev.list` de dentro de
//! uma imagem. Um dispositivo recem-preparado **nao tem imagem**, logo nao tem
//! o nome, logo `arca backup` recusa — e `arca restore` e
//! `arca verify --completo` tambem. Nenhum dos tres comandos que armam
//! funcionava num dispositivo recem-nascido, e a saida que o `arca prepare`
//! oferecia era um backup pelo menu do Clonezilla: exatamente aquilo que este
//! app existe para nao precisar.
//!
//! A sondagem da uma **segunda fonte para o mesmo arquivo**, e ela nao depende
//! de imagem nenhuma. O parser nao muda: [`crate::blkdev`] continua sendo o
//! unico lugar que lê aquele formato.
//!
//! # Ele arma como os outros tres, e nao faz mais nada
//!
//! Desarma (C-1), imprime o que ja aconteceu, recusa o dispositivo partido
//! entre dois discos (C-10), pergunta, arma, avisa C-9 e reinicia. O que muda
//! e a receita: sem `ocs-sr`, sem `ocs-chkimg`, sem `savedisk` e sem
//! `restoredisk` — so `lsblk`, e nada e escrito fora do `ARCAVAULT`.
//!
//! # Por que ele nao lê imagem nenhuma antes de armar
//!
//! Os outros tres comandos enumeram o `ARCAVAULT` porque precisam julgar uma
//! imagem: B-3 recusa nome repetido, L-2 recusa residuo, R-1 lista o que ha.
//! A sondagem nao tem imagem por sujeito, e o dispositivo em que ela mais
//! importa **nao tem nenhuma**. Enumerar aqui seria trabalho cujo resultado
//! nao muda nada — e uma tela dizendo "Nenhuma imagem" logo antes de um
//! comando que existe para esse caso.
//!
//! O que ele **imprime** e o que a sondagem vai substituir, quando ha uma:
//! quem sonda pela segunda vez merece saber que a medicao anterior vai embora
//! (SD-4).
//!
//! # Ele apresenta o computador ao dispositivo (WPC-663)
//!
//! Desde a WPC-663 o dispositivo serve a varios computadores, e e aqui que um
//! computador passa a ser conhecido dele: o numero da placa-mae diz quem ele
//! e, o nome e perguntado (`Como chamar este computador neste dispositivo?`),
//! e a sondagem vai para a pasta dele, sem tocar na dos outros. Ver
//! [`crate::computador`] e o ADR-0030.
//!
//! A placa sem numero unico e recusada **antes** da pergunta, junto de C-10:
//! sem numero, a sondagem nao teria pasta que fosse so deste computador.
//!
//! # E cria a entrada de firmware que falta (WPC-664)
//!
//! A entrada `ARCA` mora na NVRAM de um computador, e ate a WPC-664 so o
//! `arca prepare` a criava — comecando por apagar o disco. Num segundo
//! computador, a entrada nao existia, e o unico jeito de cria-la custava as
//! imagens do primeiro. Agora o `sondar` lê o firmware antes da pergunta, diz
//! na tela que a entrada falta, e depois do sim a cria pelo mesmo codigo do
//! `prepare` ([`crate::entrada_de_firmware`]) antes de armar. Ver C-4 e o
//! ADR-0030.

use crate::app::Contexto;
use crate::armar;
use crate::blkdev;
use crate::computador::{self, Computador, NomeDoComputador, NumeroDaPlaca, SemNumeroUnico};
use crate::desarme;
use crate::dispositivo::{self, Dispositivo};
use crate::entrada_de_firmware::{self, EntradaCriada};
use crate::erro::{Erro, Resultado};
use crate::firmware;
use crate::formato::{dia_e_hora, gigabytes, linha};
use crate::prevoo;
use crate::receita::{Operacao, Pedido, Receita, Selo};
use crate::sondagem;

pub fn executar(contexto: &Contexto) -> Resultado<()> {
    let dispositivo = dispositivo::encontrar(contexto.discos)?;
    let raiz_do_vault = dispositivo.raiz_do_vault()?;
    let caminho_do_grub = dispositivo.caminho_do_grub()?;

    // A consulta ao WMI vem **antes** do desarme, no mesmo lugar que o
    // `arca backup` e o `arca restore` a fazem: se ela falhar depois do
    // desarme, o erro sobe antes do cabecalho e a noticia de que o desarme
    // aconteceu se perde. Custa uns 2 s, e a E12 nasceu sem ela (WPC-53).
    let discos = contexto.discos.discos_fisicos()?;

    // A pergunta pelo computador tambem vem antes do desarme, e pelo mesmo
    // motivo: e outra consulta ao WMI (WPC-663). A placa sem numero so e
    // recusada adiante, junto de C-10, depois do cabecalho que conta o
    // desarme.
    let do_windows = contexto.sistema.computador()?;
    let placa = NumeroDaPlaca::novo(&do_windows.numero_da_placa);
    let apresentados = computador::apresentados(contexto.arquivos, &raiz_do_vault)?;

    // A leitura acontece **antes** do desarme, e nao depois: e a sondagem
    // anterior, e e o que a tela vai dizer que sera substituido. Desarmar nao
    // toca no `ARCAVAULT`, entao a ordem nao muda o valor — muda o que se tem
    // em maos se o desarme falhar. So a deste computador: a dos outros fica
    // onde esta (WPC-663).
    let anterior = placa
        .as_ref()
        .ok()
        .and_then(|placa| sondagem::ler(contexto.arquivos, &raiz_do_vault, placa));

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

    // O que ja aconteceu, impresso antes de qualquer recusa poder cortar a
    // saida. E a armadilha que a revisao da E7 pegou no `arca backup`, que a
    // E9 cometeu de novo no `arca restore` e que a E11 ja escreveu certo.
    print!(
        "{}",
        montar_o_cabecalho(&Cabecalho {
            dispositivo: &dispositivo,
            placa: placa.as_ref(),
            apresentados: &apresentados,
            anterior: anterior.as_ref(),
            desarme: &desarme,
        })
    );

    // C-10, antes da pergunta: e sobre o **dispositivo**, e vale para toda
    // operacao que arma. A E12 nasceu sem ela, como a E9 tinha nascido — ver
    // [`crate::prevoo::julgar_o_dispositivo`] para o furo, e para a recusa
    // pela etiqueta do Windows, que morava aqui ate 09/12/2026 (WPC-693).
    prevoo::julgar_o_dispositivo(&dispositivo, &discos).map_err(Erro::PreVooRecusou)?;

    // A placa sem numero unico, tambem antes da pergunta e tambem no ensaio:
    // e uma recusa definitiva do computador, e nenhuma resposta a muda.
    let placa = placa.map_err(Erro::PlacaSemNumeroUnico)?;

    // A entrada de firmware deste computador, lida antes da pergunta: quem
    // responde `s` tem de saber que o firmware dele vai ganhar uma entrada
    // (WPC-664). A leitura e a mesma do `prepare`, e com ela a recusa de C-15
    // que nao deixa criar sobre uma listagem que o `bcdedit` recusou.
    let firmware_antes =
        entrada_de_firmware::ler_o_firmware_antes(contexto.firmware, contexto.registro)?;
    print!(
        "{}",
        montar_a_entrada_que_falta(&firmware_antes, contexto.dry_run)
    );

    if contexto.dry_run {
        print!("{}", ensaio_da_receita(&placa)?);
        return Ok(());
    }

    print!("{}", montar_o_que_vai_acontecer());

    let nome = perguntar_o_nome(contexto, &do_windows.nome, &placa, &apresentados)?;

    // SD-6: uma tecla, com o padrao no nao. Nao ha alvo a confirmar por
    // extenso — ver [`crate::confirmacao::perguntar_se_pode`].
    if !crate::confirmacao::perguntar_se_pode(contexto, "Reiniciar agora e sondar?")? {
        println!("Nada foi armado.\n");
        return Ok(());
    }

    // Faltando a entrada, ela nasce aqui, depois do sim e antes de gravar o
    // nome, pelo mesmo codigo do `prepare` (C-4, ADR-0017). Antes do nome
    // porque apresentar e as duas coisas (GLOSSARY.md): um `/copy` recusado
    // nao deixa o computador com nome e sem entrada. Havendo entrada, quem
    // cuida dela e o `armar`, que a migra e a reaponta como em todo comando
    // que arma — e que nao a tira da ordem permanente: uma entrada que o
    // ciclo de boot pos la fica onde esta (ADR-0009). Decidido em 06/12/2026,
    // na WPC-664.
    if firmware_antes.entrada_do_arca().is_none() {
        let criada = entrada_de_firmware::criar_a_entrada(
            contexto.firmware,
            dispositivo.letra_do_boot()?,
            &firmware_antes,
        )?;
        contexto.registro.info(format!(
            "entrada de firmware criada · {} · {}",
            criada.identificador,
            criada.alvo.como_bcdedit_escreve()
        ));
        print!("{}", montar_a_entrada_criada(&criada));
    }

    // O nome e gravado so depois do sim, e antes de armar. Quem responde nao
    // sai sem nada escrito; e um armar que falhe deixa o nome gravado, o que
    // nao custa nada: o proximo `arca sondar` o oferece como sugestao.
    let este = Computador {
        placa: placa.clone(),
        nome,
    };
    computador::gravar(contexto.arquivos, &raiz_do_vault, &este)?;

    let armado = armar::executar(
        contexto.arquivos,
        contexto.firmware,
        contexto.entropia,
        contexto.relogio,
        &armar::Pedir {
            dispositivo: &dispositivo,
            operacao: Operacao::Sondagem,
            // A sondagem nao opera sobre imagem nenhuma, e nao nomeia disco: o
            // `lsblk` olha todos. Quem cobra essa coerencia e `Receita::montar`.
            nome: None,
            disco: None,
            computador: &placa,
        },
    )?;

    contexto.registro.info(format!(
        "armada sondagem de `{}` · selo {} · desfecho em {}",
        este.nome, armado.selo, armado.pasta_do_desfecho
    ));

    print!("{}", montar_o_armado(&armado));

    // Armado e sem reiniciar, o proximo reinicio, seja qual for a causa, boota
    // no dispositivo e roda a sondagem. A tela diz as duas saidas.
    contexto.sistema.reiniciar().inspect_err(|_| {
        eprintln!(
            "\nO computador nao reiniciou, e o dispositivo ficou armado.\n\
             Reinicie para sondar, ou desfaca com:  arca desarmar"
        );
    })
}

/// O que o cabecalho do `arca sondar` mostra.
pub struct Cabecalho<'a> {
    pub dispositivo: &'a Dispositivo,

    /// O numero da placa deste computador, ou por que ele nao tem um.
    pub placa: Result<&'a NumeroDaPlaca, &'a SemNumeroUnico>,

    /// Os computadores ja apresentados ao dispositivo, este incluido se ja
    /// foi.
    pub apresentados: &'a [Computador],

    /// A sondagem deste computador que a de agora vai substituir.
    pub anterior: Option<&'a blkdev::Lista>,

    pub desarme: &'a Option<desarme::Desarme>,
}

/// O dispositivo, o desarme, este computador e o que ha de sondagem dele.
///
/// # O que saiu na WPC-670 (08/12/2026)
///
/// O numero da placa ao lado do nome — e um UUID que ninguem reconhece de
/// relance, e o computador continua sendo achado por ele, e nunca pelo nome
/// (WPC-663) —; a linha dos outros computadores, que dizia que as sondagens
/// deles ficavam como estavam; e a linha "nenhuma · esta sera a primeira",
/// que nao muda nada para quem sonda pela primeira vez.
pub fn montar_o_cabecalho(cabecalho: &Cabecalho) -> String {
    let Cabecalho {
        dispositivo,
        placa,
        apresentados,
        anterior,
        desarme,
    } = cabecalho;

    let mut saida = format!(
        "\nDispositivo ARCA: {} ({}) · {} livres\n\n",
        dispositivo::ARCAVAULT,
        dispositivo
            .vault
            .letra
            .map_or("sem letra".to_string(), |letra| format!("{letra}:")),
        gigabytes(dispositivo.vault.livre_bytes)
    );

    saida.push_str(&desarme::linha_do_desarme(desarme.as_ref()));

    let este = placa
        .ok()
        .and_then(|placa| apresentados.iter().find(|outro| outro.placa == *placa));
    saida.push_str(&linha(
        "Este computador",
        &match (placa, este) {
            (Ok(_), Some(este)) => este.nome.to_string(),
            (Ok(_), None) => "novo neste dispositivo".to_string(),
            (Err(_), _) => "sem numero unico na placa-mae".to_string(),
        },
    ));

    // SD-4 dito na tela, e nao so no ADR: a pasta deste computador e uma so, e
    // a sondagem nova escreve por cima da anterior dele. Quem sonda pela
    // segunda vez merece ler isso antes, e nao descobrir depois que a medicao
    // de ontem sumiu.
    if let Some(lista) = anterior {
        let quando = match &lista.fonte {
            blkdev::Fonte::Sondagem { quando } => *quando,
            blkdev::Fonte::Imagem(_) => None,
        };
        saida.push_str(&linha(
            "Sondagem anterior",
            &format!("{} · sera substituida", dia_e_hora(quando)),
        ));
    }

    saida
}

/// Pergunta como chamar este computador no dispositivo, ate ter um nome que
/// sirva (WPC-663).
///
/// # A sugestao, e quando ela some
///
/// Na primeira vez a sugestao e o nome do Windows; depois, o nome que ja esta
/// gravado — Enter mantem, e digitar outro troca. Uma sugestao que seria
/// recusada (o nome do Windows ja e de outro computador, ou tem um caractere
/// que nao vale) **nao e oferecida**, e a tela diz por que.
///
/// Isso e o que faz o laco terminar com o `stdin` fechado, que devolve linha
/// vazia para sempre: com sugestao, a linha vazia a aceita; sem sugestao, ela
/// desiste com [`Erro::ComputadorSemNome`]. Um nome digitado e recusado
/// pergunta de novo, que e o que o criterio pede.
pub fn perguntar_o_nome(
    contexto: &Contexto,
    nome_do_windows: &str,
    placa: &NumeroDaPlaca,
    apresentados: &[Computador],
) -> Resultado<NomeDoComputador> {
    use std::io::Write;

    let candidata = apresentados
        .iter()
        .find(|este| este.placa == *placa)
        .map_or_else(|| nome_do_windows.to_string(), |este| este.nome.to_string());

    let sugestao = match computador::julgar_o_nome(&candidata, placa, apresentados) {
        Ok(nome) => Some(nome),
        Err(recusa) => {
            println!("\n`{candidata}` nao serve de nome: {recusa}.");
            None
        }
    };

    loop {
        match &sugestao {
            Some(nome) => print!("\nComo chamar este computador neste dispositivo? [{nome}]: "),
            None => print!("\nComo chamar este computador neste dispositivo?: "),
        }
        let _ = std::io::stdout().flush();

        let digitado = contexto.console.ler_linha()?;
        println!();

        if digitado.trim().is_empty() {
            return sugestao.clone().ok_or(Erro::ComputadorSemNome);
        }

        match computador::julgar_o_nome(&digitado, placa, apresentados) {
            Ok(nome) => return Ok(nome),
            Err(recusa) => println!("Nome recusado: {recusa}. Digite outro."),
        }
    }
}

/// A linha que avisa, antes da pergunta, que este computador nao tem a
/// entrada `ARCA` e vai ganha-la. Vazia quando a entrada existe.
///
/// So aparece quando falta, e e de proposito: num computador que ja tem a
/// entrada nada muda no firmware alem do que todo armar faz, e uma linha
/// dizendo "ja existe" seria ruido antes de uma pergunta que importa.
///
/// Ela nasce antes de armar e fora da ordem permanente (C-4, C-5); desde a
/// WPC-670 (08/12/2026) a tela diz so que falta e que sera criada.
pub fn montar_a_entrada_que_falta(antes: &firmware::Leitura, ensaio: bool) -> String {
    if antes.entrada_do_arca().is_some() {
        return String::new();
    }
    linha(
        "Entrada de boot",
        if ensaio {
            "falta · o ensaio nao a cria"
        } else {
            "falta · sera criada"
        },
    )
}

/// A linha que diz que a entrada nasceu.
///
/// O rotulo nao e o de [`armar::montar_as_linhas`], que vem logo abaixo e
/// tambem fala da entrada: aqui e o que o `sondar` criou, la e o que o armar
/// conferiu, e dois "Entrada de boot" seguidos pareceriam repeticao. O
/// GUID e o `partition=` que a releitura mostrou vao para o `arca.log`, e sairam
/// da tela na WPC-670 (08/12/2026).
pub fn montar_a_entrada_criada(_criada: &EntradaCriada) -> String {
    linha("Entrada criada", "ok")
}

/// O que a sondagem faz, dito antes da pergunta.
///
/// # Ela e a mais barata das quatro operacoes, e a tela diz isso
///
/// Nao ha `ocs-sr`: nao ha `savedisk`, nao ha `restoredisk`, e nada e escrito
/// fora do `ARCAVAULT`. O pior caso e a maquina parar num menu, que e chato e
/// nao destroi nada. O que ela produz e o nome que o Linux da ao disco desta
/// maquina (`nvme0n1`), que o Windows nao conhece e sem o qual o
/// `arca backup` recusa (§4.5).
///
/// WPC-670, 08/12/2026: a tela diz o que acontece e o que a pessoa faz —
/// salvar o que esta aberto. O `lsblk`, a pasta de cada computador e o §4.5
/// moram aqui.
///
/// **O que a tela nao diz e quanto tempo leva**, e a ausencia e deliberada: o
/// custo de um boot do Clonezilla isolado nao esta medido neste repositorio —
/// toda execucao anterior tinha uma operacao longa depois dele —, e esta etapa
/// existe, entre outras coisas, para medi-lo. Pôr aqui um palpite seria
/// exatamente o que o §3.5 do PRD conta ter custado caro cinco vezes.
pub fn montar_o_que_vai_acontecer() -> &'static str {
    concat!(
        "\nA sondagem so lista os discos: nao faz backup nem restauracao.\n",
        "O computador reinicia e volta ao Windows sozinho. Salve o que estiver aberto.\n"
    )
}

/// O que se imprime depois de armado, com o aviso de C-9 no fim.
///
/// As linhas do meio sao as mesmas dos outros tres comandos que armam —
/// [`armar::montar_as_linhas`]. O fim, com o `arca resultado`, vem de
/// [`armar::montar_o_fim`]; ate a WPC-670 este comando repetia ali o
/// `arca resultado` e acrescentava que o `arca backup` passaria a achar o
/// disco sozinho, o que a tela do `arca resultado` ja diz na hora certa.
pub fn montar_o_armado(armado: &armar::Armado) -> String {
    let mut saida = String::from("\n");
    saida.push_str(&armar::montar_as_linhas(armado));
    saida.push_str(armar::montar_o_que_vem_pela_frente());
    saida.push_str(armar::montar_o_fim(Operacao::Sondagem));
    saida
}

/// A receita inteira, so no `--dry-run`.
///
/// As flags do `lsblk` sao reconstrucao, e nao transcricao: ha o formato do
/// arquivo que se quer produzir — o `blkdev.list` de dentro das imagens — e
/// nao a linha de comando que o produziu, que mora nos scripts do Clonezilla.
/// Uma flag recusada vira `ARCA_PROBE=FALHOU`, e a mensagem do `lsblk` fica
/// dentro do proprio `blkdev.list`. Ate a WPC-670 o ensaio dizia isso na tela;
/// desde 08/12/2026 mostra so a receita.
fn ensaio_da_receita(placa: &NumeroDaPlaca) -> Resultado<String> {
    // O selo de verdade nasce ao armar. Este e de ensaio, e a saida o diz.
    let receita = Receita::montar(&Pedido {
        operacao: Operacao::Sondagem,
        nome: None,
        disco: None,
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
    use crate::blkdev::{Fonte, Lista};
    use crate::duplos::{
        ArquivosEmMemoria, ConsoleDeMentira, DiscosDeMentira, EntropiaDeMentira, FirmwareDeMentira,
        PLACA_DO_NOTE, PLACA_DO_WPC, ParticionadorDeMentira, RelogioParado, SistemaDeMentira,
        momento,
    };
    use crate::portas::{DiscoFisico, TipoDeMidia};
    use crate::prevoo::RecusaDoPreVoo;
    use crate::registro::Registro;

    fn dispositivo_conectado() -> Dispositivo {
        dispositivo::encontrar(&DiscosDeMentira::com_dispositivo()).unwrap()
    }

    /// O `blkdev.list` como a sondagem o grava.
    const DA_SONDAGEM: &str = concat!(
        "KNAME     NAME          SIZE TYPE FSTYPE   MOUNTPOINT                           MODEL\n",
        "sda       sda         238.5G disk                                               KGSSE100256\n",
        "nvme0n1   nvme0n1     465.8G disk                                               KINGSTON SNV3S500G\n",
    );

    fn caminho_do_grub() -> std::path::PathBuf {
        std::path::PathBuf::from(r"F:\boot\grub\grub.cfg")
    }

    fn wpc() -> Computador {
        Computador {
            placa: NumeroDaPlaca::novo(PLACA_DO_WPC).unwrap(),
            nome: NomeDoComputador::novo("WPC").unwrap(),
        }
    }

    fn note() -> Computador {
        Computador {
            placa: NumeroDaPlaca::novo(PLACA_DO_NOTE).unwrap(),
            nome: NomeDoComputador::novo("NOTE-TRABALHO").unwrap(),
        }
    }

    /// O cabecalho do `WPC`, com os apresentados e a sondagem anterior dados.
    fn cabecalho_do_wpc(apresentados: &[Computador], anterior: Option<&Lista>) -> String {
        let dispositivo = dispositivo_conectado();
        let placa = NumeroDaPlaca::novo(PLACA_DO_WPC).unwrap();
        montar_o_cabecalho(&Cabecalho {
            dispositivo: &dispositivo,
            placa: Ok(&placa),
            apresentados,
            anterior,
            desarme: &None,
        })
    }

    #[test]
    fn sem_sondagem_anterior_nao_ha_linha_sobre_ela() {
        // Ate a WPC-670 a tela dizia "nenhuma · esta sera a primeira", que
        // nao muda nada para quem sonda pela primeira vez.
        let saida = cabecalho_do_wpc(&[], None);

        assert!(!saida.contains("Sondagem anterior"), "{saida}");
        assert!(!saida.contains("substituida"), "{saida}");
    }

    #[test]
    fn havendo_sondagem_anterior_a_tela_avisa_que_ela_vai_embora() {
        // SD-4 na tela. A pasta deste computador e uma so, e a segunda
        // sondagem dele escreve por cima; quem sonda de novo tem de ler isso
        // **antes**, e nao descobrir depois que a medicao de ontem sumiu.
        let anterior = Lista {
            fonte: Fonte::Sondagem {
                quando: Some(momento("2026-08-23T21:14:07")),
            },
            texto: DA_SONDAGEM.to_string(),
        };

        let saida = cabecalho_do_wpc(&[wpc()], Some(&anterior));

        assert!(
            saida.contains(&linha(
                "Sondagem anterior",
                "23/08 21:14 · sera substituida"
            )),
            "{saida}"
        );
    }

    #[test]
    fn a_tela_diz_o_nome_deste_computador_sem_o_numero_da_placa() {
        // Achado pelo numero da placa, e nao pelo nome do Windows (WPC-663).
        // Desde a WPC-670 a tela mostra so o nome: o UUID e os outros
        // computadores sairam.
        let saida = cabecalho_do_wpc(&[note(), wpc()], None);

        assert!(saida.contains(&linha("Este computador", "WPC")), "{saida}");
        assert!(!saida.contains(PLACA_DO_WPC), "{saida}");
        assert!(!saida.contains("NOTE-TRABALHO"), "{saida}");
    }

    #[test]
    fn um_computador_novo_aparece_como_novo() {
        let saida = cabecalho_do_wpc(&[note()], None);

        assert!(
            saida.contains(&linha("Este computador", "novo neste dispositivo")),
            "{saida}"
        );
    }

    #[test]
    fn a_tela_de_antes_da_pergunta_diz_o_que_a_sondagem_nao_faz() {
        // O que separa esta operacao das outras tres e o que ela **nao** faz,
        // e e isso que decide se alguem aperta `s`.
        let saida = montar_o_que_vai_acontecer();

        assert!(saida.contains("nao faz backup nem restauracao"), "{saida}");
        assert!(saida.contains("reinicia"), "o custo real esta dito");
        assert!(saida.contains("Salve o que estiver aberto"), "{saida}");
        // SD-1, na forma da WPC-671: a sondagem volta ao Windows, e nao
        // desliga.
        assert!(saida.contains("volta ao Windows sozinho"), "{saida}");
        assert!(!saida.contains("desliga"), "{saida}");
        // WPC-670: nada do funcionamento interno, e nada em caixa alta.
        for vazamento in ["lsblk", "§", "ARCAVAULT", "LINUX", "NAO"] {
            assert!(!saida.contains(vazamento), "vazou `{vazamento}`: {saida}");
        }
    }

    #[test]
    fn a_tela_nao_promete_tempo_nenhum() {
        // O custo de um boot do Clonezilla isolado nao esta medido neste
        // repositorio, e esta etapa existe para medi-lo. Um `~2 minutos` aqui
        // seria palpite vestido de medicao — o padrao que o §3.5 do PRD conta
        // ter custado caro cinco vezes.
        let saida = montar_o_que_vai_acontecer();

        for palpite in ["minuto", "segundo", "min ", " s.", "demora"] {
            assert!(
                !saida.contains(palpite),
                "a tela promete tempo (`{palpite}`): {saida}"
            );
        }
    }

    #[test]
    fn o_ensaio_imprime_a_receita_e_diz_que_o_selo_e_de_mentira() {
        let saida = ensaio_da_receita(&wpc().placa).unwrap();

        assert!(saida.contains("lsblk"), "{saida}");
        assert!(saida.contains("ARCA_PROBE=OK"), "{saida}");
        assert!(saida.contains("ARCA_PROBE=FALHOU"), "{saida}");
        assert!(saida.contains("0000000000000000"), "{saida}");
        assert!(saida.contains("de ensaio"), "{saida}");
    }

    #[test]
    fn o_ensaio_mostra_a_receita_sem_explicar_as_flags() {
        // A E12 estreou a distincao: das outras receitas ha a linha de comando
        // que rodou, e desta ha so o resultado que se quer reproduzir. Ate a
        // WPC-670 (08/12/2026) o ensaio dizia isso na tela; desde entao a
        // distincao mora no `///` de `ensaio_da_receita`.
        let saida = ensaio_da_receita(&wpc().placa).unwrap();

        assert!(!saida.contains("RECONSTRUCAO"), "{saida}");
        assert!(!saida.contains("blkdev.list para"), "{saida}");
    }

    #[test]
    fn a_receita_do_ensaio_nao_chama_nada_do_clonezilla() {
        // SD-1, e e o que torna esta a operacao mais barata do projeto: sem
        // `ocs-sr` nao ha `savedisk` nem `restoredisk`, e nada e escrito fora
        // do `ARCAVAULT`.
        let saida = ensaio_da_receita(&wpc().placa).unwrap();

        for programa in ["ocs-sr", "ocs-chkimg", "savedisk", "restoredisk"] {
            assert!(
                !saida.contains(programa),
                "a receita da sondagem chama `{programa}`: {saida}"
            );
        }
    }

    #[test]
    fn o_armado_manda_colher_e_diz_o_que_vem_depois() {
        // A sondagem so vale se alguem colher: o `blkdev.list` fica no
        // dispositivo, e quem encerra o job e o `arca resultado`.
        let armado = armar::Armado {
            caminho_do_estado: std::path::PathBuf::from(r"F:\arca\estado.json"),
            caminho_do_grub: caminho_do_grub(),
            selo: Selo::novo("a3f1c9e07b2d4856").unwrap(),
            entrada: armar::Entrada::JaEraDoArca,
            identificador: "{f4057bd0-65a4-11f1-b0f1-aa4ed9bd2b34}".to_string(),
            alvo: crate::firmware::Alvo::ParticaoComLetra('F'),
            caminho_do_desfecho: std::path::PathBuf::from(format!(
                r"E:\ARCA-LOGS\sondagem-{PLACA_DO_WPC}\arca-fim.txt"
            )),
            pasta_do_desfecho: format!("sondagem-{PLACA_DO_WPC}"),
        };

        let saida = montar_o_armado(&armado);

        assert!(saida.contains("arca resultado"), "{saida}");
        assert!(
            saida.contains(armar::montar_o_fim(Operacao::Sondagem)),
            "C-9: {saida}"
        );
        assert!(
            saida.ends_with(armar::montar_o_fim(Operacao::Sondagem)),
            "{saida}"
        );
    }

    // ─────────────────────────── o comando inteiro ───────────────────────────

    const GRUB_INERTE: &str = include_str!("../../recursos/capturas/grub-inerte-arcaboot.cfg");

    /// O `bcdedit` desta maquina, com o `{fwbootmgr}` modelado: o comando
    /// desarma e depois arma, e as duas escritas caem no mesmo lugar.
    const FIRMWARE_PT: &str = include_str!("../../recursos/capturas/bcdedit-enum-firmware-pt.txt");

    struct Bancada {
        arquivos: ArquivosEmMemoria,
        discos: DiscosDeMentira,
        firmware: FirmwareDeMentira,
        relogio: RelogioParado,
        sistema: SistemaDeMentira,
        entropia: EntropiaDeMentira,
        console: ConsoleDeMentira,

        /// O `Contexto` e um so, e a porta vem junto mesmo sem uso aqui.
        particionador: ParticionadorDeMentira,
        registro: Registro,
    }

    impl Bancada {
        /// O dispositivo com os discos pedidos, o `grub.cfg` inerte, e alguem
        /// que aceita o nome sugerido com Enter (WPC-663) e responde **sim** a
        /// pergunta de SD-6. Com o sim dado, a unica
        /// coisa que pode separar o comando de armar e a recusa.
        fn com_discos(discos: Vec<DiscoFisico>) -> Bancada {
            Bancada {
                arquivos: ArquivosEmMemoria::novo().com(r"R:\boot\grub\grub.cfg", GRUB_INERTE),
                discos: DiscosDeMentira::com_dispositivo().com_discos(discos),
                firmware: FirmwareDeMentira::novo()
                    .respondendo("firmware", FIRMWARE_PT)
                    .modelando_o_fwbootmgr(&["{bootmgr}"]),
                relogio: RelogioParado::em("2026-09-28T10:30:00"),
                sistema: SistemaDeMentira::novo(),
                entropia: EntropiaDeMentira::com(&[0xa3, 0xf1, 0xc9, 0xe0, 0x7b, 0x2d, 0x48, 0x56]),
                console: ConsoleDeMentira::respondendo(&["", "s"]),
                particionador: ParticionadorDeMentira::desta_mesa(),
                registro: Registro::em(
                    std::env::temp_dir().join(format!(
                        "arca-sondar-{}-{:?}",
                        std::process::id(),
                        std::thread::current().id()
                    )),
                    Box::new(RelogioDoSistema),
                ),
            }
        }

        fn contexto(&self) -> Contexto<'_> {
            Contexto {
                dry_run: false,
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

        /// O mesmo contexto, com `--dry-run`.
        fn ensaio(&self) -> Contexto<'_> {
            Contexto {
                dry_run: true,
                ..self.contexto()
            }
        }

        /// O que "recusou sem armar nada" quer dizer, uma coisa por linha.
        ///
        /// O desarmar de C-1 escreve no firmware e tem de escrever: ele vem
        /// antes de qualquer recusa. O que nao pode e uma escrita que **arme**.
        fn nada_foi_armado(&self) {
            assert_eq!(
                self.console.lidas.get(),
                0,
                "fez a pergunta antes de saber que ia recusar"
            );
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
            assert_eq!(self.sistema.reinicios(), 0, "reiniciou");
        }
    }

    impl Drop for Bancada {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(self.registro.caminho().parent().unwrap());
        }
    }

    /// Dois dispositivos meio prontos: o `ARCAVAULT` (`E:`) no disco desta
    /// mesa, e o `ARCABOOT` (`R:`) sozinho num outro.
    fn discos_partidos() -> Vec<DiscoFisico> {
        let mut discos = crate::duplos::discos_desta_mesa();
        discos[1].letras = vec!['E'];
        discos.push(DiscoFisico {
            indice: 2,
            modelo: "OUTRO SSD".to_string(),
            tamanho_bytes: 1_000,
            medida: None,
            em_uso_bytes: 0,
            tipo_de_midia: TipoDeMidia::DiscoExterno,
            letras: vec!['R'],
        });
        discos
    }

    #[test]
    fn o_sondar_recusa_o_dispositivo_partido_antes_da_pergunta() {
        // C-10, que a E12 nasceu sem (WPC-53, 28/09/2026). Com dois
        // dispositivos meio prontos na mesa — o `ARCAVAULT` num, o `ARCABOOT`
        // noutro —, cada rotulo aparece uma vez e `dispositivo::encontrar`
        // passa. O `estado.json` iria para um e o `arca-fim.txt` da sondagem
        // para o outro, e a colheita procuraria o desfecho no lugar errado.
        let bancada = Bancada::com_discos(discos_partidos());

        let erro = executar(&bancada.contexto()).unwrap_err();

        assert!(
            matches!(
                erro,
                Erro::PreVooRecusou(RecusaDoPreVoo::DispositivoPartido {
                    vault: 'E',
                    boot: 'R'
                })
            ),
            "veio {erro}"
        );
        bancada.nada_foi_armado();
    }

    /// Os discos desta mesa, com o do dispositivo etiquetado pelo Windows
    /// como `Removable Media`.
    #[test]
    fn o_sondar_arma_num_dispositivo_que_o_windows_chama_de_midia_removivel() {
        // Ate 09/12/2026 (WPC-693) este teste cobrava a recusa antes da
        // pergunta (WPC-53). A etiqueta nunca teve medicao por tras, e um
        // pendrive preparado e um dispositivo: quem julga e a releitura do
        // `armar`, e aqui o firmware do duplo grava.
        let bancada = Bancada::com_discos(crate::duplos::discos_desta_mesa_com_midia_removivel());

        executar(&bancada.contexto()).expect("arma e reinicia");

        assert!(
            bancada
                .arquivos
                .conteudo_de(r"R:\arca\estado.json")
                .is_some_and(|estado| estado.contains("\"situacao\": \"armado\""))
        );
        assert!(
            bancada
                .firmware
                .executados()
                .iter()
                .any(|argumentos| argumentos.contains(&"bootsequence".to_string())),
            "nao marcou o boot unico"
        );
        assert_eq!(bancada.sistema.reinicios(), 1);
    }

    #[test]
    fn o_ensaio_do_sondar_passa_com_midia_removivel() {
        let bancada = Bancada::com_discos(crate::duplos::discos_desta_mesa_com_midia_removivel());

        executar(&bancada.ensaio()).expect("ensaia");

        assert!(
            bancada.firmware.executados().is_empty(),
            "o ensaio escreveu no firmware: {:?}",
            bancada.firmware.executados()
        );
        assert_eq!(bancada.sistema.reinicios(), 0);
    }

    #[test]
    fn o_ensaio_do_sondar_tambem_recusa_o_dispositivo_partido() {
        // O `--dry-run` mostra o que o comando faria, e com o dispositivo
        // partido ele recusaria. Um ensaio que imprimisse a receita diria que
        // a sondagem ia armar, e ela nao ia. Decidido em 28/09/2026 (WPC-53),
        // igual ao `arca backup` e ao `arca restore`.
        let bancada = Bancada::com_discos(discos_partidos());

        let erro = executar(&bancada.ensaio()).unwrap_err();

        assert!(
            matches!(
                erro,
                Erro::PreVooRecusou(RecusaDoPreVoo::DispositivoPartido {
                    vault: 'E',
                    boot: 'R'
                })
            ),
            "veio {erro}"
        );
        // O ensaio nao desarma: nem o `/deletevalue` de C-1 chega ao firmware.
        assert!(
            bancada.firmware.executados().is_empty(),
            "o ensaio escreveu no firmware: {:?}",
            bancada.firmware.executados()
        );
        bancada.nada_foi_armado();
    }

    #[test]
    fn com_o_sim_o_sondar_arma_e_so_entao_reinicia() {
        // O controle das recusas acima: sem ele, um `sondar` que
        // recusasse sempre passaria nelas. O dispositivo desta mesa tem os
        // dois rotulos no mesmo disco externo, e passa.
        let bancada = Bancada::com_discos(crate::duplos::discos_desta_mesa());

        executar(&bancada.contexto()).expect("arma e reinicia");

        let estado = bancada
            .arquivos
            .conteudo_de(r"R:\arca\estado.json")
            .expect("estado gravado");
        assert!(estado.contains("\"situacao\": \"armado\""), "{estado}");

        let grub = bancada
            .arquivos
            .conteudo_de(r"R:\boot\grub\grub.cfg")
            .expect("grub gravado");
        assert!(grub.contains("ARCA_PROBE"), "{grub}");

        assert!(
            bancada
                .firmware
                .executados()
                .iter()
                .any(|argumentos| argumentos.contains(&"bootsequence".to_string())),
            "nao marcou o boot unico"
        );
        assert_eq!(bancada.sistema.reinicios(), 1);
    }

    // ─────────────── apresentar o computador (WPC-663) ───────────────

    /// A pasta da sondagem de um computador dos duplos, do lado Windows.
    fn pasta_de(placa: &str) -> String {
        format!(r"E:\ARCA-LOGS\sondagem-{placa}")
    }

    fn nome_gravado(bancada: &Bancada, placa: &str) -> Option<String> {
        bancada
            .arquivos
            .conteudo_de(format!(r"{}\computador.txt", pasta_de(placa)))
    }

    #[test]
    fn o_enter_aceita_o_nome_do_windows_e_a_sondagem_vai_para_a_pasta_do_computador() {
        let bancada = Bancada::com_discos(crate::duplos::discos_desta_mesa());

        executar(&bancada.contexto()).expect("arma e reinicia");

        // O nome do Windows, aceito com Enter, gravado na pasta achada pelo
        // numero da placa.
        assert_eq!(
            nome_gravado(&bancada, PLACA_DO_WPC).as_deref(),
            Some("WPC\n")
        );

        // A receita grava ali, e o estado diz de quem e a sondagem — e por ele
        // que o `arca status` e o `arca resultado` acham o desfecho.
        let grub = bancada
            .arquivos
            .conteudo_de(r"R:\boot\grub\grub.cfg")
            .unwrap();
        assert!(
            grub.contains(&format!("ARCA-LOGS/sondagem-{PLACA_DO_WPC}/blkdev.list")),
            "{grub}"
        );
        let estado = bancada
            .arquivos
            .conteudo_de(r"R:\arca\estado.json")
            .unwrap();
        assert!(
            estado.contains(&format!("\"computador\": \"{PLACA_DO_WPC}\"")),
            "{estado}"
        );
    }

    #[test]
    fn o_nome_de_outro_computador_e_recusado_e_o_usuario_digita_outro() {
        // O `WPC` ja esta apresentado. No `NOTE-TRABALHO`, quem digita `wpc`
        // ouve que o nome e de outro computador, e a pergunta volta.
        let mut bancada = Bancada::com_discos(crate::duplos::discos_desta_mesa());
        bancada.arquivos = std::mem::take(&mut bancada.arquivos)
            .com(
                format!(r"{}\computador.txt", pasta_de(PLACA_DO_WPC)),
                "WPC\n",
            )
            .com(
                format!(r"{}\blkdev.list", pasta_de(PLACA_DO_WPC)),
                DA_SONDAGEM,
            );
        bancada.sistema = SistemaDeMentira::novo().no_computador(PLACA_DO_NOTE, "NOTE-TRABALHO");
        bancada.console = ConsoleDeMentira::respondendo(&["wpc", "NOTE", "s"]);

        executar(&bancada.contexto()).expect("arma com o segundo nome");

        assert_eq!(bancada.console.lidas.get(), 3, "a pergunta voltou uma vez");
        assert_eq!(
            nome_gravado(&bancada, PLACA_DO_NOTE).as_deref(),
            Some("NOTE\n")
        );
        // E o do `WPC` continua como estava, com a sondagem dele.
        assert_eq!(
            nome_gravado(&bancada, PLACA_DO_WPC).as_deref(),
            Some("WPC\n")
        );
        assert_eq!(
            bancada
                .arquivos
                .conteudo_de(format!(r"{}\blkdev.list", pasta_de(PLACA_DO_WPC)))
                .as_deref(),
            Some(DA_SONDAGEM)
        );
    }

    #[test]
    fn depois_de_sondar_em_dois_computadores_o_dispositivo_conhece_os_dois() {
        // O `WPC` primeiro e o `NOTE-TRABALHO` depois, no mesmo dispositivo. A
        // receita do segundo grava na pasta dele, e a do primeiro fica: com a
        // pasta fixa de antes, ela seria truncada (ADR-0030).
        let mut bancada = Bancada::com_discos(crate::duplos::discos_desta_mesa());
        bancada.console = ConsoleDeMentira::respondendo(&["", "s", "", "s"]);
        executar(&bancada.contexto()).expect("sonda o WPC");

        bancada.sistema = SistemaDeMentira::novo().no_computador(PLACA_DO_NOTE, "NOTE-TRABALHO");
        executar(&bancada.contexto()).expect("sonda o NOTE-TRABALHO");

        let apresentados =
            computador::apresentados(&bancada.arquivos, std::path::Path::new(r"E:\")).unwrap();
        let nomes: Vec<&str> = apresentados.iter().map(|c| c.nome.como_texto()).collect();
        assert_eq!(apresentados.len(), 2, "{nomes:?}");
        assert!(
            nomes.contains(&"WPC") && nomes.contains(&"NOTE-TRABALHO"),
            "{nomes:?}"
        );

        let grub = bancada
            .arquivos
            .conteudo_de(r"R:\boot\grub\grub.cfg")
            .unwrap();
        assert!(
            grub.contains(&format!("sondagem-{PLACA_DO_NOTE}")),
            "{grub}"
        );
        assert!(
            !grub.contains(&format!("sondagem-{PLACA_DO_WPC}")),
            "{grub}"
        );
    }

    #[test]
    fn sondar_de_novo_mantem_o_nome_com_enter_e_permite_troca_lo() {
        // Na segunda vez a sugestao e o nome gravado, e nao o do Windows.
        let mut bancada = Bancada::com_discos(crate::duplos::discos_desta_mesa());
        bancada.arquivos = std::mem::take(&mut bancada.arquivos).com(
            format!(r"{}\computador.txt", pasta_de(PLACA_DO_WPC)),
            "CASA\n",
        );
        bancada.console = ConsoleDeMentira::respondendo(&["", "s", "ESCRITORIO", "s"]);

        executar(&bancada.contexto()).expect("mantem");
        assert_eq!(
            nome_gravado(&bancada, PLACA_DO_WPC).as_deref(),
            Some("CASA\n")
        );

        executar(&bancada.contexto()).expect("troca");
        assert_eq!(
            nome_gravado(&bancada, PLACA_DO_WPC).as_deref(),
            Some("ESCRITORIO\n")
        );
    }

    #[test]
    fn a_placa_sem_numero_unico_e_recusada_antes_da_pergunta() {
        let mut bancada = Bancada::com_discos(crate::duplos::discos_desta_mesa());
        bancada.sistema =
            SistemaDeMentira::novo().no_computador("00000000-0000-0000-0000-000000000000", "PC");

        let erro = executar(&bancada.contexto()).unwrap_err();

        assert!(
            matches!(
                erro,
                Erro::PlacaSemNumeroUnico(SemNumeroUnico::Enchimento { .. })
            ),
            "veio {erro}"
        );
        assert!(erro.to_string().contains("numero unico"), "{erro}");
        bancada.nada_foi_armado();
        assert!(
            bancada
                .arquivos
                .escritos()
                .iter()
                .all(|caminho| !caminho.to_string_lossy().contains("computador.txt")),
            "gravou nome de um computador recusado"
        );
    }

    #[test]
    fn o_ensaio_tambem_recusa_a_placa_sem_numero() {
        let mut bancada = Bancada::com_discos(crate::duplos::discos_desta_mesa());
        bancada.sistema = SistemaDeMentira::novo().no_computador("", "PC");

        let erro = executar(&bancada.ensaio()).unwrap_err();

        assert!(
            matches!(erro, Erro::PlacaSemNumeroUnico(SemNumeroUnico::Vazio)),
            "veio {erro}"
        );
    }

    // ─────────── a entrada de firmware que falta (WPC-664) ───────────

    /// O identificador que o `/copy` do duplo devolve num computador novo.
    const GUID_NOVO: &str = "{2b7e1d44-93c0-11f1-8a12-5c879c3e0a61}";

    use crate::duplos::firmware_sem_a_entrada;

    impl Bancada {
        /// A mesma bancada num computador sem entrada `ARCA`, com o `/copy`
        /// do duplo criando `GUID_NOVO`.
        fn num_computador_novo(mut self) -> Bancada {
            self.firmware = FirmwareDeMentira::novo()
                .respondendo("firmware", &firmware_sem_a_entrada())
                .modelando_o_fwbootmgr(&["{bootmgr}"])
                .copiando_o_bootmgr_para(GUID_NOVO);
            self
        }

        /// Em que posicao o `bcdedit` recebeu uma escrita que comeca assim.
        fn posicao_de(&self, comeco: &[&str]) -> Option<usize> {
            self.firmware.executados().iter().position(|argumentos| {
                argumentos.len() >= comeco.len()
                    && argumentos.iter().zip(comeco).all(|(a, b)| a == b)
            })
        }
    }

    #[test]
    fn num_computador_sem_entrada_o_sondar_a_cria_antes_de_armar() {
        // O caso do issue: o `NOTE-TRABALHO` nunca viu o dispositivo, e o
        // firmware dele nao tem `ARCA`. O `sondar` cria a entrada, tira-a da
        // ordem que o `/copy` sujou, e so entao arma o boot unico nela.
        let bancada = Bancada::com_discos(crate::duplos::discos_desta_mesa()).num_computador_novo();

        executar(&bancada.contexto()).expect("cria, arma e reinicia");

        let copia = bancada
            .posicao_de(&["/copy", "{bootmgr}"])
            .expect("a entrada foi criada");
        let boot_unico = bancada
            .posicao_de(&["/set", "{fwbootmgr}", "bootsequence", GUID_NOVO])
            .expect("o boot unico foi armado na entrada nova");
        assert!(copia < boot_unico, "armou antes de criar");

        // C-5: o `/copy` pos a entrada na ordem permanente, e ela saiu.
        assert!(
            bancada
                .posicao_de(&["/set", "{fwbootmgr}", "displayorder", GUID_NOVO, "/remove"])
                .is_some()
        );
        assert_eq!(bancada.firmware.ordem_permanente(), vec!["{bootmgr}"]);

        assert!(
            bancada
                .arquivos
                .conteudo_de(r"R:\arca\estado.json")
                .is_some_and(|estado| estado.contains("\"situacao\": \"armado\""))
        );
        assert_eq!(bancada.sistema.reinicios(), 1);
    }

    #[test]
    fn num_computador_com_entrada_o_sondar_nao_cria_outra() {
        // C-4: uma entrada so. A que ja existe e do `armar`, que a reaponta.
        let bancada = Bancada::com_discos(crate::duplos::discos_desta_mesa());

        executar(&bancada.contexto()).expect("arma e reinicia");

        assert_eq!(bancada.posicao_de(&["/copy"]), None);
        assert_eq!(
            bancada.posicao_de(&["/set", "{fwbootmgr}", "displayorder"]),
            None
        );
        assert_eq!(bancada.sistema.reinicios(), 1);
    }

    #[test]
    fn um_bcdedit_que_nao_cria_a_entrada_deixa_o_dispositivo_inerte() {
        // O `/copy` responde sem identificador nenhum — o duplo sem
        // `copiando_o_bootmgr_para` —, e o ARCA nao sabe que entrada criou.
        // Nada e armado e a maquina nao reinicia.
        let mut bancada = Bancada::com_discos(crate::duplos::discos_desta_mesa());
        bancada.firmware = FirmwareDeMentira::novo()
            .respondendo("firmware", &firmware_sem_a_entrada())
            .modelando_o_fwbootmgr(&["{bootmgr}"]);

        let erro = executar(&bancada.contexto()).unwrap_err();

        assert!(
            matches!(erro, Erro::EntradaNaoFoiCriada { quantos: 0, .. }),
            "veio {erro}"
        );
        assert!(
            bancada
                .arquivos
                .conteudo_de(r"R:\arca\estado.json")
                .is_none()
        );
        assert_eq!(
            bancada
                .arquivos
                .conteudo_de(r"R:\boot\grub\grub.cfg")
                .as_deref(),
            Some(GRUB_INERTE)
        );
        assert_eq!(
            bancada.posicao_de(&["/set", "{fwbootmgr}", "bootsequence"]),
            None
        );
        assert_eq!(bancada.sistema.reinicios(), 0);
        // Apresentar e nome e entrada juntos: sem a entrada, o nome nao fica.
        assert_eq!(nome_gravado(&bancada, PLACA_DO_WPC), None);
    }

    #[test]
    fn um_copy_que_o_bcdedit_recusa_nao_arma_nem_grava_o_nome() {
        // A outra forma de o `bcdedit` falhar ao criar: recusa com codigo,
        // como sem privilegio. O desarmar de C-1 tolera a mesma recusa no
        // `/deletevalue`, e quem para o comando e o `/copy`.
        let mut bancada = Bancada::com_discos(crate::duplos::discos_desta_mesa());
        bancada.firmware = FirmwareDeMentira::novo()
            .respondendo("firmware", &firmware_sem_a_entrada())
            .modelando_o_fwbootmgr(&["{bootmgr}"])
            .copiando_o_bootmgr_para(GUID_NOVO)
            .recusando_o_executar(Erro::FerramentaRecusou {
                ferramenta: "bcdedit",
                codigo: 1,
                saida: "Acesso negado.".to_string(),
            });

        let erro = executar(&bancada.contexto()).unwrap_err();

        assert!(
            matches!(erro, Erro::FerramentaRecusou { codigo: 1, .. }),
            "veio {erro}"
        );
        assert!(bancada.posicao_de(&["/copy"]).is_some(), "nao tentou criar");
        assert!(
            bancada
                .arquivos
                .conteudo_de(r"R:\arca\estado.json")
                .is_none()
        );
        assert_eq!(nome_gravado(&bancada, PLACA_DO_WPC), None);
        assert_eq!(bancada.firmware.ordem_permanente(), vec!["{bootmgr}"]);
        assert_eq!(bancada.sistema.reinicios(), 0);
    }

    #[test]
    fn um_bcdedit_que_nao_grava_o_device_da_entrada_nova_nao_arma_nada() {
        // O lugar em que o `arca sondar` encontra a recusa da releitura: o
        // computador nao tem entrada, o `/copy` a cria, e o `/set device`
        // responde "êxito" sem gravar — o `bcdedit` de 25/08/2026. A tela diz
        // o texto aprovado em 09/12/2026 (WPC-693), e nada fica armado.
        let mut bancada = Bancada::com_discos(crate::duplos::discos_desta_mesa());
        bancada.firmware = FirmwareDeMentira::novo()
            .respondendo("firmware", &firmware_sem_a_entrada())
            .modelando_o_fwbootmgr(&["{bootmgr}"])
            .copiando_o_bootmgr_para(GUID_NOVO)
            .respondendo_exito_sem_gravar_o_device();

        let erro = executar(&bancada.contexto()).unwrap_err();

        assert!(
            matches!(erro, Erro::AlvoDoFirmwareRecusado { .. }),
            "veio {erro}"
        );
        assert_eq!(
            format!("erro: {erro}"),
            "erro: a entrada de boot deste computador nao aceitou apontar para o dispositivo. \
             Nada foi armado. Use outro dispositivo"
        );
        assert!(
            bancada
                .arquivos
                .conteudo_de(r"R:\arca\estado.json")
                .is_none()
        );
        assert_eq!(
            bancada
                .arquivos
                .conteudo_de(r"R:\boot\grub\grub.cfg")
                .as_deref(),
            Some(GRUB_INERTE)
        );
        assert_eq!(
            bancada.posicao_de(&["/set", "{fwbootmgr}", "bootsequence"]),
            None
        );
        assert_eq!(nome_gravado(&bancada, PLACA_DO_WPC), None);
        assert_eq!(bancada.firmware.ordem_permanente(), vec!["{bootmgr}"]);
        assert_eq!(bancada.sistema.reinicios(), 0);
    }

    #[test]
    fn o_ensaio_num_computador_sem_entrada_nao_a_cria() {
        let bancada = Bancada::com_discos(crate::duplos::discos_desta_mesa()).num_computador_novo();

        executar(&bancada.ensaio()).expect("ensaia");

        assert!(
            bancada.firmware.executados().is_empty(),
            "o ensaio escreveu no firmware: {:?}",
            bancada.firmware.executados()
        );
    }

    #[test]
    fn a_tela_diz_que_a_entrada_falta_so_quando_ela_falta() {
        let sem = crate::firmware::ler(&firmware_sem_a_entrada());
        let com = crate::firmware::ler(FIRMWARE_PT);

        let saida = montar_a_entrada_que_falta(&sem, false);
        assert_eq!(saida, linha("Entrada de boot", "falta · sera criada"));

        let ensaio = montar_a_entrada_que_falta(&sem, true);
        assert!(ensaio.contains("o ensaio nao a cria"), "{ensaio}");
        assert!(!ensaio.contains("sera criada"), "{ensaio}");

        assert_eq!(montar_a_entrada_que_falta(&com, false), "");
        assert_eq!(montar_a_entrada_que_falta(&com, true), "");
    }

    #[test]
    fn a_tela_diz_que_a_entrada_foi_criada_sem_o_guid() {
        let criada = crate::entrada_de_firmware::EntradaCriada {
            identificador: GUID_NOVO.to_string(),
            ja_existia: false,
            alvo: crate::firmware::Alvo::ParticaoComLetra('R'),
            saiu_da_ordem: true,
            ordem_sem_alvo: None,
        };

        let saida = montar_a_entrada_criada(&criada);

        // WPC-670: o GUID e o `partition=` ficam no `arca.log`.
        assert_eq!(saida, linha("Entrada criada", "ok"));
        assert!(!saida.contains(GUID_NOVO), "{saida}");
        assert!(!saida.contains("partition="), "{saida}");
    }

    #[test]
    fn com_o_nao_nenhum_nome_e_gravado() {
        let mut bancada = Bancada::com_discos(crate::duplos::discos_desta_mesa());
        bancada.console = ConsoleDeMentira::respondendo(&["", "n"]);

        executar(&bancada.contexto()).expect("sai sem armar");

        assert_eq!(nome_gravado(&bancada, PLACA_DO_WPC), None);
        assert_eq!(bancada.sistema.reinicios(), 0);
    }

    #[test]
    fn sem_sugestao_que_sirva_e_sem_nome_digitado_nada_e_armado() {
        // O nome do Windows com acento nao e oferecido, e a linha vazia — que
        // e tambem o que o `stdin` fechado devolve — desiste em vez de
        // perguntar para sempre.
        let mut bancada = Bancada::com_discos(crate::duplos::discos_desta_mesa());
        bancada.sistema = SistemaDeMentira::novo().no_computador(PLACA_DO_WPC, "Escritório");
        bancada.console = ConsoleDeMentira::mudo();

        let erro = executar(&bancada.contexto()).unwrap_err();

        assert!(matches!(erro, Erro::ComputadorSemNome), "veio {erro}");
        assert_eq!(nome_gravado(&bancada, PLACA_DO_WPC), None);
        assert_eq!(bancada.sistema.reinicios(), 0);
    }
}
