//! `arca verify <nome>` — conferir uma imagem sem reiniciar (V-1), e
//! `--completo` para a verificacao armada (V-2).
//!
//! # Os dois comandos sao um comando so ate a escolha, e depois nao sao nada
//! parecidos
//!
//! Ate achar a imagem, os dois fazem o mesmo: localizar o dispositivo (B-1),
//! enumerar, recusar residuo (L-2). Dali em diante:
//!
//! - **V-1 lê.** Nao escreve, nao arma, nao reinicia, nao desarma. E um
//!   comando de consulta, como o `arca list` — e por isso C-1 nao se aplica:
//!   ele fala dos comandos que **armam**, e o mesmo raciocinio ja esta
//!   registrado em [`super::resultado`].
//! - **V-2 arma.** Desarma primeiro (C-1), recusa o dispositivo partido entre
//!   dois discos (C-10), pede a confirmacao digitada, arma, avisa C-9 e
//!   reinicia. E o mecanismo da E7 inteiro, com uma receita menor.
//!
//! # Por que `--completo` pede confirmacao se nao destroi nada
//!
//! S-2 fala de operacao destrutiva, e verificar nao destroi. O `arca backup`
//! tambem nao destroi — B-10 — e pede assim mesmo, e a razao vale igual aqui:
//! **o computador vai reiniciar, duas vezes, sozinho.** Quem digitou
//! `arca verify X --completo` sem ler o `--completo` esta a um Enter de perder
//! o que estiver aberto, e a confirmacao e o que separa as duas coisas.
//!
//! # O veredito de V-1 nao entra na listagem, e a tela diz isso quando importa
//!
//! A coluna `aprovada` do `arca list` sai do `arca-check.log`, que e o parecer
//! do `ocs-chkimg` — *"esta imagem e restauravel?"*. V-1 responde outra
//! pergunta: *"os bytes que estao aqui sao os que o Clonezilla gravou?"*.
//! Escrever uma reprovacao de V-1 naquele arquivo faria a listagem afirmar que
//! o `ocs-chkimg` reprovou, e ele nem rodou.
//!
//! Entao V-1 imprime e **registra no `arca.log`** — o registro do lado Windows,
//! que todo comando ja alimenta —, e nao toca no `arca-check.log`.
//!
//! Ate a WPC-670, em 08/12/2026, a tela reprovada dizia isso num paragrafo, e a
//! aprovada lembrava que a conferencia nao responde se a imagem restaura. Os
//! dois sairam: a tela diz so o que aconteceu e o que fazer, e o porque mora
//! aqui. Para nao misturar as duas palavras, a linha do fim se chama
//! `Conferencia`, e nao `Veredito` — que e o nome do parecer do `ocs-chkimg`
//! no glossario.

use crate::app::Contexto;
use crate::armar;
use crate::desarme;
use crate::dispositivo::{self, Dispositivo};
use crate::erro::{Erro, Resultado};
use crate::formato::{dia_e_mes, linha, tamanho};
use crate::imagens::{self, Especie, Pasta, Veredito};
use crate::md5sums;
use crate::nome::Nome;
use crate::receita::{Operacao, OperacaoPedida, Pedido, Receita, Selo};
use crate::verificacao::{self, Andamento, Conferencia, Plano};
use std::fmt;
use std::path::Path;

/// Por que nao ha o que verificar.
///
/// Toda variante acontece **antes** de qualquer escrita e antes da confirmacao
/// digitada — a mesma regra que o `arca restore` segue desde a E9: ninguem
/// digita o nome inteiro de uma imagem para ouvir um nao depois.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecusaDaVerificacao {
    /// Nao ha pasta com esse nome no `ARCAVAULT`.
    NaoExiste { nome: String },

    /// A pasta existe e nao tem `MD5SUMS`: e residuo (L-2, B-3).
    EResiduo { nome: String },

    /// O `MD5SUMS` esta la e nao serve.
    Md5sumsRecusado(md5sums::RecusaDoMd5sums),
}

impl fmt::Display for RecusaDaVerificacao {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // WPC-670, 08/12/2026: o motivo numa frase, e o que fazer. Que o
        // residuo e a pasta sem `MD5SUMS` (L-2) mora no comentario da variante.
        match self {
            RecusaDaVerificacao::NaoExiste { nome } => {
                write!(f, "nao ha imagem `{nome}` no dispositivo. Rode: arca list")
            }
            RecusaDaVerificacao::EResiduo { nome } => write!(
                f,
                "`{nome}` e residuo de um backup interrompido: nao ha o que conferir"
            ),
            RecusaDaVerificacao::Md5sumsRecusado(recusa) => write!(f, "{recusa}"),
        }
    }
}

pub fn executar(contexto: &Contexto, nome_bruto: &str, completo: bool) -> Resultado<()> {
    // B-2 primeiro, e antes de tocar no dispositivo: um nome recusado nao
    // precisa de dispositivo conectado para ser recusado. E o mesmo comeco do
    // `arca backup`.
    let pedido = Nome::novo(nome_bruto).map_err(Erro::NomeRecusado)?;

    let dispositivo = dispositivo::encontrar(contexto.discos)?;
    let raiz_do_vault = dispositivo.raiz_do_vault()?;
    let pastas = imagens::enumerar(contexto.arquivos, &raiz_do_vault)?;

    let pasta = achar(&pastas, &pedido).map_err(Erro::VerificacaoRecusada)?;

    // Daqui em diante o nome e o da pasta, e nao o digitado (WPC-696,
    // 10/12/2026): e ele que vai na receita e na confirmacao, como no
    // `arca restore`. O Windows acha `2026-08-22_Apps` por `2026-08-22_apps`,
    // e o `ARCAVAULT` montado no Linux nao — com o nome digitado, o
    // `ocs-chkimg` procurava uma pasta que la nao existe e reprovava uma
    // imagem integra. A pasta passa por B-2 sempre que o pedido passou,
    // porque as regras de B-2 nao olham a caixa.
    let nome = Nome::novo(&pasta.nome).map_err(Erro::NomeRecusado)?;

    if completo {
        return armada(contexto, &dispositivo, &nome, pasta, &raiz_do_vault);
    }
    aqui_mesmo(contexto, &nome, pasta, &raiz_do_vault)
}

/// A imagem pedida, ou por que ela nao serve.
fn achar<'a>(pastas: &'a [Pasta], nome: &Nome) -> Result<&'a Pasta, RecusaDaVerificacao> {
    let Some(pasta) = pastas
        .iter()
        .find(|pasta| pasta.nome.eq_ignore_ascii_case(nome.como_texto()))
    else {
        return Err(RecusaDaVerificacao::NaoExiste {
            nome: nome.to_string(),
        });
    };

    // L-2: residuo nunca e oferecido para restaurar, e aqui nao ha o que
    // conferir — o `MD5SUMS` e justamente o que falta. E a recusa vem por
    // este caminho, e nao por "nao achei o MD5SUMS", porque residuo tem nome
    // e o nome diz o que aconteceu: um backup foi interrompido.
    if matches!(pasta.especie, Especie::Residuo) {
        return Err(RecusaDaVerificacao::EResiduo {
            nome: nome.to_string(),
        });
    }

    Ok(pasta)
}

/// V-1: confere aqui mesmo, lendo os arquivos.
fn aqui_mesmo(
    contexto: &Contexto,
    nome: &Nome,
    pasta: &Pasta,
    raiz_do_vault: &Path,
) -> Resultado<()> {
    let pasta_da_imagem = raiz_do_vault.join(&pasta.nome);
    let caminho_do_md5sums = pasta_da_imagem.join(md5sums::ARQUIVO);

    let texto = contexto.arquivos.ler_texto_alheio(&caminho_do_md5sums)?;
    let entradas = md5sums::ler(&texto).map_err(|recusa| {
        Erro::VerificacaoRecusada(RecusaDaVerificacao::Md5sumsRecusado(recusa))
    })?;

    // O plano mede antes de conferir: e o que permite a tela dizer quanto vai
    // demorar em vez de ficar tres minutos parada sem explicacao, e e de onde
    // sai a largura da coluna do andamento. Ver [`verificacao::Plano`].
    let plano = verificacao::planejar(contexto.arquivos, &pasta_da_imagem, &entradas)?;

    print!("{}", montar_cabecalho(pasta));

    // O `--dry-run` aqui nao tem o que ensaiar: este comando nao escreve nada
    // e nao arma nada. Ele diz o que faria e para — porque um `--dry-run` que
    // lê 39,7 GB seria a execucao inteira com outro nome.
    if contexto.dry_run {
        println!("\nEnsaio: nada foi conferido.");
        return Ok(());
    }

    print!("{}", montar_o_aviso_da_espera(&plano));

    let conferencia = verificacao::conferir(
        contexto.arquivos,
        contexto.sistema,
        &pasta_da_imagem,
        &plano,
        &mut |andamento| print!("{}", montar_andamento(andamento)),
    )?;

    contexto.registro.info(format!(
        "verificado `{nome}` · {} de {} arquivos batem · {} lidos · veredito {:?}",
        conferencia.quantos() - conferencia.falhas().len(),
        conferencia.quantos(),
        tamanho(conferencia.bytes_lidos),
        conferencia.veredito()
    ));

    print!("{}", montar_o_veredito(&conferencia));

    // S-5, e o mesmo contrato do `arca resultado`: quem chamou o ARCA de um
    // script nao pode lê uma imagem reprovada como exito.
    if conferencia.veredito() == Veredito::Reprovada {
        return Err(Erro::ImagemReprovada {
            nome: nome.to_string(),
            quantos: conferencia.falhas().len(),
        });
    }
    Ok(())
}

/// O cabecalho de V-1, antes de a conferencia comecar: a imagem.
///
/// WPC-670, 08/12/2026: saíram o dispositivo e o espaco livre, que a
/// conferencia nao usa, e o caminho do `MD5SUMS`, que e funcionamento
/// interno. O que se vai ler, e quanto demora, diz o aviso logo abaixo.
pub fn montar_cabecalho(pasta: &Pasta) -> String {
    format!("\n{}", linha("Imagem", &a_imagem(pasta)))
}

/// A imagem como a pessoa a reconhece: o nome e o dia.
fn a_imagem(pasta: &Pasta) -> String {
    format!("{} · {}", pasta.nome, dia_e_mes(pasta.modificado_em))
}

/// O aviso de quanto a conferencia vai levar.
///
/// A estimativa sai da taxa medida em 23/08/2026 — ver
/// [`verificacao::estimar`]. Ela nao precisa acertar o segundo; o que ela evita
/// e a tela prometer o tempo desta imagem para qualquer imagem, que era o que
/// a primeira versao fazia. A linha que dizia que tela parada nao e
/// travamento saiu na WPC-670: o andamento ja se mexe a cada arquivo.
pub fn montar_o_aviso_da_espera(plano: &Plano) -> String {
    let segundos = verificacao::estimar(plano.bytes_totais).as_secs();

    format!(
        "\nConferindo {} arquivos · {} · cerca de {}\n\n",
        plano.quantos(),
        tamanho(plano.bytes_totais),
        duracao(segundos)
    )
}

/// `3 min 23 s`, `47 s`, `1 h 4 min`.
///
/// Sem casa decimal e sem `0 min`: e uma estimativa, e uma estimativa com
/// precisao falsa convida a ser cobrada.
fn duracao(segundos: u64) -> String {
    match segundos {
        0..=59 => format!("{segundos} s"),
        60..=3599 => match (segundos / 60, segundos % 60) {
            (minutos, 0) => format!("{minutos} min"),
            (minutos, resto) => format!("{minutos} min {resto} s"),
        },
        _ => match (segundos / 3600, (segundos % 3600) / 60) {
            (horas, 0) => format!("{horas} h"),
            (horas, minutos) => format!("{horas} h {minutos} min"),
        },
    }
}

/// Uma linha de andamento.
///
/// Existe porque a conferencia de 39,7 GB leva 3 min 23 s, e uma tela parada
/// durante tres minutos e indistinguivel de um comando travado.
///
/// # A coluna vem da lista, e nao de [`crate::formato::linha`]
///
/// Aquela funcao tem coluna fixa em 33, medida nas linhas do §5.2 do PRD, e
/// deixa o rotulo **estourar** quando nao cabe — o que esta certo para um
/// rotulo excepcional. Aqui o rotulo e um nome de arquivo do Clonezilla, e
/// `nvme0n1p3.ntfs-ptcl-img.zst.aa` tem trinta caracteres: com o contador na
/// frente, quatorze das trinta e nove linhas estouravam, e a coluna deixava de
/// existir justamente na parte da lista que demora.
///
/// Achado **rodando o comando de verdade**, com a suite verde — como na E6, na
/// E7, na E9 e na E10.
pub fn montar_andamento(andamento: &Andamento) -> String {
    let largura_do_contador = andamento.total.to_string().chars().count();
    let rotulo = format!(
        "[{:>largura_do_contador$}/{}] {}",
        andamento.numero, andamento.total, andamento.arquivo
    );

    // A coluna cabe no maior rotulo possivel desta lista, com dois pontos de
    // folga. O rotulo maximo e `[` + contador + `/` + total + `]` + espaco +
    // o maior nome, ou seja `2L + 4 + N`; a folga e o que impede a linha mais
    // longa de sair com um ponto so, que e o que a coluna fixa fazia em
    // quatorze das trinta e nove.
    const FOLGA: usize = 2;
    let coluna = largura_do_contador * 2 + 4 + andamento.largura_do_nome + FOLGA;
    let pontos = coluna.saturating_sub(rotulo.chars().count()).max(FOLGA);

    format!(
        "  {rotulo} {} {}\n",
        ".".repeat(pontos),
        andamento.conferido.achado.palavra()
    )
}

/// O fecho de V-1: a conferencia, e o que nao bateu.
///
/// # Uma linha, e a lista dos que nao bateram sem prosa em volta
///
/// WPC-670, 08/12/2026: a tela diz so o que aconteceu; o porque mora aqui.
/// Sairam a contagem dos arquivos fora do `MD5SUMS` — que nunca e falha, ver
/// [`Conferencia::fora_do_md5sums`], e por isso nao dizia nada a quem lia —, o
/// paragrafo de que a reprovacao nao aparece no `arca list` e o lembrete de que
/// aprovar aqui nao e restauravel. Ver o cabecalho deste modulo.
///
/// Todos os que nao bateram continuam listados, e nao so o primeiro (S-5).
pub fn montar_o_veredito(conferencia: &Conferencia) -> String {
    let falhas = conferencia.falhas();
    let batem = conferencia.quantos() - falhas.len();

    let mut saida = String::from("\n");
    saida.push_str(&linha(
        "Conferencia",
        &match conferencia.veredito() {
            Veredito::Aprovada => {
                format!("aprovada · {batem} de {} arquivos", conferencia.quantos())
            }
            Veredito::Reprovada => format!(
                "REPROVADA · {batem} de {} arquivos batem",
                conferencia.quantos()
            ),
        },
    ));

    if !falhas.is_empty() {
        saida.push_str("\nNao bateram:\n");
        for falha in &falhas {
            saida.push_str(&format!("  {} · {}\n", falha.arquivo, falha.achado));
        }
    }

    saida
}

/// V-2: arma o boot unico que so roda o `ocs-chkimg` e volta ao Windows.
fn armada(
    contexto: &Contexto,
    dispositivo: &Dispositivo,
    nome: &Nome,
    pasta: &Pasta,
    raiz_do_vault: &Path,
) -> Resultado<()> {
    let caminho_do_grub = dispositivo.caminho_do_grub()?;

    // A consulta ao WMI mora aqui, e nao em `executar`: V-1 nao arma, e nao
    // paga os 2 s dela. E vem **antes** do desarme, como no `arca backup` e no
    // `arca restore` — uma falha depois dele subiria antes do cabecalho, e a
    // noticia do desarme se perderia. A E11 nasceu sem ela (WPC-53).
    let discos = contexto.discos.discos_fisicos()?;
    // Pelo mesmo motivo, e tambem so aqui: V-1 nao arma, e nao exige o
    // computador apresentado (WPC-665).
    let do_windows = contexto.sistema.computador()?;

    // C-1, incondicionalmente e como primeiro passo — este comando arma.
    let desarme = if contexto.dry_run {
        None
    } else {
        Some(desarme::executar(
            contexto.arquivos,
            contexto.firmware,
            &caminho_do_grub,
        )?)
    };

    // O que ja aconteceu, impresso **antes** de qualquer recusa poder cortar a
    // saida. E a armadilha que a revisao da E7 pegou no `arca backup` e a E9
    // cometeu de novo no `arca restore`: a recusa engolindo a noticia do
    // desarmar.
    //
    // WPC-670, 08/12/2026: o espaco livre e o veredito de hoje sairam. Nenhum
    // dos dois muda o que a pessoa faz a seguir, e o veredito de hoje chega
    // pelo `arca list`.
    print!(
        "\n{}",
        linha(
            "Dispositivo ARCA",
            &dispositivo
                .vault
                .letra
                .map_or("sem letra".to_string(), |letra| format!("{letra}:")),
        )
    );
    print!("{}", desarme::linha_do_desarme(desarme.as_ref()));
    print!("{}", linha("Imagem", &a_imagem(pasta)));

    // C-10, antes da confirmacao digitada: e sobre o **dispositivo**, e vale
    // para toda operacao que arma. Ninguem digita o nome inteiro de uma imagem
    // para ouvir um nao que o WMI ja sabia dar. Ver
    // [`crate::prevoo::julgar_o_dispositivo`] para o furo, e para a recusa
    // pela etiqueta do Windows, que morava aqui ate 09/12/2026 (WPC-693).
    crate::prevoo::julgar_o_dispositivo(dispositivo, &discos).map_err(Erro::PreVooRecusou)?;

    // O computador nao apresentado, tambem antes da confirmacao e tambem no
    // ensaio (WPC-665). A imagem pode ser de outro computador — conferir nao
    // nomeia disco (ADR-0030) —, mas o boot unico e deste, e e este o dono do
    // job que o `estado.json` vai registrar (WPC-668).
    let placa = crate::computador::exigir_que_esteja_apresentado(
        &do_windows,
        contexto.arquivos,
        contexto.firmware,
        raiz_do_vault,
    )?;

    if contexto.dry_run {
        print!("{}", ensaio_da_receita(nome, &placa)?);
        return Ok(());
    }

    // O aviso que protege o trabalho aberto, numa linha. Ate a WPC-670 ele
    // vinha com o B-9, os tempos medidos nesta mesa e o comando sem reiniciar;
    // a medida mora em [`crate::verificacao`].
    println!("\nO computador reinicia e volta ao Windows sozinho. Salve o que estiver aberto.");

    // S-2: texto digitado, nunca `s`. Nao porque destrua — nao destroi —, mas
    // porque o computador vai reiniciar. Ver o cabecalho deste modulo.
    crate::confirmacao::pedir(contexto, "Digite o nome da imagem para confirmar", nome)?;

    let armado = armar::executar(
        contexto.arquivos,
        contexto.firmware,
        contexto.entropia,
        contexto.relogio,
        &armar::Pedir {
            dispositivo,
            operacao: OperacaoPedida::Verificacao { nome: nome.clone() },
            computador: &placa,
        },
    )?;

    contexto.registro.info(format!(
        "armada verificacao de `{nome}` · selo {} · {} · desfecho em {}",
        armado.selo,
        armar::montar_a_entrada_para_o_registro(&armado),
        armado.pasta_do_desfecho
    ));

    print!("{}", montar_o_armado(&armado));

    contexto.sistema.reiniciar().inspect_err(|_| {
        eprintln!(
            "\nO computador nao reiniciou, e a verificacao ficou armada.\n\
             Para cancelar:  arca desarmar"
        );
    })
}

/// O que se imprime depois de armado, com o aviso de C-9 no fim.
///
/// As linhas do meio sao as mesmas dos outros comandos que armam —
/// [`armar::montar_as_linhas`] —, e o que muda e o que vem depois. Aqui o
/// aviso e mais curto do que o do `arca restore`: nada esta sendo apagado, e a
/// janela do ADR-0009 leva a uma verificacao, e nao a uma restauracao.
///
/// A linha `arca resultado colhe o veredito` saiu na WPC-670, em 08/12/2026: o
/// aviso de C-9 ja manda rodar o `arca resultado`.
pub fn montar_o_armado(armado: &armar::Armado) -> String {
    let mut saida = String::from("\n");
    saida.push_str(&armar::montar_as_linhas(armado));

    // O que se vê do outro lado do reinício é igual nos três comandos que
    // armam, e mora em [`armar::montar_o_que_vem_pela_frente`] desde a E11 —
    // ver lá por que ele existe, e foi **esta** operação que o produziu.
    saida.push_str(armar::montar_o_que_vem_pela_frente());

    saida.push_str(armar::montar_o_fim(Operacao::Verificacao));

    saida
}

/// A receita inteira, so no `--dry-run`.
fn ensaio_da_receita(nome: &Nome, placa: &crate::computador::NumeroDaPlaca) -> Resultado<String> {
    // O selo de verdade nasce ao armar. Este e de ensaio, e a saida o diz.
    let receita = Receita::montar(&Pedido {
        operacao: OperacaoPedida::Verificacao { nome: nome.clone() },
        computador: placa.clone(),
        selo: Selo::de_ensaio(),
    })
    .map_err(Erro::ReceitaRecusada)?;

    Ok(format!(
        "\nEnsaio: nada foi feito. A receita, com selo de ensaio:\n\n    {}\n",
        receita.comando()
    ))
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::adaptadores::RelogioDoSistema;
    use crate::duplos::{
        ArquivosEmMemoria, ConsoleDeMentira, DiscosDeMentira, EntropiaDeMentira, FirmwareDeMentira,
        NOME_DO_WPC_NO_DISPOSITIVO, PLACA_DO_NOTE, ParticionadorDeMentira, RelogioParado,
        SistemaDeMentira, datada, firmware_sem_a_entrada, pasta_de_imagem, pasta_de_residuo,
    };
    use crate::portas::DiscoFisico;
    use crate::prevoo::RecusaDoPreVoo;
    use crate::registro::Registro;

    fn imagem(nome: &str, veredito: Option<Veredito>) -> Pasta {
        datada(
            pasta_de_imagem(nome, 42_604_877_207, veredito),
            "2026-08-22T18:03:24",
        )
    }

    fn residuo(nome: &str) -> Pasta {
        pasta_de_residuo(nome, 1024)
    }

    fn nome(bruto: &str) -> Nome {
        Nome::novo(bruto).expect("nome valido por B-2")
    }

    #[test]
    fn a_imagem_pedida_e_achada_sem_diferenciar_caixa() {
        // O sistema de arquivos do Windows nao diferencia, e a pasta esta la.
        let pastas = vec![imagem("2026-08-22_Apps", Some(Veredito::Aprovada))];
        assert_eq!(
            achar(&pastas, &nome("2026-08-22_apps")).unwrap().nome,
            "2026-08-22_Apps"
        );
    }

    #[test]
    fn residuo_e_recusado_por_ser_residuo_e_nao_por_falta_de_md5sums() {
        // L-2. A recusa nomeia o que aconteceu — um backup interrompido —, e
        // nao o sintoma. "Nao achei o MD5SUMS" mandaria alguem procurar um
        // arquivo; "e residuo" diz o que a pasta e.
        let pastas = vec![residuo("2026-08-23_Interrompido")];
        let recusa = achar(&pastas, &nome("2026-08-23_Interrompido")).unwrap_err();

        assert!(matches!(recusa, RecusaDaVerificacao::EResiduo { .. }));
        assert!(recusa.to_string().contains("residuo"));
        assert!(recusa.to_string().contains("interrompido"));
    }

    #[test]
    fn imagem_que_nao_existe_e_recusa_propria() {
        let pastas = vec![imagem("2026-08-22_Apps", None)];
        let recusa = achar(&pastas, &nome("2026-08-99_Nada")).unwrap_err();

        assert!(matches!(recusa, RecusaDaVerificacao::NaoExiste { .. }));
        assert!(
            recusa.to_string().contains("Rode: arca list"),
            "diz o que fazer"
        );
    }

    #[test]
    fn a_recusa_do_residuo_nao_traz_o_id_da_regra() {
        let recusa = RecusaDaVerificacao::EResiduo {
            nome: "2026-08-23_Interrompido".to_string(),
        }
        .to_string();
        assert!(!recusa.contains("(L-"), "{recusa}");
        assert!(!recusa.contains("MD5SUMS"), "{recusa}");
    }

    #[test]
    fn a_tela_de_aprovada_diz_so_o_resultado() {
        // **Este teste mudou de sentido na WPC-670.** Ele se chamava
        // `a_tela_de_aprovada_diz_o_que_nao_foi_conferido` e cobrava o
        // lembrete de que aprovar aqui nao e restauravel, com o
        // `--completo`, e a contagem dos arquivos fora do `MD5SUMS`. Os dois
        // sairam da tela em 08/12/2026: o primeiro preve o que a pessoa nao
        // perguntou, e o segundo nunca e falha.
        let conferencia = Conferencia {
            conferidos: vec![crate::verificacao::Conferido {
                arquivo: "disk".to_string(),
                achado: crate::verificacao::Achado::Bate,
                bytes: 8,
            }],
            bytes_lidos: 8,
            fora_do_md5sums: 4,
        };

        let saida = montar_o_veredito(&conferencia);
        assert_eq!(
            saida,
            "\n  Conferencia ..................... aprovada · 1 de 1 arquivos\n"
        );
    }

    #[test]
    fn a_tela_de_reprovada_lista_o_que_nao_bateu_sem_prosa() {
        // **Este teste mudou de sentido na WPC-670.** Ele se chamava
        // `a_tela_de_reprovada_diz_que_o_arca_list_nao_vai_mudar` e cobrava o
        // paragrafo sobre o alcance da reprovacao e o B-10. O que fica e o que
        // a pessoa usa: quais arquivos nao bateram, todos (S-5).
        let conferencia = Conferencia {
            conferidos: vec![crate::verificacao::Conferido {
                arquivo: "nvme0n1p3.ntfs-ptcl-img.zst.aa".to_string(),
                achado: crate::verificacao::Achado::NaoBate {
                    esperado: crate::resumo::Resumo::novo(
                        crate::resumo::Algoritmo::Md5,
                        "db0f987cd2362b4e8c70817a08678210",
                    )
                    .unwrap(),
                    encontrado: crate::resumo::Resumo::novo(
                        crate::resumo::Algoritmo::Md5,
                        "00000000000000000000000000000000",
                    )
                    .unwrap(),
                },
                bytes: 4_096_000_000,
            }],
            bytes_lidos: 4_096_000_000,
            fora_do_md5sums: 0,
        };

        let saida = montar_o_veredito(&conferencia);
        assert_eq!(
            saida,
            concat!(
                "\n  Conferencia ..................... REPROVADA · 0 de 1 arquivos batem\n",
                "\nNao bateram:\n",
                "  nvme0n1p3.ntfs-ptcl-img.zst.aa · NAO BATE\n",
            )
        );
    }

    /// Uma linha de andamento com a largura da lista de verdade: o maior nome
    /// da `2026-08-22_Apps` e `nvme0n1p3.ntfs-ptcl-img.zst.aa`, com trinta.
    fn andamento_de(numero: usize, arquivo: &str) -> String {
        let conferido = crate::verificacao::Conferido {
            arquivo: arquivo.to_string(),
            achado: crate::verificacao::Achado::Bate,
            bytes: 8,
        };
        montar_andamento(&Andamento {
            numero,
            total: 39,
            arquivo,
            conferido: &conferido,
            largura_do_nome: 30,
            bytes_lidos: 8,
            bytes_totais: 100,
        })
    }

    #[test]
    fn o_motivo_de_uma_leitura_que_falhou_sai_so_na_lista_do_fim() {
        // WPC-670: a resposta do `certutil` saia no andamento e de novo na
        // lista, e e longa. Fica na lista.
        const MOTIVO: &str = "CertUtil: -hashfile comando FALHOU: 0x80070002";
        let conferido = crate::verificacao::Conferido {
            arquivo: "disk".to_string(),
            achado: crate::verificacao::Achado::NaoDeuParaResumir {
                motivo: crate::resumo::RecusaDoResumo::FerramentaRecusou {
                    codigo: -2147024894,
                    saida: MOTIVO.to_string(),
                },
            },
            bytes: 8,
        };
        let linha = montar_andamento(&Andamento {
            numero: 1,
            total: 1,
            arquivo: "disk",
            conferido: &conferido,
            largura_do_nome: 4,
            bytes_lidos: 8,
            bytes_totais: 8,
        });

        assert!(linha.ends_with(" NAO DEU PARA LER\n"), "{linha}");
        assert!(!linha.contains(MOTIVO), "{linha}");
        assert!(conferido.achado.to_string().contains(MOTIVO));
    }

    /// Em que coluna o valor comeca, contada como o console a desenha.
    fn coluna_do_valor(linha: &str) -> usize {
        linha.chars().count() - linha.chars().rev().take_while(|c| *c != '.').count()
    }

    #[test]
    fn o_andamento_alinha_os_numeros_pela_largura_do_total() {
        // Sem isso o `[1/39]` e o `[39/39]` sairiam com larguras diferentes e
        // a coluna dancaria durante os tres minutos de espera.
        assert!(andamento_de(1, "disk").contains("[ 1/39]"));
        assert!(andamento_de(39, "parts").contains("[39/39]"));
    }

    #[test]
    fn o_nome_mais_longo_da_imagem_nao_estoura_a_coluna() {
        // **O defeito que a execucao real pegou com a suite verde.** Com a
        // coluna fixa de `formato::linha`, quatorze das trinta e nove linhas
        // estouravam e saiam com um ponto so — a coluna deixava de existir
        // justamente na parte da lista que demora tres minutos.
        let curto = andamento_de(5, "disk");
        let longo = andamento_de(24, "nvme0n1p3.ntfs-ptcl-img.zst.aa");

        assert_eq!(
            coluna_do_valor(&curto),
            coluna_do_valor(&longo),
            "as duas linhas tem de ter o valor na mesma coluna:\n{curto}{longo}"
        );
        assert!(
            longo.contains(".. ok"),
            "o nome mais longo ficou sem separador: {longo}"
        );
    }

    #[test]
    fn a_estimativa_da_espera_sai_em_tempo_legivel() {
        let plano = Plano {
            arquivos: Vec::new(),
            bytes_totais: 42_604_877_207,
            fora_do_md5sums: 0,
        };
        let aviso = montar_o_aviso_da_espera(&plano);

        assert_eq!(
            aviso,
            "\nConferindo 0 arquivos · 39,7 GB · cerca de 3 min 23 s\n\n"
        );
    }

    #[test]
    fn a_duracao_nao_promete_precisao_que_nao_tem() {
        assert_eq!(duracao(0), "0 s");
        assert_eq!(duracao(47), "47 s");
        assert_eq!(duracao(60), "1 min");
        assert_eq!(duracao(203), "3 min 23 s");
        assert_eq!(duracao(3600), "1 h");
        assert_eq!(duracao(3840), "1 h 4 min");
    }

    #[test]
    fn o_ensaio_imprime_a_receita_e_diz_que_o_selo_e_de_mentira() {
        let saida =
            ensaio_da_receita(&nome("2026-08-22_Apps"), &crate::duplos::placa_do_wpc()).unwrap();

        assert!(saida.contains("ocs-chkimg"));
        assert!(saida.contains("ARCA_VERIFY=OK"));
        assert!(saida.contains("0000000000000000"));
        assert!(saida.contains("selo de ensaio"));
        assert!(
            !saida.contains("savedisk") && !saida.contains("restoredisk"),
            "a receita da verificacao nao toca em disco"
        );
    }

    // ─────────────────────────── o comando inteiro ───────────────────────────

    const GRUB_INERTE: &str = include_str!("../../recursos/capturas/grub-inerte-arcaboot.cfg");

    /// O `bcdedit` deste computador, com o `{fwbootmgr}` modelado: o comando
    /// desarma e depois arma, e as duas escritas caem no mesmo lugar.
    const FIRMWARE_PT: &str = include_str!("../../recursos/capturas/bcdedit-enum-firmware-pt.txt");

    /// O resumo do unico arquivo da imagem de teste, que o `MD5SUMS` lista e o
    /// `certutil` de mentira devolve.
    const RESUMO_DO_DISK: &str = "bf6850d736dc6b480994de0cee9c0f63";

    const IMAGEM: &str = "2026-08-22_Apps";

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
        /// Uma imagem que V-1 aprova, o `grub.cfg` inerte, e alguem que
        /// digita o nome certo na confirmacao de S-2. Com a confirmacao dada,
        /// a unica coisa que pode separar o `--completo` de armar e a recusa.
        fn com_discos(discos: Vec<DiscoFisico>) -> Bancada {
            Bancada {
                arquivos: ArquivosEmMemoria::novo()
                    .com(
                        format!(r"E:\{IMAGEM}\MD5SUMS"),
                        &format!("{RESUMO_DO_DISK}  disk\n"),
                    )
                    .com(format!(r"E:\{IMAGEM}\disk"), "nvme0n1")
                    .com(NOME_DO_WPC_NO_DISPOSITIVO, "WPC\n")
                    .com(r"R:\boot\grub\grub.cfg", GRUB_INERTE),
                discos: DiscosDeMentira::com_dispositivo().com_discos(discos),
                firmware: FirmwareDeMentira::novo()
                    .respondendo("firmware", FIRMWARE_PT)
                    .modelando_o_fwbootmgr(&["{bootmgr}"]),
                relogio: RelogioParado::em("2026-09-28T10:30:00"),
                sistema: SistemaDeMentira::novo()
                    .com_resumo(&format!(r"E:\{IMAGEM}\disk"), RESUMO_DO_DISK),
                entropia: EntropiaDeMentira::com(&[0xa3, 0xf1, 0xc9, 0xe0, 0x7b, 0x2d, 0x48, 0x56]),
                console: ConsoleDeMentira::respondendo(&[IMAGEM]),
                particionador: ParticionadorDeMentira::desta_mesa(),
                registro: Registro::em(
                    std::env::temp_dir().join(format!(
                        "arca-verify-{}-{:?}",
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
                "pediu a confirmacao antes de saber que ia recusar"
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
            letras: vec!['R'],
        });
        discos
    }

    #[test]
    fn o_completo_recusa_o_dispositivo_partido_antes_da_confirmacao() {
        // C-10, que a E11 nasceu sem (WPC-53, 28/09/2026). Com o `ARCAVAULT`
        // num disco e o `ARCABOOT` noutro, cada rotulo aparece uma vez e
        // `dispositivo::encontrar` passa. O `estado.json` iria para um e o
        // parecer do `ocs-chkimg` para o outro, e a colheita procuraria o
        // desfecho no lugar errado.
        let bancada = Bancada::com_discos(discos_partidos());

        let erro = executar(&bancada.contexto(), IMAGEM, true).unwrap_err();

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
    #[test]
    fn o_ensaio_do_completo_tambem_recusa_o_dispositivo_partido() {
        // O `--dry-run` mostra o que o comando faria, e com o dispositivo
        // partido ele recusaria. Um ensaio que imprimisse a receita diria que
        // a verificacao ia armar, e ela nao ia. Decidido em 28/09/2026
        // (WPC-53), igual ao `arca backup` e ao `arca restore`.
        let bancada = Bancada::com_discos(discos_partidos());

        let erro = executar(&bancada.ensaio(), IMAGEM, true).unwrap_err();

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
    fn o_arca_log_diz_o_que_o_armar_fez_com_a_entrada() {
        // WPC-690, 09/12/2026: so a linha do backup dizia a entrada, e ler o
        // `arca.log` para saber se ela estava la so funcionava nela.
        let bancada = Bancada::com_discos(crate::duplos::discos_desta_mesa());

        executar(&bancada.contexto(), IMAGEM, true).expect("arma e reinicia");

        let linha = crate::duplos::linha_do_registro(&bancada.registro, "armada verificacao de");
        assert!(linha.contains(" · entrada {"), "{linha}");
        assert!(linha.contains("(ja era do ARCA)"), "{linha}");
    }

    #[test]
    fn com_a_confirmacao_certa_o_completo_arma_e_so_entao_reinicia() {
        // O controle das recusas acima — sem ele, um `--completo` que
        // recusasse sempre passaria nelas — e do contador que o teste de V-1
        // lê: aqui a consulta acontece, e uma vez so.
        let bancada = Bancada::com_discos(crate::duplos::discos_desta_mesa());

        executar(&bancada.contexto(), IMAGEM, true).expect("arma e reinicia");

        let estado = bancada
            .arquivos
            .conteudo_de(r"R:\arca\estado.json")
            .expect("estado gravado");
        assert!(estado.contains("\"situacao\": \"armado\""), "{estado}");

        let grub = bancada
            .arquivos
            .conteudo_de(r"R:\boot\grub\grub.cfg")
            .expect("grub gravado");
        assert!(grub.contains("ARCA_VERIFY"), "{grub}");

        assert!(
            bancada
                .firmware
                .executados()
                .iter()
                .any(|argumentos| argumentos.contains(&"bootsequence".to_string())),
            "nao marcou o boot unico"
        );
        assert_eq!(bancada.sistema.reinicios(), 1);
        assert_eq!(bancada.discos.consultas_aos_discos.get(), 1);
    }

    // ──────────── o nome digitado em outra caixa (WPC-696) ────────────

    #[test]
    fn o_completo_leva_para_a_receita_o_nome_da_pasta_e_nao_o_digitado() {
        // WPC-696, 10/12/2026. O Windows acha `2026-08-22_Apps` quando se
        // digita `2026-08-22_apps`, e o `ARCAVAULT` montado no Linux nao: com
        // o nome digitado na receita, o `ocs-chkimg` procurava uma pasta que
        // la nao existe, e uma imagem integra saia `FALHOU`. Aqui quem acha
        // sem diferenciar caixa e o `achar`, como o Windows, e o
        // `ArquivosEmMemoria` diferencia, como o Linux.
        let bancada = Bancada::com_discos(crate::duplos::discos_desta_mesa());

        executar(&bancada.contexto(), "2026-08-22_apps", true).expect("arma e reinicia");

        let grub = bancada
            .arquivos
            .conteudo_de(r"R:\boot\grub\grub.cfg")
            .expect("grub gravado");
        assert!(grub.contains(IMAGEM), "{grub}");
        assert!(!grub.contains("2026-08-22_apps"), "{grub}");
    }

    #[test]
    fn a_confirmacao_pede_o_nome_da_pasta_e_nao_o_digitado() {
        // S-2 pede o nome que esta na tela, e a linha `Imagem` mostra a pasta.
        // E o que o `arca restore` ja pedia, e e o mesmo nome que vai na
        // receita: confirmar um nome e armar outro seria a confirmacao dizendo
        // sim a uma coisa que nao e a que vai rodar.
        let mut bancada = Bancada::com_discos(crate::duplos::discos_desta_mesa());
        bancada.console = ConsoleDeMentira::respondendo(&["2026-08-22_apps"]);

        let erro = executar(&bancada.contexto(), "2026-08-22_apps", true).unwrap_err();

        assert!(
            matches!(&erro, Erro::ConfirmacaoNaoBate { esperado, .. } if esperado == IMAGEM),
            "veio {erro}"
        );
        assert!(
            bancada
                .arquivos
                .conteudo_de(r"R:\arca\estado.json")
                .is_none(),
            "armou com a confirmacao recusada"
        );
    }

    #[test]
    fn sem_completo_os_discos_fisicos_nao_sao_consultados() {
        // V-1 nao arma, entao C-10 nao tem o que proteger — e a
        // consulta ao WMI custa uns 2 s num comando que existe para ser a
        // verificacao barata (WPC-53, AC 4).
        let bancada = Bancada::com_discos(crate::duplos::discos_desta_mesa());

        executar(&bancada.contexto(), IMAGEM, false).expect("V-1 aprova");

        assert_eq!(bancada.discos.consultas_aos_discos.get(), 0);
    }

    // ──────────── o computador nao apresentado (WPC-665) ────────────

    impl Bancada {
        /// A mesma bancada no `NOTE-TRABALHO`, que o dispositivo nao conhece.
        fn no_note(mut self) -> Bancada {
            self.sistema = SistemaDeMentira::novo()
                .no_computador(PLACA_DO_NOTE, "NOTE-TRABALHO")
                .com_resumo(&format!(r"E:\{IMAGEM}\disk"), RESUMO_DO_DISK);
            self
        }
    }

    #[test]
    fn o_completo_recusa_o_computador_que_o_dispositivo_nao_conhece() {
        // A imagem pode ser de qualquer computador (ADR-0030), mas o boot
        // unico e o deste — e o firmware dele nunca foi apresentado.
        let bancada = Bancada::com_discos(crate::duplos::discos_desta_mesa()).no_note();

        let erro = executar(&bancada.contexto(), IMAGEM, true).unwrap_err();

        assert!(
            matches!(
                erro,
                Erro::PreVooRecusou(RecusaDoPreVoo::ComputadorNaoApresentado { .. })
            ),
            "veio {erro}"
        );
        assert!(erro.to_string().contains("arca sondar"), "{erro}");
        bancada.nada_foi_armado();
    }

    #[test]
    fn o_completo_recusa_o_computador_conhecido_sem_a_entrada_arca() {
        let mut bancada = Bancada::com_discos(crate::duplos::discos_desta_mesa());
        bancada.firmware = FirmwareDeMentira::novo()
            .respondendo("firmware", &firmware_sem_a_entrada())
            .modelando_o_fwbootmgr(&["{bootmgr}"]);

        let erro = executar(&bancada.contexto(), IMAGEM, true).unwrap_err();

        assert!(
            matches!(
                &erro,
                Erro::PreVooRecusou(RecusaDoPreVoo::SemEntradaNoFirmware { nome }) if nome == "WPC"
            ),
            "veio {erro}"
        );
        assert!(erro.to_string().contains("arca sondar"), "{erro}");
        bancada.nada_foi_armado();
    }

    // ──────────── a imagem de outro computador (WPC-667) ────────────

    impl Bancada {
        /// A imagem passa a ser do `NOTE-TRABALHO`, que o dispositivo
        /// conhece, e a bancada continua no `WPC`.
        fn com_a_imagem_do_note(mut self) -> Bancada {
            let arquivos = std::mem::replace(&mut self.arquivos, ArquivosEmMemoria::novo());
            self.arquivos = arquivos
                .com(
                    format!(r"E:\{IMAGEM}\Info-dmi.txt"),
                    &crate::duplos::info_dmi(PLACA_DO_NOTE),
                )
                .com(
                    format!(r"E:\ARCA-LOGS\sondagem-{PLACA_DO_NOTE}\computador.txt"),
                    "NOTE-TRABALHO\n",
                );
            self
        }
    }

    #[test]
    fn a_imagem_de_outro_computador_se_confere_aqui() {
        // So a restauracao fica presa ao computador de origem (ADR-0030).
        // Conferir os MD5SUMS nao nomeia disco, e vale no `WPC` para a imagem
        // do `NOTE-TRABALHO`.
        let bancada =
            Bancada::com_discos(crate::duplos::discos_desta_mesa()).com_a_imagem_do_note();

        executar(&bancada.contexto(), IMAGEM, false).expect("V-1 aprova");
    }

    #[test]
    fn a_imagem_de_outro_computador_se_verifica_por_completo_aqui() {
        // O `ocs-chkimg` tambem nao nomeia disco: a receita leva so o nome da
        // imagem. O boot unico e o deste computador, que esta apresentado.
        let bancada =
            Bancada::com_discos(crate::duplos::discos_desta_mesa()).com_a_imagem_do_note();

        executar(&bancada.contexto(), IMAGEM, true).expect("arma e reinicia");

        let grub = bancada
            .arquivos
            .conteudo_de(r"R:\boot\grub\grub.cfg")
            .expect("grub gravado");
        assert!(grub.contains("ARCA_VERIFY"), "{grub}");
        assert_eq!(bancada.sistema.reinicios(), 1);
    }

    #[test]
    fn sem_completo_o_computador_nao_apresentado_confere_do_mesmo_jeito() {
        // V-1 nao arma, e conferir vale para a imagem de qualquer computador
        // (ADR-0030): nem o nome do dispositivo nem o firmware entram nisso.
        let mut bancada = Bancada::com_discos(crate::duplos::discos_desta_mesa()).no_note();
        bancada.firmware = FirmwareDeMentira::novo();

        executar(&bancada.contexto(), IMAGEM, false).expect("V-1 aprova");
    }
}
