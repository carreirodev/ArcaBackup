//! Um modulo por comando da §8 do PRD.
//!
//! Cada um recebe o [`crate::app::Contexto`] com as portas e devolve o que
//! imprimir. A montagem da saida fica em funcao pura, separada da impressao,
//! porque a saida do `arca list` e criterio de aceite da etapa E1 — e
//! criterio de aceite merece teste que rode sem o dispositivo conectado.

pub mod backup;
pub mod clean;
pub mod desarmar;
pub mod list;
pub mod prepare;
pub mod restore;
pub mod resultado;
pub mod sondar;
pub mod status;
pub mod verify;

use crate::app::Contexto;
use crate::armar;
use crate::erro::Resultado;

/// O fim de todo comando que arma, depois da confirmacao: arma, anota no
/// `arca.log`, mostra o que foi armado e reinicia.
///
/// # Por que um so
///
/// A ordem e o que C-9 cobra: a tela do que foi armado sai **antes** do
/// reinicio, e um `shutdown` que falha chega aqui com o dispositivo armado — o
/// computador continua no Windows, e o proximo reinicio, venha de onde vier,
/// vai para o dispositivo. Por isso a mensagem de falha diz o que ficou armado
/// e como desfazer.
///
/// Essa ordem era escrita uma vez por comando, num bloco igual no fim de cada
/// um, ate 10/12/2026 (WPC-704). O que muda de um comando para outro sao tres
/// textos, e eles chegam por argumento:
///
/// - `o_que`, o comeco da linha do `arca.log`, como ``armado `<nome>` · disco
///   nvme0n1``. O resto da linha — selo, entrada de firmware e pasta do
///   desfecho — e o mesmo em todos;
/// - `tela`, o que se imprime depois de armado. Recebe o [`armar::Armado`]
///   porque e dele que sai o que a tela diz, e o `arca restore` lê ali a ordem
///   permanente, que tem de ser lida **depois** de armar;
/// - `se_nao_reiniciar`, o que vai para o `stderr` quando o reinicio falha.
pub fn armar_avisar_e_reiniciar(
    contexto: &Contexto,
    pedir: &armar::Pedir,
    o_que: &str,
    tela: impl FnOnce(&armar::Armado) -> String,
    se_nao_reiniciar: &str,
) -> Resultado<()> {
    let armado = armar::executar(
        contexto.arquivos,
        contexto.firmware,
        contexto.entropia,
        contexto.relogio,
        pedir,
    )?;

    contexto.registro.info(format!(
        "{o_que} · selo {} · {} · desfecho em {}",
        armado.selo,
        armar::montar_a_entrada_para_o_registro(&armado),
        armado.pasta_do_desfecho
    ));

    print!("{}", tela(&armado));

    contexto
        .sistema
        .reiniciar()
        .inspect_err(|_| eprintln!("{se_nao_reiniciar}"))
}
