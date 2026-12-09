//! `arca backup <nome>` — o pre-voo do §5.2, terminando antes de armar.
//!
//! Desarma (C-1), enumera imagens e discos, julga B-3, B-4 e C-10, lê a
//! Inicializacao Rapida (B-5) e roda o `chkdsk` (B-6). **Termina antes da
//! confirmacao digitada**: confirmar e armar sao a etapa E7, e um comando que
//! armasse aqui pularia o que o plano poe entre os dois.
//!
//! Com `--dry-run`, imprime tambem a receita inteira — e nao desarma.
//!
//! # A receita de restauracao saiu daqui na E9
//!
//! Da E3 a E8 este ensaio imprimia **duas** receitas, e a segunda vinha
//! marcada como *"previa; quem a arma e a etapa E9"*. A razao era boa: a E3
//! cobre R-4 e R-5, e sem aparecer aqui a unica receita destrutiva do sistema
//! ficaria seis etapas sem ninguem poder olhar para ela.
//!
//! A E9 chegou, e a razao acabou. `arca restore --dry-run` imprime aquela
//! receita com o disco de **destino** escolhido e conferido, e nao com o de
//! origem por coincidencia de desenho — que era o que saia daqui. Manter as
//! duas seria duas fontes da mesma receita, e duas versoes da mesma coisa
//! divergem na primeira mudanca.
//!
//! E ha o motivo de sempre: a frase *"quem a arma e a etapa E9"* passou a ser
//! falsa no instante em que a E9 ficou pronta. E a mesma armadilha que a E7
//! pagou duas vezes — **depois de corrigir, releia o que a correcao encostou.**

use crate::app::Contexto;
use crate::armar;
use crate::blkdev;
use crate::computador::NumeroDaPlaca;
use crate::desarme;
use crate::dispositivo::{self, Dispositivo};
use crate::erro::{Erro, Resultado};
use crate::imagens::{self, Pasta};
use crate::nome::Nome;
use crate::portas::{Arquivos, DiscoFisico};
use crate::prevoo::{self, Chkdsk, DiscoDeOrigem, InicializacaoRapida, PreVoo};
use crate::receita::{Disco, Operacao, Pedido, Receita, Selo};
use std::path::Path;

/// O disco de origem quando a descoberta nao tem de onde tirar o nome.
///
/// Ate a etapa E6 isto era uma constante usada **sempre**, com o comentario
/// dizendo que a E6 a substituiria. Ela sobrevive so no ensaio, e so quando
/// nao ha `blkdev.list` de onde lê — e a saida diz, com todas as letras, que
/// o nome nao foi determinado. Ver [`crate::blkdev`] para por que o ARCA nao
/// deriva esse nome do indice do Windows.
const DISCO_DE_EXEMPLO: &str = "nvme0n1";

/// O que o ensaio tem para mostrar, antes de virar texto.
///
/// # Sem dispositivo e sem a fonte do nome, desde a WPC-670
///
/// WPC-670, 08/12/2026: a tela diz só o que aconteceu e o que fazer; o porquê
/// mora aqui. O ensaio repetia o que o pre-voo, logo acima, acabara de
/// mostrar — o dispositivo, a imagem, o disco e de onde o nome dele veio — e
/// duas linhas `ok` com os IDs de B-2 e C-2. Ficou o que so o ensaio tem: a
/// receita, e o aviso de quando o disco nela e de exemplo.
///
/// A fonte do nome ja mentiu aqui uma vez, no marco da E12: a linha do ensaio
/// era uma frase fixa, **`· lido do blkdev.list de uma imagem`**, impressa na
/// mesma tela em que o pre-voo dizia `lido da sondagem de 24/08 11:58`. A
/// fonte agora vai so para o `arca.log`, pelo Display de
/// [`crate::blkdev::NomeDoDisco`], e nao ha frase fixa que possa divergir.
pub struct Ensaio<'a> {
    pub nome: &'a Nome,
    pub disco: &'a Disco,

    /// De onde o nome do disco veio, e `None` quando ele e de exemplo.
    pub origem: Option<&'a crate::blkdev::NomeDoDisco>,

    pub backup: &'a Receita,
}

pub fn executar(contexto: &Contexto, nome_bruto: &str) -> Resultado<()> {
    // B-2 primeiro, e antes de tocar no dispositivo: um nome recusado nao
    // precisa de dispositivo conectado para ser recusado.
    let nome = Nome::novo(nome_bruto).map_err(Erro::NomeRecusado)?;

    let dispositivo = dispositivo::encontrar(contexto.discos)?;
    let raiz_do_vault = dispositivo.raiz_do_vault()?;
    let caminho_do_grub = dispositivo.caminho_do_grub()?;

    let pastas = imagens::enumerar(contexto.arquivos, &raiz_do_vault)?;

    // A enumeracao de discos custa uma consulta ao WMI, e e ela que traz duas
    // coisas de uma vez: o disco de origem para B-4, e a prova de que os dois
    // rotulos estao no mesmo dispositivo fisico (C-10). Ate 09/12/2026
    // (WPC-693) trazia uma terceira, o `MediaType` com que o pre-voo recusava
    // midia removivel.
    let discos = contexto.discos.discos_fisicos()?;
    let origem = disco_de_origem(&discos, &dispositivo)?;
    // Outra consulta ao WMI, e antes do desarme pelo mesmo motivo: falhar
    // depois dele cortaria a linha que conta que ele aconteceu (WPC-663).
    let do_windows = contexto.sistema.computador()?;
    // De quem e cada imagem, para B-3 dizer de qual computador e o nome
    // repetido (WPC-666). Antes do desarme pelo mesmo motivo da consulta
    // acima: um `computador.txt` ilegivel e erro, e nao pode cortar a linha
    // que conta o desarme.
    let donos = crate::computador::Donos::ler(contexto.arquivos, &raiz_do_vault, &do_windows)?;
    // E B-4 tambem, que so conta as imagens deste computador (WPC-672).
    let espaco = prevoo::estimar(&pastas, &donos, origem, dispositivo.vault.livre_bytes);

    // C-1: desarmar acontece **incondicionalmente**, como primeiro passo, sem
    // consultar estado nenhum. Nao e um passo do pre-voo que se possa deixar
    // para a E7: quando havia job, a tela diz `Receita anterior ..... desarmada`
    // (WPC-670), e ela tem de ser verdade. Num dispositivo ja inerte isto nao escreve
    // nada — a E4 mediu que o `grub.cfg` que sai igual ao que entrou nao e
    // regravado.
    let desarme = if contexto.dry_run {
        None
    } else {
        Some(desarme::executar(
            contexto.arquivos,
            contexto.firmware,
            &caminho_do_grub,
        )?)
    };

    // # Por que o cabecalho e impresso **antes** de julgar
    //
    // Esta etapa ja errou nas duas direcoes, e a segunda foi a revisao que
    // pegou. Primeiro a linha do desarmar dizia "ok" sem ter desarmado.
    // Corrigido isso, o desarmar passou a acontecer antes das recusas do
    // pre-voo — e, com a recusa subindo como erro, **nada era impresso**:
    // quem rodasse `arca backup <nome-que-ja-existe>` num dispositivo armado
    // veria so "ja ha uma imagem chamada ...", e o job armado teria sumido em
    // silencio. A acao acontecia e a saida nao contava.
    //
    // Mover o desarmar para depois do julgamento seria fura-lo: C-1 diz
    // incondicionalmente. A saida e imprimir o que ja aconteceu antes de a
    // recusa poder cortar o resto.
    print!(
        "{}",
        prevoo::montar_cabecalho(&prevoo::Cabecalho {
            dispositivo: &dispositivo,
            nome: &nome,
            espaco,
            desarme: desarme.as_ref(),
        })
    );

    prevoo::julgar(&nome, &pastas, &espaco, &dispositivo, &discos, &donos)
        .map_err(Erro::PreVooRecusou)?;

    // O computador nao apresentado, depois das recusas que se resolvem sem
    // reiniciar e antes do disco de origem: e a sondagem que o `arca sondar`
    // grava que da nome ao disco, e um computador sem ela sairia daqui com o
    // disco "por determinar" e o motivo errado (WPC-665). No ensaio tambem.
    let placa = crate::computador::exigir_que_esteja_apresentado(
        &do_windows,
        contexto.arquivos,
        contexto.firmware,
        &raiz_do_vault,
    )?;

    let disco = descobrir_o_disco(contexto.arquivos, &raiz_do_vault, &pastas, &placa, origem);

    // B-5 e B-6, nesta ordem: a leitura do registro e instantanea, e o
    // `chkdsk /scan` leva dezesseis segundos nesta maquina. Quem for recusado
    // por qualquer coisa acima nao espera por ele.
    let inicializacao_rapida =
        InicializacaoRapida::do_registro(contexto.sistema.inicializacao_rapida()?);

    // Confere o volume do **sistema**, e nao o do dispositivo: e o `C:` que
    // vai ser lido pelo Clonezilla, e um sistema de arquivos sujo e o que faz
    // uma imagem sair com estado inconsistente dentro.
    let chkdsk = Chkdsk::da_saida(&contexto.sistema.conferir_volume(letra_do_sistema())?);

    // WPC-670, 08/12/2026: a tela do pre-voo mostra so o disco, o modelo e o
    // tamanho, e o que ela deixou de mostrar vem para ca — de onde o nome do
    // disco veio, as parcelas da estimativa e o que o `chkdsk` achou.
    contexto.registro.info(format!(
        "pre-voo de `{nome}` · origem {} · disco {} · espaco {espaco:?} · inicializacao rapida {inicializacao_rapida:?} · chkdsk {}",
        origem.modelo,
        match &disco {
            DiscoDeOrigem::Descoberto(achado) => achado.to_string(),
            DiscoDeOrigem::PorDeterminar(porque) => format!("por determinar ({porque})"),
        },
        match &chkdsk {
            Chkdsk::Limpo => "limpo".to_string(),
            Chkdsk::Acusou { codigo, resumo } => format!("codigo {codigo}: {resumo}"),
        }
    ));

    print!(
        "{}",
        prevoo::montar_o_resto(&PreVoo {
            disco: &disco,
            origem,
            inicializacao_rapida,
            chkdsk,
            arma_em_seguida: !contexto.dry_run,
        })
    );

    if contexto.dry_run {
        print!("{}", ensaio_das_receitas(contexto, &nome, &disco, &placa)?);
        return Ok(());
    }

    armar_e_reiniciar(contexto, &dispositivo, &nome, &disco, &placa)
}

/// A segunda metade da etapa E7: confirmar, armar, avisar e reiniciar.
///
/// # A ordem, e o que ela impede
///
/// 1. **O disco de origem**, antes da confirmacao. Recusar depois de a pessoa
///    ter digitado o nome inteiro seria fazer o trabalho na ordem errada.
/// 2. **A confirmacao digitada** (S-2), antes de qualquer escrita.
/// 3. **Armar** (C-3, C-4, C-5, C-6, C-11) — o ponto sem volta, com a
///    releitura dentro.
/// 4. **O aviso de C-9**, depois de armado e **antes** de reiniciar.
/// 5. **Reiniciar**, por ultimo.
///
/// O 5 depois do 3 e o que separa este comando de um que dispararia o reinicio
/// sem saber se armou: a releitura de C-3 mora dentro do passo 3, e um erro
/// ali sobe antes de a maquina ir a lugar nenhum.
///
/// O 4 antes do 5 e C-9 na letra. Depois do reinicio nao ha tela.
fn armar_e_reiniciar(
    contexto: &Contexto,
    dispositivo: &Dispositivo,
    nome: &Nome,
    disco: &DiscoDeOrigem,
    placa: &NumeroDaPlaca,
) -> Resultado<()> {
    // # Por que nao ha "digite o nome do disco"
    //
    // A E6 deixou a pergunta em aberto — pedir ao usuario, ou recusar — e a
    // resposta e recusar. `nvme0n1` e um nome do **Linux**, e quem o digitaria
    // esta no Windows, onde nao ha nada contra o que confer-lo: um `nvme1n1`
    // digitado por engano passaria por bom, iria para a receita, e nomearia o
    // disco errado. O oraculo e um `blkdev.list` (§4.5), e um valor digitado
    // nao tem oraculo nenhum.
    //
    // **O custo desta recusa mudou na E12, e por isso ela ficou mais barata de
    // defender.** Ate a E11 ele era: num dispositivo sem imagem alguma, o
    // primeiro backup precisava ser feito uma vez pelo menu do Clonezilla —
    // dois reinicios e cerca de quarenta minutos, e exatamente aquilo que este
    // app existe para nao precisar. Agora e um `arca sondar`: um reinicio,
    // nenhuma tela do Clonezilla. O custo do outro lado continua o mesmo, e e
    // uma receita destrutiva (E9) nomeando um disco por suposicao.
    let achado = match disco {
        DiscoDeOrigem::Descoberto(achado) => achado,
        DiscoDeOrigem::PorDeterminar(porque) => {
            return Err(Erro::DiscoDeOrigemPorDeterminar {
                porque: porque.to_string(),
            });
        }
    };

    // A sobra de outro sistema, tambem antes da confirmacao: com ela o backup
    // para pedindo Enter e sai reprovado (WPC-673). Avisar e deixar seguir foi
    // a outra opcao, recusada em 07/12/2026, porque leva a mesma tela parada.
    if let Some(sobra) = &achado.sobra {
        return Err(Erro::SobraNoDiscoDeOrigem {
            disco: achado.disco.to_string(),
            sobra: sobra.clone(),
        });
    }
    let disco = &achado.disco;

    // S-2: texto digitado, nunca `s`. A recusa acontece antes de qualquer
    // escrita — o dispositivo continua inerte, porque o desarmar de C-1 ja
    // passou por aqui.
    confirmar(contexto, nome)?;

    let armado = armar::executar(
        contexto.arquivos,
        contexto.firmware,
        contexto.entropia,
        contexto.relogio,
        &armar::Pedir {
            dispositivo,
            operacao: Operacao::Backup,
            nome: Some(nome),
            disco: Some(disco),
            computador: placa,
        },
    )?;

    contexto.registro.info(format!(
        "armado `{nome}` · selo {} · disco {disco} · entrada {} ({}) · desfecho em {}",
        armado.selo,
        armado.identificador,
        match &armado.entrada {
            armar::Entrada::JaEraDoArca => "ja era do ARCA".to_string(),
            armar::Entrada::MigradaDaLegada { de } => format!("migrada de `{de}`"),
        },
        armado.pasta_do_desfecho
    ));

    print!("{}", montar_o_armado(&armado));

    // C-9, e so entao o reinicio. Um erro do `shutdown` chega aqui com o
    // dispositivo **armado**, e a mensagem tem de dizer isso: a maquina
    // continua no Windows e o proximo reinicio, venha de onde vier, vai para o
    // dispositivo.
    contexto.sistema.reiniciar().inspect_err(|_| {
        eprintln!(
            "\nO computador nao reiniciou, e o backup ficou armado para o proximo reinicio.\n\
             Para desfazer: arca desarmar"
        );
    })
}

/// S-2: o nome da imagem por extenso, lido do console.
///
/// O julgamento mora em [`crate::confirmacao`] desde a E9, quando o
/// `arca restore` passou a precisar do mesmo — e a tela dele e outra, mais
/// dura, porque a operacao apaga um disco. O que se compartilha e a regra.
fn confirmar(contexto: &Contexto, nome: &Nome) -> Resultado<()> {
    crate::confirmacao::pedir(contexto, "Digite o nome do backup para confirmar", nome)
}

/// O que se imprime depois de armado, com o aviso de C-9 no fim.
///
/// O aviso e a **ultima** coisa antes do reinicio, e nao a primeira: e o que a
/// pessoa acabou de lê quando a tela apaga. O §5.1 explica por que ele nao e
/// zelo — depois de uma restauracao seguida de `poweroff`, o boot seguinte foi
/// para o dispositivo removivel sem `bootsequence` pendente. Causa nao
/// determinada, nao reproduzido; remover o dispositivo elimina o cenario.
pub fn montar_o_armado(armado: &armar::Armado) -> String {
    // As linhas moram em [`crate::armar::montar_as_linhas`] desde a E9,
    // quando um segundo comando passou a armar. Elas sao a releitura de C-3
    // impressa, e as telas mostram as mesmas: copias divergiriam na primeira
    // mudanca, e uma delas passaria a dizer sobre a releitura algo que nao e
    // verdade. O que e proprio deste comando e o que vem depois.
    let mut saida = String::from("\n");
    saida.push_str(&armar::montar_as_linhas(armado));

    // O que se vê do outro lado do reinício é igual nos quatro comandos que
    // armam, e mora em [`armar::montar_o_que_vem_pela_frente`] desde a E11 —
    // ver lá por que ele existe.
    saida.push_str(armar::montar_o_que_vem_pela_frente());

    // O "Reiniciando..." que vinha depois saiu na WPC-670: a linha "O
    // computador vai reiniciar agora" ja o diz, e assim o aviso de C-9 e a
    // ultima coisa na tela, como o doc acima pede.
    saida.push_str(armar::montar_o_fim(Operacao::Backup));

    saida
}

/// O disco onde o Windows mora — o que a receita vai clonar.
///
/// Achado pela letra do volume do sistema, e nao pelo indice: **o disco 0 nao
/// e necessariamente o do Windows**, e supor que e daria a origem errada numa
/// maquina com dois discos.
pub(crate) fn disco_de_origem<'a>(
    discos: &'a [DiscoFisico],
    dispositivo: &Dispositivo,
) -> Resultado<&'a DiscoFisico> {
    let do_dispositivo: Vec<u32> = dispositivo
        .vault
        .letra
        .into_iter()
        .chain(dispositivo.boot.as_ref().and_then(|boot| boot.letra))
        .filter_map(|letra| {
            discos
                .iter()
                .find(|disco| disco.tem_a_letra(letra))
                .map(|disco| disco.indice)
        })
        .collect();

    let sistema = letra_do_sistema();
    discos
        .iter()
        .find(|disco| disco.tem_a_letra(sistema) && !do_dispositivo.contains(&disco.indice))
        .ok_or(Erro::OrigemDesconhecida)
}

/// Onde o Windows mora, perguntado ao Windows.
///
/// # Por que nao `'C'` fixo
///
/// A primeira versao desta etapa tinha a letra como constante, e uma funcao
/// que recebia dois parametros e os ignorava para devolve-la. Era o mesmo erro
/// que esta etapa combate em dois outros lugares — nao supor que a origem e o
/// disco 0, nao derivar o nome Linux do indice do Windows —, cometido no
/// terceiro. Numa instalacao em outra letra, o `chkdsk` de B-6 conferiria o
/// volume errado e a origem sairia como desconhecida.
///
/// `%SystemDrive%` e uma variavel de ambiente **do sistema**, e nao do console
/// de quem chamou: ela atravessa a elevacao por UAC, ao contrario do ambiente
/// que a §C-7 discute. Sem ela, `'C'` e a suposicao menos ruim que sobra — e
/// ela aparece como origem desconhecida em vez de silenciosamente errada.
fn letra_do_sistema() -> char {
    std::env::var_os("SystemDrive")
        .and_then(|valor| valor.to_string_lossy().chars().next())
        .filter(|letra| letra.is_ascii_alphabetic())
        .map(|letra| letra.to_ascii_uppercase())
        .unwrap_or('C')
}

/// O nome que o Linux da ao disco de origem, pelas duas fontes de §4.5.
///
/// Uma leitura que falhe nao derruba o pre-voo: a imagem pode estar num setor
/// ruim, e o resultado disso e o nome ficar por determinar — que ja e um
/// desfecho previsto e dito na tela.
///
/// A sondagem entra na lista desde a E12, e quem decide a precedencia e
/// [`blkdev::nome_do_disco`]: ela ganha, e uma divergencia com as imagens sai
/// na tela (SD-5). Montar a lista aqui e decidir la e deliberado — a regra e
/// uma so, e ela vale igual para este comando e para o `arca restore`.
fn descobrir_o_disco(
    arquivos: &dyn Arquivos,
    raiz_do_vault: &Path,
    pastas: &[Pasta],
    placa: &NumeroDaPlaca,
    origem: &DiscoFisico,
) -> DiscoDeOrigem {
    let listas = fontes_do_oraculo(arquivos, raiz_do_vault, pastas, placa);

    match blkdev::nome_do_disco(&origem.modelo, &listas) {
        Ok(achado) => DiscoDeOrigem::Descoberto(achado),
        Err(porque) => DiscoDeOrigem::PorDeterminar(porque),
    }
}

/// Todo `blkdev.list` que vale para este computador: o da sondagem dele e os
/// das imagens dele.
///
/// # So a sondagem e as imagens deste computador (WPC-663, WPC-667)
///
/// O dispositivo guarda a sondagem de cada computador apresentado a ele, e a
/// de outro descreve os discos de outro. Ela fica de fora mesmo quando o
/// modelo do disco e o mesmo nos dois: e justamente ai que ela daria um nome
/// que ninguem mediu aqui (ADR-0030). As imagens seguem a mesma regra desde a
/// WPC-667, com o dono lido do `Info-dmi.txt` de cada uma.
///
/// Publica porque o `arca restore` precisa **da mesma lista**, e nao de uma
/// parecida: e ela que resolve o nome do disco de destino (R-2) e o do proprio
/// dispositivo, na recusa que a revisao da E9 achou. Duas listas montadas em
/// lugares diferentes divergiriam — e a divergencia apareceria como um comando
/// achando o disco que o outro nao acha, sobre a mesma maquina.
pub fn fontes_do_oraculo(
    arquivos: &dyn Arquivos,
    raiz_do_vault: &Path,
    pastas: &[Pasta],
    placa: &NumeroDaPlaca,
) -> Vec<blkdev::Lista> {
    // A sondagem primeiro na lista, e isso e so ordem de leitura: quem decide
    // a precedencia e [`blkdev::nome_do_disco`], que filtra por fonte em vez
    // de confiar na posicao.
    let sondagem = crate::sondagem::ler(arquivos, raiz_do_vault, placa);

    // So as imagens deste computador, pelo mesmo motivo da sondagem: o
    // `blkdev.list` de uma imagem de outro descreve os discos de la
    // (WPC-667). A imagem sem dono legivel fica de fora junto, porque nada
    // prova que ela saiu daqui — e um nome que entra numa receita nao sai de
    // uma fonte que ninguem sabe de onde e.
    let das_imagens = pastas
        .iter()
        .filter(|pasta| pasta.e_imagem() && pasta.placa.as_ref() == Some(placa))
        .filter_map(|pasta| {
            let caminho = raiz_do_vault.join(&pasta.nome).join(blkdev::ARQUIVO);
            arquivos
                .ler_texto_alheio(&caminho)
                .ok()
                .map(|texto| blkdev::Lista {
                    fonte: blkdev::Fonte::Imagem(pasta.nome.clone()),
                    texto,
                })
        });

    sondagem.into_iter().chain(das_imagens).collect()
}

/// A receita de backup inteira, so no `--dry-run`.
fn ensaio_das_receitas(
    contexto: &Contexto,
    nome: &Nome,
    disco: &DiscoDeOrigem,
    placa: &NumeroDaPlaca,
) -> Resultado<String> {
    // Sem nome de disco descoberto, o ensaio imprime a receita com um disco de
    // **exemplo** e diz isso. Recusar seria pior: quem quer conferir a forma da
    // receita antes do primeiro backup nao tem `blkdev.list` de onde tirar o
    // nome.
    let (o_disco, origem) = match disco {
        DiscoDeOrigem::Descoberto(achado) => (achado.disco.clone(), Some(achado)),
        DiscoDeOrigem::PorDeterminar(_) => (
            Disco::novo(DISCO_DE_EXEMPLO).map_err(Erro::ReceitaRecusada)?,
            None,
        ),
    };

    // O selo de verdade nasce ao armar, na E7. Este e de ensaio, e a saida o
    // diz — ver [`Selo::de_ensaio`].
    let selo = Selo::de_ensaio();

    let backup = Receita::montar(&Pedido {
        operacao: Operacao::Backup,
        nome: Some(nome.clone()),
        disco: Some(o_disco.clone()),
        computador: placa.clone(),
        selo: selo.clone(),
    })
    .map_err(Erro::ReceitaRecusada)?;

    contexto.registro.info(format!(
        "ensaio de backup `{nome}` · disco {o_disco}{} · receita de {} caracteres · validada por C-2",
        match origem {
            Some(achado) => format!(" ({achado})"),
            None => " (de exemplo)".to_string(),
        },
        backup.comando().chars().count()
    ));

    Ok(montar(&Ensaio {
        nome,
        disco: &o_disco,
        origem,
        backup: &backup,
    }))
}

/// O ensaio inteiro, em texto.
pub fn montar(ensaio: &Ensaio) -> String {
    let mut saida = String::new();

    // "Nem desarmado" fica: no ensaio C-1 nao acontece, e o `--dry-run` deste
    // projeto ja mentiu uma vez sobre exatamente isso (§11).
    saida.push_str("\nEnsaio (--dry-run): nada foi gravado, armado nem desarmado.\n");

    // O disco de exemplo e o unico caso em que a receita abaixo nao serviria
    // por causa do disco, e e o unico em que o ensaio fala dele.
    if ensaio.origem.is_none() {
        saida.push_str(&format!(
            "O disco {} na receita e so exemplo: o disco de origem nao foi identificado.\n",
            ensaio.disco
        ));
    }

    saida.push_str(&secao(ensaio.nome, ensaio.backup));

    // O selo de ensaio e so zeros, e o de verdade nasce ao armar, de uma
    // fonte de entropia do sistema: e ele que liga o job ao desfecho. A tela
    // dizia isso ate a WPC-670 (08/12/2026); saiu por ser detalhe de dentro.
    // A receita de restauracao nao sai daqui porque e montada com o disco de
    // destino, que este comando nao escolhe.
    saida.push_str("\nA receita de restauracao:  arca restore --dry-run\n");

    saida
}

/// Uma receita: o que o Clonezilla executa, e como ela entra no `grub.cfg`.
///
/// As duas formas, e nao so uma. A primeira e o que se lê para conferir se a
/// operacao esta certa; a segunda e o que de fato vai para o disco, com o
/// aninhamento de aspas que C-2 existe para proteger. Conferir a receita numa
/// forma e gravar a outra foi o que deixou o `--dry-run` mentir uma vez.
fn secao(nome: &Nome, receita: &Receita) -> String {
    format!(
        "\nReceita de backup de {nome}, a que o comando sem --dry-run armaria:\n\n    {}\n\nNa linha do grub.cfg:\n\n    {}\n",
        receita.comando(),
        receita.parametros_do_grub()
    )
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::adaptadores::RelogioDoSistema;
    use crate::duplos::{
        ArquivosEmMemoria, ConsoleDeMentira, DiscosDeMentira, EntropiaDeMentira, FirmwareDeMentira,
        NOME_DO_WPC_NO_DISPOSITIVO, PLACA_DO_NOTE, ParticionadorDeMentira, RelogioParado,
        SistemaDeMentira, firmware_sem_a_entrada,
    };
    use crate::portas::Volume;
    use crate::prevoo::RecusaDoPreVoo;
    use crate::registro::Registro;

    fn dispositivo_conectado() -> Dispositivo {
        dispositivo::encontrar(&DiscosDeMentira::com_dispositivo()).unwrap()
    }

    fn receita(operacao: Operacao) -> Receita {
        Receita::montar(&Pedido {
            computador: crate::duplos::placa_do_wpc(),
            operacao,
            nome: Some(Nome::novo("2026-08-22_Apps").unwrap()),
            disco: Some(Disco::novo(DISCO_DE_EXEMPLO).unwrap()),
            selo: Selo::de_ensaio(),
        })
        .unwrap()
    }

    /// O ensaio com o nome do disco vindo da fonte dada, ou de exemplo.
    fn ensaio_montado_com(origem: Option<blkdev::Origem>) -> String {
        let nome = Nome::novo("2026-08-22_Apps").unwrap();
        let disco = Disco::novo(DISCO_DE_EXEMPLO).unwrap();
        let backup = receita(Operacao::Backup);

        let achado = origem.map(|origem| blkdev::NomeDoDisco {
            disco: disco.clone(),
            origem,
            sobra: None,
        });

        montar(&Ensaio {
            nome: &nome,
            disco: &disco,
            origem: achado.as_ref(),
            backup: &backup,
        })
    }

    fn da_imagem() -> blkdev::Origem {
        blkdev::Origem::LidoDaImagem {
            imagem: "2026-08-21_WindowsCompleto".to_string(),
            modelo: "KINGSTON SNV3S500G".to_string(),
        }
    }

    fn da_sondagem() -> blkdev::Origem {
        blkdev::Origem::LidoDaSondagem {
            modelo: "KINGSTON SNV3S500G".to_string(),
            quando: Some(crate::duplos::momento("2026-08-24T11:58:22")),
            divergencia: None,
        }
    }

    fn ensaio_montado() -> String {
        ensaio_montado_com(Some(da_imagem()))
    }

    #[test]
    fn o_ensaio_nomeia_a_imagem_antes_da_receita() {
        // Quem lê precisa saber sobre o que a receita fala antes de ler a
        // receita — nao depois, achando o nome no meio de uma linha de 700
        // caracteres. O dispositivo ja saiu no pre-voo, logo acima (WPC-670).
        let saida = ensaio_montado();
        assert!(
            saida.contains("Receita de backup de 2026-08-22_Apps"),
            "{saida}"
        );
    }

    #[test]
    fn o_ensaio_imprime_a_receita_de_backup_inteira() {
        // O criterio de aceite da etapa. "Inteira" quer dizer que o que sai
        // impresso e a string que seria gravada, e nao um resumo dela.
        let saida = ensaio_montado();
        let esperada = receita(Operacao::Backup);

        assert!(
            saida.contains(esperada.comando()),
            "faltou a receita de backup inteira:\n{saida}"
        );
        assert!(
            saida.contains(&esperada.parametros_do_grub()),
            "faltou a linha do grub.cfg:\n{saida}"
        );
    }

    #[test]
    fn o_ensaio_diz_que_e_ensaio_e_que_nada_foi_armado() {
        let saida = ensaio_montado();
        assert!(saida.contains("--dry-run"), "{saida}");
        assert!(saida.contains("nada foi gravado, armado"), "{saida}");

        // O ensaio nao desarma, e diz isso. E a unica coisa que o §5.2 mostra
        // acontecendo antes do julgamento, e o `--dry-run` deste projeto ja
        // mentiu sobre exatamente ela uma vez (§11).
        assert!(saida.contains("nem desarmado"), "{saida}");

        // **Nenhuma frase do ensaio pode adiar o armar para uma etapa
        // futura.** Ate a E6 o rodape dizia "Armar e a etapa E7", e aquilo era
        // verdade; no instante em que a E7 ficou pronta, virou a pior mentira
        // que um `--dry-run` pode contar — uma afirmacao sobre o que o comando
        // de verdade faz. Este teste e o que impede a proxima frase dessas de
        // sobreviver a etapa que a torna falsa.
        assert!(
            !saida.contains("etapa E7"),
            "o ensaio ainda adia o armar para uma etapa que ja chegou:\n{saida}"
        );
    }

    #[test]
    fn o_ensaio_so_fala_do_disco_quando_ele_e_de_exemplo() {
        // O padrao da E3: uma receita que nomeasse um disco suposto sem dizer
        // que e suposto seria pior do que nao imprimir nada. Descoberto, o
        // disco ja saiu no pre-voo logo acima, e o ensaio nao o repete — nem a
        // fonte do nome, que vai para o `arca.log` desde a WPC-670 e ja mentiu
        // aqui uma vez, no marco da E12 (ver [`Ensaio`]).
        for descoberto in [
            ensaio_montado_com(Some(da_imagem())),
            ensaio_montado_com(Some(da_sondagem())),
        ] {
            assert!(!descoberto.contains("exemplo"), "{descoberto}");
            assert!(!descoberto.contains("lido d"), "{descoberto}");
            assert!(!descoberto.contains("blkdev.list"), "{descoberto}");
        }

        let de_exemplo = ensaio_montado_com(None);
        assert!(
            de_exemplo.contains("O disco nvme0n1 na receita e so exemplo"),
            "faltou dizer que esta receita nao vale:\n{de_exemplo}"
        );
    }

    #[test]
    fn o_ensaio_e_curto_e_sem_id_de_regra() {
        // WPC-670: fora a receita, que e o que o ensaio existe para mostrar,
        // nenhuma linha passa de 80 colunas nem traz o ID de uma regra.
        let backup = receita(Operacao::Backup);
        for saida in [ensaio_montado(), ensaio_montado_com(None)] {
            for proibido in ["(B-", "(C-", "C-1 ", "P-7"] {
                assert!(!saida.contains(proibido), "`{proibido}` na tela:\n{saida}");
            }
            for texto in saida.lines() {
                if texto.trim() == backup.comando() || texto.trim() == backup.parametros_do_grub() {
                    continue;
                }
                assert!(texto.chars().count() <= 80, "linha longa: {texto}");
            }
        }
    }

    #[test]
    fn o_ensaio_sai_com_o_selo_de_ensaio() {
        // Ate a WPC-670 uma linha explicava que o selo era de ensaio; desde
        // 08/12/2026 basta o cabecalho do ensaio, e o selo continua de zeros.
        let saida = ensaio_montado();
        assert!(saida.contains("Ensaio (--dry-run)"), "{saida}");
        assert!(saida.contains("ARCA_SELO=0000000000000000"), "{saida}");
    }

    #[test]
    fn o_ensaio_so_imprime_a_receita_que_este_comando_arma() {
        // Da E3 a E8 este ensaio imprimia tambem a de restauracao, marcada
        // como "quem a arma e a etapa E9" — e a frase virou mentira no
        // instante em que a E9 ficou pronta. O `arca restore --dry-run` monta
        // aquela receita com o disco de **destino**, que este comando nem
        // escolhe.
        let saida = ensaio_montado();

        assert!(saida.contains("o comando sem --dry-run armaria"), "{saida}");
        assert!(
            !saida.contains("etapa E9"),
            "a E9 existe; nenhuma frase pode continuar prometendo-a:\n{saida}"
        );
        assert!(
            !saida.contains(receita(Operacao::Restauracao).comando()),
            "a receita de restauracao nao sai mais daqui:\n{saida}"
        );
        assert!(
            saida.contains("arca restore --dry-run"),
            "e o ensaio tem de dizer onde ela esta:\n{saida}"
        );
    }

    #[test]
    fn a_tela_de_armado_termina_no_aviso_de_c9() {
        // C-9: remover o dispositivo antes de religar e a ultima coisa que a
        // pessoa lê antes de a tela apagar. Desde a WPC-670 nada vem depois
        // dele.
        let armado = armar::Armado {
            caminho_do_estado: std::path::PathBuf::from(r"R:\arca\estado.json"),
            caminho_do_grub: std::path::PathBuf::from(r"R:\boot\grub\grub.cfg"),
            selo: Selo::novo("a3f1c9e07b2d4856").unwrap(),
            entrada: armar::Entrada::JaEraDoArca,
            identificador: "{f4057bd0-65a4-11f1-b0f1-aa4ed9bd2b34}".to_string(),
            alvo: crate::firmware::Alvo::ParticaoComLetra('R'),
            caminho_do_desfecho: r"E:\ARCA-LOGS\backup-2026-08-22_Apps\arca-fim.txt".into(),
            pasta_do_desfecho: "backup-2026-08-22_Apps".to_string(),
        };

        let saida = montar_o_armado(&armado);

        assert!(
            saida.ends_with(armar::montar_o_fim(Operacao::Backup)),
            "{saida}"
        );
        assert!(
            saida.ends_with(
                "AO TERMINAR, o computador desliga: remova o dispositivo antes de religar.\n"
            ),
            "{saida}"
        );
        assert!(saida.contains("NAO DESLIGUE"), "{saida}");
        assert!(
            !saida.contains("a3f1c9e07b2d4856"),
            "o selo na tela: {saida}"
        );
    }

    // ───────────────────────── o comando inteiro ─────────────────────────

    struct Bancada {
        arquivos: ArquivosEmMemoria,
        discos: DiscosDeMentira,
        firmware: FirmwareDeMentira,
        relogio: RelogioParado,
        sistema: SistemaDeMentira,
        entropia: EntropiaDeMentira,
        console: ConsoleDeMentira,

        /// A quinta porta. Nenhum destes comandos a usa — ela existe aqui
        /// porque o `Contexto` e um so, e o duplo **registra** o que lhe
        /// mandaram fazer: com ele na bancada, `particionou()` e uma
        /// pergunta que qualquer teste pode fazer.
        particionador: ParticionadorDeMentira,
        registro: Registro,
    }

    impl Bancada {
        fn nova(discos: DiscosDeMentira) -> Bancada {
            Bancada::com(discos, ArquivosEmMemoria::novo())
        }

        fn com_firmware(mut self, firmware: FirmwareDeMentira) -> Bancada {
            self.firmware = firmware;
            self
        }

        /// O que o usuario digita na confirmacao de S-2.
        fn digitando(mut self, linhas: &[&str]) -> Bancada {
            self.console = ConsoleDeMentira::respondendo(linhas);
            self
        }

        fn com(discos: DiscosDeMentira, arquivos: ArquivosEmMemoria) -> Bancada {
            Bancada {
                arquivos,
                discos,
                firmware: FirmwareDeMentira::novo(),
                relogio: RelogioParado::em("2026-08-22T11:42:03"),
                sistema: SistemaDeMentira::novo(),
                entropia: EntropiaDeMentira::com(&[0xa3, 0xf1, 0xc9, 0xe0, 0x7b, 0x2d, 0x48, 0x56]),
                console: ConsoleDeMentira::mudo(),
                particionador: ParticionadorDeMentira::desta_mesa(),
                registro: Registro::em(
                    std::env::temp_dir().join(format!(
                        "arca-backup-{}-{:?}",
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

    /// O `ARCAVAULT` desta mesa, como o pre-voo o encontra: com as imagens, e
    /// conhecendo o `WPC` (WPC-665).
    fn vault_com_as_imagens() -> ArquivosEmMemoria {
        ArquivosEmMemoria::novo()
            .com(NOME_DO_WPC_NO_DISPOSITIVO, "WPC\n")
            .com(r"E:\2026-08-21_WindowsCompleto\MD5SUMS", "abc")
            .com(r"E:\2026-08-21_WindowsCompleto\blkdev.list", BLKDEV)
            // Do `WPC`: desde a WPC-667 so o `blkdev.list` de imagem deste
            // computador da nome de disco.
            .com(
                r"E:\2026-08-21_WindowsCompleto\Info-dmi.txt",
                &crate::duplos::info_dmi(crate::duplos::PLACA_DO_WPC),
            )
            .com(r"E:\ARCA-TESTE-03\MD5SUMS", "abc")
    }

    /// O `blkdev.list` do dispositivo, com as colunas reais do `lsblk`.
    const BLKDEV: &str = concat!(
        "KNAME     NAME          SIZE TYPE FSTYPE   MOUNTPOINT                           MODEL\n",
        "sda       sda         238.5G disk                                               KGSSE100256\n",
        "nvme0n1   nvme0n1     465.8G disk                                               KINGSTON SNV3S500G\n",
    );

    /// Um `{fwbootmgr}` sem boot unico, como o `bcdedit` o enumera.
    const FWBOOTMGR_INERTE: &str = concat!(
        "\r\nGerenciador de Inicializacao de Firmware\r\n",
        "----------------------------------------\r\n",
        "identificador           {fwbootmgr}\r\n",
        "displayorder            {bootmgr}\r\n",
        "timeout                 1\r\n"
    );

    const GRUB_INERTE: &str = include_str!("../../recursos/capturas/grub-inerte-arcaboot.cfg");

    /// O `bcdedit` desta maquina: entrada `ARCA`, sem boot unico antes do
    /// armar e com ele depois.
    const FIRMWARE_PT: &str = include_str!("../../recursos/capturas/bcdedit-enum-firmware-pt.txt");

    /// O `bcdedit` desta maquina, **modelado**: o comando desarma e depois
    /// arma, e as duas escritas caem no mesmo `{fwbootmgr}`.
    ///
    /// A ordem permanente e a medida em 22/08/2026 — so o `{bootmgr}`, com a
    /// entrada do ARCA **fora** dela. E sobre essa configuracao que o boot
    /// unico tem de funcionar (C-5).
    fn firmware_que_obedece() -> FirmwareDeMentira {
        FirmwareDeMentira::novo()
            .respondendo("firmware", FIRMWARE_PT)
            .modelando_o_fwbootmgr(&["{bootmgr}"])
    }

    fn bancada_completa() -> Bancada {
        Bancada::com(
            DiscosDeMentira::com_dispositivo(),
            vault_com_as_imagens().com(r"R:\boot\grub\grub.cfg", GRUB_INERTE),
        )
        .com_firmware(firmware_que_obedece())
    }

    #[test]
    fn sem_confirmacao_digitada_nada_e_armado() {
        // S-2. O caminho que **nao** pode existir: o pre-voo passa, a pessoa
        // nao digita o nome, e a maquina reinicia mesmo assim. Aqui ninguem
        // digitou nada, que e o que um `stdin` fechado produz.
        let bancada = bancada_completa();

        match executar(&bancada.contexto(false), "2026-08-22_Apps").unwrap_err() {
            Erro::ConfirmacaoNaoBate { esperado, digitado } => {
                assert_eq!(esperado, "2026-08-22_Apps");
                assert_eq!(digitado, "");
            }
            outro => panic!("esperava a confirmacao recusada, veio {outro}"),
        }

        assert!(
            bancada
                .arquivos
                .conteudo_de(r"R:\arca\estado.json")
                .is_none(),
            "gravou estado de job sem confirmacao"
        );
        assert_eq!(
            bancada
                .arquivos
                .conteudo_de(r"R:\boot\grub\grub.cfg")
                .as_deref(),
            Some(GRUB_INERTE),
            "armou o grub.cfg sem confirmacao"
        );
        // O desarmar de C-1 escreve no firmware, e tem de escrever — o que
        // nao pode e uma escrita que **arme**.
        let escritas = bancada.firmware.executados.borrow();
        assert!(
            escritas
                .iter()
                .all(|argumentos| argumentos.first().map(String::as_str) == Some("/deletevalue")),
            "escreveu no firmware alem do desarmar de C-1: {escritas:?}"
        );
        assert_eq!(bancada.sistema.reinicios(), 0, "reiniciou sem confirmacao");
    }

    #[test]
    fn a_confirmacao_e_o_nome_por_extenso_e_nunca_um_s() {
        // S-2 na letra. `s`, `sim` e o prefixo do nome sao todos recusados —
        // e todos deixam o dispositivo como estava.
        for digitado in ["s", "S", "sim", "2026-08-22", "2026-08-22_apps", ""] {
            let bancada = bancada_completa().digitando(&[digitado]);

            assert!(
                matches!(
                    executar(&bancada.contexto(false), "2026-08-22_Apps"),
                    Err(Erro::ConfirmacaoNaoBate { .. })
                ),
                "`{digitado}` foi aceito como confirmacao"
            );
            assert_eq!(bancada.sistema.reinicios(), 0);
        }
    }

    #[test]
    fn com_a_confirmacao_certa_o_comando_arma_e_so_entao_reinicia() {
        // O caminho inteiro da E7. A ordem importa e esta coberta em
        // `crate::armar`; o que se cobra aqui e que o comando faca as tres
        // coisas e **reinicie por ultimo**.
        let bancada = bancada_completa().digitando(&["2026-08-22_Apps"]);

        executar(&bancada.contexto(false), "2026-08-22_Apps").expect("arma e reinicia");

        let estado = bancada
            .arquivos
            .conteudo_de(r"R:\arca\estado.json")
            .expect("estado gravado");
        assert!(estado.contains("\"selo\": \"a3f1c9e07b2d4856\""));
        assert!(estado.contains("\"situacao\": \"armado\""));

        let grub = bancada
            .arquivos
            .conteudo_de(r"R:\boot\grub\grub.cfg")
            .expect("grub gravado");
        assert!(grub.contains("set default=\"arca-backup\""));
        assert!(grub.contains("ARCA_SELO=a3f1c9e07b2d4856"));

        assert!(
            bancada
                .firmware
                .executados
                .borrow()
                .iter()
                .any(|argumentos| argumentos.contains(&"bootsequence".to_string())),
            "nao marcou o boot unico"
        );
        assert_eq!(bancada.sistema.reinicios(), 1);
    }

    // ─────────── a etiqueta do Windows nao recusa (WPC-693) ───────────

    /// A bancada completa, com o disco do dispositivo etiquetado pelo Windows
    /// como `Removable Media`.
    fn bancada_com_midia_removivel() -> Bancada {
        Bancada::com(
            DiscosDeMentira::com_dispositivo()
                .com_discos(crate::duplos::discos_desta_mesa_com_midia_removivel()),
            vault_com_as_imagens().com(r"R:\boot\grub\grub.cfg", GRUB_INERTE),
        )
        .com_firmware(firmware_que_obedece())
    }

    #[test]
    fn o_backup_arma_num_dispositivo_que_o_windows_chama_de_midia_removivel() {
        // Ate 09/12/2026 o pre-voo recusava este dispositivo antes da
        // confirmacao, com a tela mandando usar um SSD ou HD externo. A
        // etiqueta nunca teve medicao por tras, e um pendrive preparado e um
        // dispositivo: quem julga e a releitura do `armar`, e aqui o firmware
        // do duplo grava.
        let bancada = bancada_com_midia_removivel().digitando(&["2026-08-22_Apps"]);

        executar(&bancada.contexto(false), "2026-08-22_Apps").expect("arma e reinicia");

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
    fn o_ensaio_do_backup_passa_com_midia_removivel() {
        let bancada = bancada_com_midia_removivel();

        executar(&bancada.contexto(true), "2026-08-22_Apps").expect("o ensaio passa");

        assert!(
            bancada.firmware.executados().is_empty(),
            "o ensaio escreveu no firmware: {:?}",
            bancada.firmware.executados()
        );
        assert_eq!(bancada.sistema.reinicios(), 0);
    }

    #[test]
    fn um_bcdedit_que_nao_grava_o_device_recusa_depois_da_confirmacao_sem_armar_nada() {
        // O custo aceito em 09/12/2026 (WPC-687): sem a recusa pela etiqueta,
        // o "nao" de um computador que nao grava o `device` chega **depois** de
        // a pessoa digitar o nome. Aqui a entrada `ARCA` aponta para `Z:`, o
        // `bcdedit` responde "êxito" ao `/set device`, e a releitura mostra o
        // mesmo `Z:`. A tela diz o texto aprovado, e nada fica armado.
        let bancada = Bancada::com(
            DiscosDeMentira::com_dispositivo(),
            vault_com_as_imagens().com(r"R:\boot\grub\grub.cfg", GRUB_INERTE),
        )
        .com_firmware(
            FirmwareDeMentira::novo()
                .respondendo(
                    "firmware",
                    &FIRMWARE_PT.replace("partition=R:", "partition=Z:"),
                )
                .modelando_o_fwbootmgr(&["{bootmgr}"]),
        )
        .digitando(&["2026-08-22_Apps"]);

        let erro = executar(&bancada.contexto(false), "2026-08-22_Apps").unwrap_err();

        assert!(
            matches!(erro, Erro::AlvoDoFirmwareRecusado { .. }),
            "veio {erro}"
        );
        assert_eq!(
            format!("erro: {erro}"),
            "erro: a entrada de boot deste computador nao aceitou apontar para o dispositivo. \
             Nada foi armado. Use outro dispositivo"
        );
        assert_eq!(bancada.console.lidas.get(), 1, "a confirmacao vem antes");
        assert!(
            bancada
                .arquivos
                .conteudo_de(r"R:\arca\estado.json")
                .is_none(),
            "gravou estado de job"
        );
        assert_eq!(
            bancada
                .arquivos
                .conteudo_de(r"R:\boot\grub\grub.cfg")
                .as_deref(),
            Some(GRUB_INERTE),
            "armou o grub.cfg"
        );
        assert!(
            !bancada
                .firmware
                .executados()
                .iter()
                .any(
                    |argumentos| argumentos.contains(&"bootsequence".to_string())
                        && argumentos.first().map(String::as_str) == Some("/set")
                ),
            "marcou o boot unico"
        );
        assert_eq!(bancada.sistema.reinicios(), 0);
    }

    #[test]
    fn um_armar_que_falha_no_meio_nao_reinicia() {
        // O que separa este comando de um que dispara o reinicio sem saber se
        // armou. Aqui o `bcdedit` responde "êxito" e a releitura mostra que a
        // marca nao pegou — e a maquina fica onde esta.
        let bancada = Bancada::com(
            DiscosDeMentira::com_dispositivo(),
            vault_com_as_imagens().com(r"R:\boot\grub\grub.cfg", GRUB_INERTE),
        )
        .com_firmware(
            // Um firmware que responde "êxito" e **nao** poe a marca: o
            // `{fwbootmgr}` sai sempre inerte, escreva-se o que se escrever.
            FirmwareDeMentira::novo()
                .respondendo("firmware", FIRMWARE_PT)
                .respondendo("{fwbootmgr}", FWBOOTMGR_INERTE),
        )
        .digitando(&["2026-08-22_Apps"]);

        assert!(matches!(
            executar(&bancada.contexto(false), "2026-08-22_Apps").unwrap_err(),
            Erro::BootUnicoNaoArmou { .. }
        ));
        assert_eq!(
            bancada.sistema.reinicios(),
            0,
            "reiniciou sem saber se tinha armado"
        );
    }

    #[test]
    fn sem_nome_de_disco_o_comando_recusa_antes_da_confirmacao() {
        // A pendencia que a E6 deixou, decidida: recusar, e nao pedir. Um
        // nome de disco do Linux digitado do lado Windows nao tem oraculo, e a
        // recusa acontece **antes** de a pessoa digitar o nome inteiro.
        let bancada = Bancada::com(
            DiscosDeMentira::com_dispositivo(),
            // Sem `blkdev.list`: nao ha de onde lê o nome do disco.
            ArquivosEmMemoria::novo()
                .com(NOME_DO_WPC_NO_DISPOSITIVO, "WPC\n")
                .com(r"E:\2026-08-21_WindowsCompleto\MD5SUMS", "abc")
                .com(r"R:\boot\grub\grub.cfg", GRUB_INERTE),
        )
        .com_firmware(firmware_que_obedece())
        .digitando(&["2026-08-22_Apps"]);

        assert!(matches!(
            executar(&bancada.contexto(false), "2026-08-22_Apps").unwrap_err(),
            Erro::DiscoDeOrigemPorDeterminar { .. }
        ));
        assert_eq!(
            bancada.console.lidas.get(),
            0,
            "pediu a confirmacao antes de saber que ia recusar"
        );
        assert!(
            bancada
                .arquivos
                .conteudo_de(r"R:\arca\estado.json")
                .is_none()
        );
    }

    #[test]
    fn com_sobra_no_disco_de_origem_o_comando_recusa_antes_da_confirmacao() {
        // WPC-673. O `CARR` armou um backup com `zfs_member` na linha do
        // disco inteiro, e o Clonezilla parou duas vezes pedindo Enter e
        // entregou uma imagem reprovada. A recusa vem antes de a pessoa digitar
        // o nome, e nada e armado.
        let com_sobra = concat!(
            "KNAME     NAME          SIZE TYPE FSTYPE     MOUNTPOINT MODEL\n",
            "nvme0n1   nvme0n1     465.8G disk zfs_member            KINGSTON SNV3S500G\n",
        );
        let bancada = Bancada::com(
            DiscosDeMentira::com_dispositivo(),
            vault_com_as_imagens()
                .com(r"E:\2026-08-21_WindowsCompleto\blkdev.list", com_sobra)
                .com(r"R:\boot\grub\grub.cfg", GRUB_INERTE),
        )
        .com_firmware(firmware_que_obedece())
        .digitando(&["2026-08-22_Apps"]);

        match executar(&bancada.contexto(false), "2026-08-22_Apps").unwrap_err() {
            Erro::SobraNoDiscoDeOrigem { disco, sobra } => {
                assert_eq!(disco, "nvme0n1");
                assert_eq!(sobra, "zfs_member");
            }
            outro => panic!("esperava a recusa pela sobra, veio {outro}"),
        }
        assert_eq!(
            bancada.console.lidas.get(),
            0,
            "pediu a confirmacao antes de saber que ia recusar"
        );
        assert!(
            bancada
                .arquivos
                .conteudo_de(r"R:\arca\estado.json")
                .is_none()
        );
        assert_eq!(bancada.sistema.reinicios(), 0);
    }

    #[test]
    fn o_pre_voo_desarma_de_verdade_como_c1_manda() {
        // C-1 nao e condicional a chegar ao armar: desarmar e o primeiro passo
        // de todo comando. Um dispositivo armado com receita velha nao pode
        // sair daqui com "pre-voo concluido" e continuar com a receita velha —
        // e isto vale mesmo quando a confirmacao recusa logo depois, que e o
        // caso construido aqui.
        let armado = include_str!("../../recursos/capturas/grub-backup-arca-teste-03.cfg");
        let bancada = Bancada::com(
            DiscosDeMentira::com_dispositivo(),
            vault_com_as_imagens().com(r"R:\boot\grub\grub.cfg", armado),
        )
        .com_firmware(firmware_que_obedece());

        assert!(matches!(
            executar(&bancada.contexto(false), "2026-08-22_Apps").unwrap_err(),
            Erro::ConfirmacaoNaoBate { .. }
        ));

        assert_eq!(
            bancada
                .arquivos
                .conteudo_de(r"R:\boot\grub\grub.cfg")
                .as_deref(),
            Some(GRUB_INERTE),
            "o pre-voo disse que desarmou e nao desarmou"
        );
    }

    #[test]
    fn a_recusa_do_pre_voo_nao_esconde_que_o_desarmar_aconteceu() {
        // Achado pela revisao da E6, e e o espelho do defeito que a execucao
        // real tinha pegado. Corrigida a linha que dizia "ok" sem desarmar, o
        // desarmar passou a acontecer **antes** das recusas do pre-voo — e,
        // com a recusa subindo como erro, nada era impresso. Quem rodasse
        // `arca backup <nome-que-ja-existe>` num dispositivo armado veria so
        // "ja ha uma imagem chamada ...", e o job armado teria sumido em
        // silencio. A acao acontecia e a saida nao contava.
        let armado = include_str!("../../recursos/capturas/grub-backup-arca-teste-03.cfg");
        let bancada = Bancada::com(
            DiscosDeMentira::com_dispositivo(),
            vault_com_as_imagens().com(r"R:\boot\grub\grub.cfg", armado),
        )
        .com_firmware(FirmwareDeMentira::novo().respondendo("{fwbootmgr}", FWBOOTMGR_INERTE));

        // Um nome que B-3 recusa: a imagem ja existe.
        let erro = executar(&bancada.contexto(false), "2026-08-21_WindowsCompleto").unwrap_err();
        assert!(matches!(erro, Erro::PreVooRecusou(_)), "veio {erro}");

        // O desarmar aconteceu — C-1 e incondicional...
        assert_eq!(
            bancada
                .arquivos
                .conteudo_de(r"R:\boot\grub\grub.cfg")
                .as_deref(),
            Some(GRUB_INERTE),
            "a recusa pulou o desarmar, e C-1 diz incondicionalmente"
        );

        // ...e o cabecalho ja tinha sido montado quando a recusa subiu. Isso
        // se prova pela ordem: o cabecalho nao depende do julgamento, e a
        // funcao que o monta e chamada antes dele.
        let havia_receita = crate::desarme::Desarme {
            caminho_do_grub: std::path::PathBuf::from(r"R:\boot\grub\grub.cfg"),
            blocos_removidos: 1,
            default_devolvido: true,
            grub_regravado: true,
            boot_unico: crate::desarme::MarcaDeBootUnico::NaoHavia,
        };
        let cabecalho = crate::prevoo::montar_cabecalho(&crate::prevoo::Cabecalho {
            dispositivo: &dispositivo_conectado(),
            nome: &Nome::novo("2026-08-21_WindowsCompleto").unwrap(),
            espaco: crate::espaco::avaliar(0, 1000, 1_000_000),
            desarme: Some(&havia_receita),
        });

        // A linha e a que `crate::desarme` monta para quando havia receita,
        // e nao um texto copiado dela.
        assert!(
            cabecalho.contains(&desarme::linha_do_desarme(Some(&havia_receita))),
            "o cabecalho nao conta que desarmou:\n{cabecalho}"
        );
    }

    #[test]
    fn o_ensaio_nao_desarma_nem_diz_que_desarmou() {
        // `--dry-run` e flag de primeira classe: no ensaio nada acontece, e a
        // saida nao pode dizer que aconteceu.
        let armado = include_str!("../../recursos/capturas/grub-backup-arca-teste-03.cfg");
        let bancada = Bancada::com(
            DiscosDeMentira::com_dispositivo(),
            vault_com_as_imagens().com(r"R:\boot\grub\grub.cfg", armado),
        )
        .com_firmware(
            FirmwareDeMentira::novo()
                .respondendo("firmware", FIRMWARE_PT)
                .respondendo("{fwbootmgr}", FWBOOTMGR_INERTE),
        );

        executar(&bancada.contexto(true), "2026-08-22_Apps").expect("o ensaio roda");

        assert_eq!(
            bancada
                .arquivos
                .conteudo_de(r"R:\boot\grub\grub.cfg")
                .as_deref(),
            Some(armado),
            "o ensaio desarmou o dispositivo"
        );
        assert!(
            bancada.firmware.executados.borrow().is_empty(),
            "o ensaio mandou o bcdedit fazer alguma coisa"
        );
    }

    #[test]
    fn o_pre_voo_confere_o_volume_do_sistema_e_nao_o_do_dispositivo() {
        // E o `C:` que o Clonezilla vai lê. Conferir o `E:` daria um `ok`
        // sobre o disco errado — e um sistema de arquivos sujo no `C:` e o que
        // faz a imagem sair com estado inconsistente dentro.
        let bancada = bancada_completa().digitando(&["2026-08-22_Apps"]);

        executar(&bancada.contexto(false), "2026-08-22_Apps").expect("roda");
        assert_eq!(*bancada.sistema.conferidos.borrow(), vec!['C']);
    }

    #[test]
    fn o_ensaio_nao_escreve_nada_em_lugar_nenhum() {
        // "Nao toca em nada" e criterio de aceite, e nao promessa.
        let bancada = Bancada::com(DiscosDeMentira::com_dispositivo(), vault_com_as_imagens())
            .com_firmware(firmware_que_obedece());
        executar(&bancada.contexto(true), "2026-08-22_Apps").expect("o ensaio roda");

        for caminho in [
            r"R:\boot\grub\grub.cfg",
            r"R:\arca\estado.json",
            r"E:\2026-08-22_Apps",
        ] {
            assert!(
                bancada.arquivos.conteudo_de(caminho).is_none(),
                "o ensaio escreveu em {caminho}"
            );
        }

        assert!(
            bancada.firmware.executados.borrow().is_empty(),
            "o ensaio mandou o bcdedit fazer alguma coisa"
        );
    }

    #[test]
    fn o_disco_de_origem_e_descoberto_do_blkdev_list_da_imagem() {
        // O caminho inteiro, pelo comando: o WMI diz o modelo do disco onde o
        // `C:` mora, e o `blkdev.list` de uma imagem diz que nome o Linux lhe
        // da. Nenhuma das duas pontas e chutada.
        let discos = crate::duplos::discos_desta_mesa();
        let dispositivo = dispositivo_conectado();
        let arquivos = vault_com_as_imagens();
        let pastas = imagens::enumerar(&arquivos, std::path::Path::new(r"E:\")).unwrap();

        let origem = disco_de_origem(&discos, &dispositivo).expect("acha a origem");
        assert_eq!(origem.modelo, "KINGSTON SNV3S500G");

        match descobrir_o_disco(
            &arquivos,
            std::path::Path::new(r"E:\"),
            &pastas,
            &crate::duplos::placa_do_wpc(),
            origem,
        ) {
            DiscoDeOrigem::Descoberto(achado) => {
                assert_eq!(achado.disco.como_texto(), "nvme0n1");
            }
            outro => panic!("esperava o disco descoberto, veio {outro:?}"),
        }
    }

    #[test]
    fn sem_blkdev_list_o_disco_fica_por_determinar_e_nao_e_chutado() {
        // O oraculo so existe depois do primeiro backup. Chutar `nvme0n1`
        // porque e o nome mais comum seria inventar uma derivacao e documenta-la
        // como descoberta — o padrao que este projeto ja pagou tres vezes.
        let discos = crate::duplos::discos_desta_mesa();
        let dispositivo = dispositivo_conectado();
        let vazio = ArquivosEmMemoria::novo().com_pasta_vazia(r"E:\");
        let origem = disco_de_origem(&discos, &dispositivo).unwrap();

        assert!(matches!(
            descobrir_o_disco(
                &vazio,
                std::path::Path::new(r"E:\"),
                &[],
                &crate::duplos::placa_do_wpc(),
                origem
            ),
            DiscoDeOrigem::PorDeterminar(_)
        ));
    }

    /// O `blkdev.list` de uma sondagem, com o modelo do disco desta mesa.
    const SONDAGEM_COM_O_KINGSTON: &str = concat!(
        "KNAME     NAME          SIZE TYPE FSTYPE   MOUNTPOINT                           MODEL\n",
        "nvme0n1   nvme0n1     465.8G disk                                               KINGSTON SNV3S500G\n",
    );

    #[test]
    fn a_sondagem_de_outro_computador_nao_da_nome_de_disco_aqui() {
        // O criterio da WPC-663. O `WPC` foi sondado e tem um KINGSTON; o
        // `NOTE-TRABALHO`, com o mesmo modelo, nao pode tirar dali o nome do
        // disco dele — a sondagem do `WPC` descreve os discos do `WPC`.
        let discos = crate::duplos::discos_desta_mesa();
        let dispositivo = dispositivo_conectado();
        let origem = disco_de_origem(&discos, &dispositivo).unwrap();
        let arquivos = ArquivosEmMemoria::novo().com(
            format!(
                r"E:\ARCA-LOGS\sondagem-{}\blkdev.list",
                crate::duplos::PLACA_DO_WPC
            ),
            SONDAGEM_COM_O_KINGSTON,
        );
        let raiz = std::path::Path::new(r"E:\");
        let wpc = NumeroDaPlaca::novo(crate::duplos::PLACA_DO_WPC).unwrap();
        let note = NumeroDaPlaca::novo(crate::duplos::PLACA_DO_NOTE).unwrap();

        assert!(
            matches!(
                descobrir_o_disco(&arquivos, raiz, &[], &note, origem),
                DiscoDeOrigem::PorDeterminar(_)
            ),
            "o NOTE-TRABALHO achou o disco na sondagem do WPC"
        );

        // O controle: no `WPC`, a mesma sondagem responde.
        match descobrir_o_disco(&arquivos, raiz, &[], &wpc, origem) {
            DiscoDeOrigem::Descoberto(achado) => {
                assert_eq!(achado.disco.como_texto(), "nvme0n1");
            }
            outro => panic!("o WPC nao achou o disco na sondagem dele: {outro:?}"),
        }
    }

    #[test]
    fn so_o_blkdev_das_imagens_deste_computador_e_fonte() {
        // O criterio da WPC-667. Tres imagens com o mesmo `blkdev.list`, que
        // da `nvme0n1` ao KINGSTON: uma do `NOTE-TRABALHO`, uma sem
        // `Info-dmi.txt` e uma do `WPC`. Vistas do `WPC`, so a terceira
        // descreve os discos daqui.
        let raiz = std::path::Path::new(r"E:\");
        let arquivos = ArquivosEmMemoria::novo()
            .com(r"E:\2026-09-03_Trabalho\MD5SUMS", "abc")
            .com(r"E:\2026-09-03_Trabalho\blkdev.list", BLKDEV)
            .com(
                r"E:\2026-09-03_Trabalho\Info-dmi.txt",
                &crate::duplos::info_dmi(crate::duplos::PLACA_DO_NOTE),
            )
            .com(r"E:\2026-09-04_SemDmi\MD5SUMS", "abc")
            .com(r"E:\2026-09-04_SemDmi\blkdev.list", BLKDEV)
            .com(r"E:\2026-09-05_DoWpc\MD5SUMS", "abc")
            .com(r"E:\2026-09-05_DoWpc\blkdev.list", BLKDEV)
            .com(
                r"E:\2026-09-05_DoWpc\Info-dmi.txt",
                &crate::duplos::info_dmi(crate::duplos::PLACA_DO_WPC),
            );
        let pastas = imagens::enumerar(&arquivos, raiz).unwrap();

        let fontes: Vec<blkdev::Fonte> =
            fontes_do_oraculo(&arquivos, raiz, &pastas, &crate::duplos::placa_do_wpc())
                .into_iter()
                .map(|lista| lista.fonte)
                .collect();

        assert_eq!(
            fontes,
            vec![blkdev::Fonte::Imagem("2026-09-05_DoWpc".to_string())]
        );
    }

    #[test]
    fn a_imagem_de_outro_computador_nao_da_nome_de_disco_aqui() {
        // O `NOTE-TRABALHO` tem um disco do mesmo modelo do `WPC`, e a unica
        // imagem no dispositivo e do `WPC`: o nome que o Linux deu ao disco
        // de la nao e medida do disco daqui.
        let discos = crate::duplos::discos_desta_mesa();
        let dispositivo = dispositivo_conectado();
        let origem = disco_de_origem(&discos, &dispositivo).unwrap();
        let raiz = std::path::Path::new(r"E:\");
        let arquivos = ArquivosEmMemoria::novo()
            .com(r"E:\2026-09-05_DoWpc\MD5SUMS", "abc")
            .com(r"E:\2026-09-05_DoWpc\blkdev.list", BLKDEV)
            .com(
                r"E:\2026-09-05_DoWpc\Info-dmi.txt",
                &crate::duplos::info_dmi(crate::duplos::PLACA_DO_WPC),
            );
        let pastas = imagens::enumerar(&arquivos, raiz).unwrap();
        let note = NumeroDaPlaca::novo(crate::duplos::PLACA_DO_NOTE).unwrap();

        assert!(
            matches!(
                descobrir_o_disco(&arquivos, raiz, &pastas, &note, origem),
                DiscoDeOrigem::PorDeterminar(_)
            ),
            "o NOTE-TRABALHO achou o disco na imagem do WPC"
        );
    }

    // ──────────── o computador nao apresentado (WPC-665) ────────────

    impl Bancada {
        /// A mesma bancada noutro computador, como o WMI o responde.
        fn no_computador(mut self, numero_da_placa: &str, nome: &str) -> Bancada {
            self.sistema = SistemaDeMentira::novo().no_computador(numero_da_placa, nome);
            self
        }

        /// O que "recusou antes da confirmacao" quer dizer, uma coisa por
        /// linha. O desarmar de C-1 escreve no firmware e tem de escrever; o
        /// que nao pode e uma escrita que **arme**.
        fn recusou_antes_da_confirmacao(&self) {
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
            assert_eq!(self.sistema.reinicios(), 0);
        }
    }

    #[test]
    fn o_nome_de_uma_imagem_do_wpc_e_recusado_no_note_dizendo_que_e_do_wpc() {
        // O exemplo da WPC-666: no `NOTE-TRABALHO`, apresentado ao dispositivo,
        // um nome que ja existe e e de uma imagem do `WPC`. As imagens dos dois
        // ficam na raiz do `ARCAVAULT`, e quem esta no `NOTE` nao tem como
        // saber que o nome ja era do outro.
        let bancada = Bancada::com(
            DiscosDeMentira::com_dispositivo(),
            vault_com_as_imagens()
                .com(
                    format!(r"E:\ARCA-LOGS\sondagem-{PLACA_DO_NOTE}\computador.txt"),
                    "NOTE-TRABALHO\n",
                )
                .com(
                    r"E:\2026-08-21_WindowsCompleto\Info-dmi.txt",
                    &format!(
                        "System Information\n\tUUID: {}\n",
                        crate::duplos::PLACA_DO_WPC.to_lowercase()
                    ),
                )
                .com(r"R:\boot\grub\grub.cfg", GRUB_INERTE),
        )
        .com_firmware(firmware_que_obedece())
        .no_computador(PLACA_DO_NOTE, "NOTEBOOK-01");

        let erro = executar(&bancada.contexto(false), "2026-08-21_WindowsCompleto").unwrap_err();

        match &erro {
            Erro::PreVooRecusou(crate::prevoo::RecusaDoPreVoo::NomeJaUsado { dono, .. }) => {
                assert_eq!(
                    *dono,
                    crate::computador::Dono::Outro(
                        crate::computador::NomeDoComputador::novo("WPC").unwrap()
                    )
                );
            }
            outro => panic!("esperava a recusa de B-3, veio {outro}"),
        }
        assert!(erro.to_string().contains("e ela e do `WPC`"), "{erro}");
        bancada.recusou_antes_da_confirmacao();
    }

    #[test]
    fn o_computador_que_o_dispositivo_nao_conhece_e_recusado_antes_da_confirmacao() {
        // O caso da WPC-657: o dispositivo preparado no `WPC` levado ao
        // `NOTE-TRABALHO`, que tem a entrada `ARCA` de outra vida mas nunca
        // foi apresentado a ele. Ate aqui o comando so recusava depois do nome
        // digitado, se recusasse — e com a entrada presente, armava.
        let bancada = bancada_completa()
            .no_computador(PLACA_DO_NOTE, "NOTE-TRABALHO")
            .digitando(&["2026-08-22_Apps"]);

        let erro = executar(&bancada.contexto(false), "2026-08-22_Apps").unwrap_err();

        assert!(
            matches!(
                &erro,
                Erro::PreVooRecusou(RecusaDoPreVoo::ComputadorNaoApresentado { nome_no_windows })
                    if nome_no_windows == "NOTE-TRABALHO"
            ),
            "veio {erro}"
        );
        assert!(erro.to_string().contains("arca sondar"), "{erro}");
        assert!(!erro.to_string().contains("arca prepare"), "{erro}");
        bancada.recusou_antes_da_confirmacao();
    }

    #[test]
    fn o_computador_conhecido_sem_a_entrada_arca_e_recusado_antes_da_confirmacao() {
        // O dispositivo conhece o `WPC`, e o firmware dele perdeu a entrada —
        // uma NVRAM zerada, uma placa atualizada. Armar recusaria do mesmo
        // jeito, mas so depois do nome digitado (ADR-0030, amarra 1).
        let bancada = bancada_completa()
            .com_firmware(
                FirmwareDeMentira::novo()
                    .respondendo("firmware", &firmware_sem_a_entrada())
                    .modelando_o_fwbootmgr(&["{bootmgr}"]),
            )
            .digitando(&["2026-08-22_Apps"]);

        let erro = executar(&bancada.contexto(false), "2026-08-22_Apps").unwrap_err();

        assert!(
            matches!(
                &erro,
                Erro::PreVooRecusou(RecusaDoPreVoo::SemEntradaNoFirmware { nome })
                    if nome == "WPC"
            ),
            "veio {erro}"
        );
        assert!(erro.to_string().contains("arca sondar"), "{erro}");
        bancada.recusou_antes_da_confirmacao();
    }

    #[test]
    fn a_placa_sem_numero_unico_e_recusada_antes_da_confirmacao() {
        // Ela nao pode ser apresentada (ADR-0030), entao nunca estara
        // apresentada. Ate a WPC-665 o comando seguia, com o oraculo so nas
        // imagens.
        let bancada = bancada_completa()
            .no_computador("", "PC")
            .digitando(&["2026-08-22_Apps"]);

        assert!(matches!(
            executar(&bancada.contexto(false), "2026-08-22_Apps").unwrap_err(),
            Erro::PlacaSemNumeroUnico(_)
        ));
        bancada.recusou_antes_da_confirmacao();
    }

    #[test]
    fn o_ensaio_tambem_recusa_o_computador_nao_apresentado() {
        // O ensaio mostra o que o comando faria, e o comando recusaria.
        let bancada = bancada_completa().no_computador(PLACA_DO_NOTE, "NOTE-TRABALHO");

        assert!(matches!(
            executar(&bancada.contexto(true), "2026-08-22_Apps").unwrap_err(),
            Erro::PreVooRecusou(RecusaDoPreVoo::ComputadorNaoApresentado { .. })
        ));
    }

    #[test]
    fn a_origem_nao_e_o_disco_zero_por_suposicao() {
        // Numa maquina em que o dispositivo ARCA fosse o disco 0 e o Windows o
        // disco 1, supor "a origem e o indice 0" faria a receita clonar o
        // proprio dispositivo de backup.
        use crate::portas::{DiscoFisico, TipoDeMidia};

        let invertidos = vec![
            DiscoFisico {
                indice: 0,
                modelo: "O DISPOSITIVO".to_string(),
                tamanho_bytes: 256_052_966_400,
                medida: None,
                em_uso_bytes: 1000,
                tipo_de_midia: TipoDeMidia::DiscoExterno,
                letras: vec!['E', 'R'],
            },
            DiscoFisico {
                indice: 1,
                modelo: "O WINDOWS".to_string(),
                tamanho_bytes: 500_105_249_280,
                medida: None,
                em_uso_bytes: 112_973_562_368,
                tipo_de_midia: TipoDeMidia::DiscoFixo,
                letras: vec!['C'],
            },
        ];

        let origem = disco_de_origem(&invertidos, &dispositivo_conectado()).unwrap();
        assert_eq!(origem.modelo, "O WINDOWS");
    }

    #[test]
    fn sem_disco_de_origem_o_comando_recusa_em_vez_de_escolher_um() {
        let so_o_dispositivo = vec![crate::duplos::discos_desta_mesa()[1].clone()];
        assert!(matches!(
            disco_de_origem(&so_o_dispositivo, &dispositivo_conectado()),
            Err(Erro::OrigemDesconhecida)
        ));
    }

    #[test]
    fn o_nome_e_recusado_antes_de_o_dispositivo_ser_procurado() {
        // B-2 nao precisa de dispositivo conectado. Recusar o nome primeiro
        // poupa quem digitou errado de ouvir "conecte o dispositivo".
        let bancada = Bancada::nova(DiscosDeMentira::default());
        let erro = executar(&bancada.contexto(true), "meu backup").unwrap_err();

        assert!(
            matches!(erro, Erro::NomeRecusado(_)),
            "esperava a recusa do nome, veio {erro}"
        );
    }

    #[test]
    fn o_nome_e_recusado_tambem_sem_dry_run() {
        // Senao um nome invalido sairia como "chega na etapa E7", e quem
        // digitou nunca saberia que o nome era o problema.
        let bancada = Bancada::nova(DiscosDeMentira::com_dispositivo());
        let erro = executar(&bancada.contexto(false), "backup;poweroff").unwrap_err();

        assert!(
            matches!(erro, Erro::NomeRecusado(_)),
            "esperava a recusa do nome, veio {erro}"
        );
    }

    #[test]
    fn sem_dispositivo_o_ensaio_recusa_em_vez_de_inventar_um() {
        let bancada = Bancada::nova(DiscosDeMentira::com_volumes(vec![Volume {
            rotulo: Some("Windows".to_string()),
            ..crate::duplos::volume("Windows", 'C', 1000, 500)
        }]));

        assert!(matches!(
            executar(&bancada.contexto(true), "2026-08-22_Apps").unwrap_err(),
            Erro::DispositivoAusente
        ));
    }
}
