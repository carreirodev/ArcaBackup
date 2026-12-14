//! `arca resultado` — colher o desfecho, desarmar e imprimir a §5.4 (S-4,
//! S-5, C-12, D8).
//!
//! # Fiacao, e de proposito
//!
//! Quase nada aqui e novo, e isso e o desenho: a E5 construiu o julgamento
//! (`crate::desfecho`), a E3 construiu o leitor do veredito
//! (`crate::imagens::interpretar_veredito`), a E4 construiu o desarmar, e a E1
//! construiu a listagem. A E8 e quem os liga na ordem certa. Reescrever
//! qualquer um deles aqui daria duas versoes da mesma regra, e duas versoes da
//! mesma regra divergem na primeira mudanca — foi por isso que o `arca status`
//! ja reusava `list::montar` em vez de formatar as imagens de novo. Desde a
//! WPC-727 as duas reusam [`list::montar_no_diagnostico`], agrupada por
//! computador como a do `arca list`.
//!
//! # Colher encerra o job, e isso fecha uma contradicao que a E5 deixou
//!
//! Depois de um `arca desarmar`, o `arca status` mostrava "Boot unico: nao
//! armado" ao lado de um job pendente. Nao era contradicao — o dispositivo
//! estava inerte e o job continuava registrado —, mas era um par que ninguem
//! fechava. Quem fecha e este comando: colher marca o `estado.json` como
//! [`Situacao::Colhido`], e o `arca status` passa a dizer "ultimo job,
//! colhido" (ver [`crate::estado::Situacao`] para por que marcar e nao
//! apagar).
//!
//! # O que encerra o job, e o que nao encerra
//!
//! Encerra quando o ARCA **chegou a um veredito sobre este job**: achou o
//! `arca-fim.txt` e o julgou (qualquer das cinco linhas do §5.5), ou nao achou
//! arquivo nenhum — que e o C-12 na letra: o Clonezilla nao rodou, e as tres
//! causas que deixam esse rastro sao todas respostas.
//!
//! **Nao** encerra quando o arquivo esta la e nao se deixou lê. "Nao consegui
//! olhar" nao e veredito, e essa e exatamente a distincao que a revisao da E5
//! pagou caro para existir: transformar "nao consegui olhar" em "nao ha nada
//! la" faria um backup bem-sucedido virar um job encerrado como se nunca
//! tivesse rodado. Nesse caso o job fica pendente e a colheita pode ser
//! tentada de novo.
//!
//! # S-5: falha parcial e falha total
//!
//! O desfecho e o veredito sao independentes — o `GLOSSARY.md` diz isso, e a
//! §5.4 os mostra em linhas diferentes. Um `ARCA_BACKUP=OK` com a imagem
//! reprovada **nao** e sucesso, e nenhum dos dois pode esconder o outro: a
//! saida imprime os dois sempre, e o codigo de saida do processo segue o pior
//! deles.
//!
//! # O ensaio so le
//!
//! Com `--dry-run` nada disso acontece: o comando le o que leria, mostra o
//! desfecho e diz o que faria, sem desarmar, sem escrever no firmware e sem
//! gravar o `estado.json`. O porque esta no `ensaiar`, abaixo, e a tela em
//! [`montar_ensaio`].

use crate::app::Contexto;
use crate::colheita::{AntesDoComando, JobDeOutro};
use crate::computador::Donos;
use crate::desarme::{self, Desarme};
use crate::desfecho::{Encontrado, Julgamento};
use crate::dispositivo::{self, Dispositivo};
use crate::erro::{Erro, Resultado};
use crate::estado::{self, Estado, Situacao};
use crate::formato::{dia_e_mes, linha, tamanho};
use crate::imagens::{self, Pasta, Veredito};
use crate::limpeza::{self, Depois};
use crate::ordem::{self, OrdemDevolvida};
use crate::portas::Arquivos;
use crate::receita::Operacao;
use std::path::Path;

use super::list;

/// O que aconteceu com o job ao fim da colheita.
///
/// # A tela nunca afirma mais do que houve
///
/// Ate a WPC-670 a saida da §5.4 tinha uma linha `Job ..... encerrado`; desde
/// 08/12/2026 o encerrado e silencioso, e so os dois casos pendentes ganham
/// conselho. Nenhum deles pode ser dito antes de o `estado.json` ter sido
/// gravado — seria a mesma mentira que o `--dry-run` deste projeto ja contou
/// uma vez (§11), um `ok` sobre uma acao que nao aconteceu.
///
/// Mas o inverso tambem e ruim, e a revisao desta etapa o nomeou: gravar
/// primeiro e **so entao** imprimir faz o relatorio inteiro se perder quando a
/// gravacao falha — o `ARCABOOT` cheio, protegido, ou o dispositivo removido
/// entre o desarmar e a gravacao. O ARCA teria lido o desfecho do backup e o
/// jogado fora.
///
/// Este tipo resolve os dois: grava-se antes de imprimir, e o que a gravacao
/// respondeu vai para o conselho. O relatorio sai sempre, e a tela e verdade
/// nos tres casos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Encerramento {
    /// Havia veredito, e o `estado.json` foi marcado como colhido.
    Encerrado,

    /// Nao havia veredito: o `arca-fim.txt` esta la e nao se deixou lê. O job
    /// continua pendente **de proposito**.
    ContinuaPendente,

    /// Havia veredito e a gravacao falhou. O job continua pendente por
    /// acidente, e a diferenca importa: aqui ha o que consertar.
    NaoDeuParaEncerrar { motivo: String },
}

/// O job colhido, e tudo que se soube dele.
pub struct Colheita<'a> {
    pub estado: &'a Estado,
    pub desfecho: &'a Encontrado,

    /// A pasta da imagem no `ARCAVAULT`, quando ela existe. Um backup cujo
    /// boot nao aconteceu nao tem pasta nenhuma.
    pub pasta: Option<&'a Pasta>,

    /// Os discos que a sondagem viu, quando o job era uma sondagem ou uma
    /// limpeza, que sonda de novo depois do `wipefs` (WPC-677).
    ///
    /// `None` nas outras tres operacoes **e** quando a sondagem nao deixou
    /// arquivo — e a tela distingue as duas, porque na sondagem a segunda e
    /// falha e nas outras nem pergunta se faz.
    pub sondagem: Option<&'a [crate::blkdev::DiscoDaImagem]>,

    pub desarme: &'a Desarme,
    pub encerramento: &'a Encerramento,

    /// O conserto de C-13, que e independente de tudo acima.
    ///
    /// Vem em linha propria na tela pelo motivo que a E8 registrou: misturar
    /// "colhi" com "arrumei" tira de quem lê a informacao de qual das duas
    /// aconteceu.
    ///
    /// `None` quando a devolucao falhou. A tela sai sem a linha, e o erro
    /// dela vem depois da tela inteira (WPC-699, 10/12/2026).
    pub ordem: Option<&'a OrdemDevolvida>,

    pub pastas: &'a [Pasta],

    /// De quem e cada imagem, para os grupos da listagem (WPC-727). `None`
    /// quando nao deu para saber: ver [`list::donos_do_diagnostico`].
    pub donos: Option<&'a Donos>,
    pub livre_bytes: u64,
}

/// A linha `Ordem de boot`, comum aos tres caminhos do `arca resultado` e a
/// colheita de [`crate::colheita`]. Vazia quando nao houve conserto.
///
/// O rotulo e o mesmo que o `arca status` usa desde o ADR-0009, e de
/// proposito: e a mesma coisa, e quem viu o aviso la tem de reconhecer o
/// conserto aqui.
///
/// # Uma linha, e so quando houve conserto
///
/// Dizer "ja era o primeiro" sempre treinaria quem le a pular a linha, e ela e
/// a resposta a um incomodo concreto: ate a E9 o computador passava a bootar no
/// dispositivo a cada religada depois de um backup. Ate a WPC-670 eram uma
/// linha dizendo o que estava na frente — com o GUID da entrada — e um
/// conselho abaixo dizendo o que isso muda. Desde 08/12/2026 o valor e o
/// conselho: quem acabou de colher precisa saber se pode religar com o
/// dispositivo plugado, e nao qual entrada saiu da frente. O mecanismo esta no
/// [ADR-0013](../../docs/adr/0013-colher-devolve-o-bootmgr-ao-topo-da-ordem.md).
///
/// Ate a WPC-694 (09/12/2026) o valor era "corrigida: liga no Windows, com ou
/// sem o SSD". "o dispositivo" tem oito letras a mais e o valor so cabe em 44
/// caracteres; o "corrigida:" saiu, porque a linha so aparece quando houve
/// conserto e a palavra nao dizia nada que a presenca dela nao dissesse.
pub(crate) fn linha_da_ordem(ordem: &OrdemDevolvida) -> String {
    if !ordem.houve_conserto() {
        return String::new();
    }
    linha("Ordem de boot", "liga no Windows, com ou sem o dispositivo")
}

/// `antes` e o que a colheita de antes do comando fez e disse. Dele saem o job
/// de outro computador que ela acabou de encerrar, com o desarme que fez — ver
/// [`crate::colheita::colhido_acima`] —, e, no ensaio, o que ela ja disse e
/// este comando nao repete.
pub fn executar(contexto: &Contexto, antes: Option<&AntesDoComando>) -> Resultado<()> {
    let dispositivo = dispositivo::encontrar(contexto.discos)?;

    // O ensaio sai aqui, antes de tudo o que escreve, e nao volta: ver
    // [`ensaiar`]. Tudo abaixo desta linha e o comando de verdade.
    if contexto.dry_run {
        return ensaiar(contexto, &dispositivo, antes);
    }

    let colhido_acima = antes.and_then(crate::colheita::colhido_acima);
    let raiz_do_vault = dispositivo.raiz_do_vault()?;
    let caminho_do_estado = dispositivo.caminho_do_estado()?;

    // O estado primeiro, e **antes de desarmar**: sem job nao ha o que colher,
    // e desarmar um dispositivo inerte para depois dizer "nada a colher" seria
    // agir antes de ter o que dizer. C-1 nao obriga aqui — ele fala de comandos
    // que **armam**, e este nao arma.
    let estado_do_job = match estado::ler(contexto.arquivos, &caminho_do_estado) {
        Ok(estado) => estado,
        Err(erro) if erro.e_arquivo_ausente() => return nada_a_colher(contexto, &dispositivo),
        // "Nao consegui entender" nunca vira "nao ha job": o dispositivo pode
        // estar armado, e quem lê precisa saber disso antes de reiniciar.
        Err(erro) => return Err(erro),
    };

    if estado_do_job.situacao == Situacao::Colhido {
        return match colhido_acima {
            Some((job, desarme)) => do_job_colhido_acima(contexto, &dispositivo, job, desarme),
            None => ja_colhido(contexto, &dispositivo, &estado_do_job),
        };
    }

    let desfecho = crate::desfecho::encontrar(
        contexto.arquivos,
        &raiz_do_vault,
        &estado_do_job.pasta_do_log(),
        &estado_do_job.selo,
        &estado_do_job.computador,
    );

    // Desarmar acontece **depois** de lê o desfecho e antes de encerrar o
    // job. Depois de lê porque o `arca-fim.txt` mora no `ARCAVAULT` e nada no
    // desarmar o toca — a ordem so importa para o caso em que o desarmar
    // falha, e ali e melhor ja ter o desfecho em maos do que perde-lo.
    let desarme = desarme::executar(
        contexto.arquivos,
        contexto.firmware,
        &dispositivo.caminho_do_grub()?,
    )?;

    // A listagem **antes** de encerrar o job, e nao depois. Se a enumeracao do
    // `ARCAVAULT` falhar — um setor ruim, o dispositivo removido no meio —, o
    // erro sobe com o job ainda pendente, e a colheita pode ser tentada de
    // novo. Na ordem inversa, o job sairia encerrado e ninguem teria visto o
    // desfecho: o ARCA teria lido o resultado do backup e o perdido.
    let pastas = imagens::enumerar(contexto.arquivos, &raiz_do_vault)?;

    // Sem `?`, de proposito: o WMI que nao responde nao pode levar a tela de
    // um job ja desarmado e lido (WPC-699). A lista sai sem grupos (WPC-727).
    let donos = list::donos_do_diagnostico(contexto, &raiz_do_vault);

    // Sem nome de imagem nao ha pasta a procurar, e nao e falta: a sondagem
    // nao opera sobre imagem nenhuma. Procurar assim mesmo faria o `find`
    // comparar contra a string vazia — e `Nome` nunca e vazia, entao daria
    // `None` por acaso em vez de por decisao.
    let pasta = estado_do_job.operacao.imagem().and_then(|nome| {
        pastas
            .iter()
            .find(|pasta| pasta.nome.eq_ignore_ascii_case(nome.como_texto()))
    });

    // C-13, e **depois** do desarme de propósito. O desarme relê a ordem
    // permanente para conferir que ele próprio não a tocou (C-5); consertá-la
    // antes faria aquela conferência correr sobre um valor que este comando
    // acabou de mudar, e a checagem que existe para pegar um `bcdedit` que
    // mexeu no que não devia passaria a comparar duas coisas minhas.
    //
    // **E sem `?`.** Até a WPC-699 (10/12/2026) a falha daqui subia antes do
    // `print!`, e a tela mostrava só o `erro:`: o desfecho já lido e o
    // desarme já feito sumiam, a mesma recusa engolindo a notícia do desarmar
    // que o `arca backup` e o `arca restore` já tinham corrigido. A ordem de
    // boot não é o job — o [`ja_colhido`] diz o porquê —, e a colheita segue
    // sem ela: o erro sobe no fim, depois da tela inteira.
    //
    // Por isso ela vem **depois da listagem**: entre esta linha e o `print!`
    // nao ha mais nada que suba com `?`, e um erro de depois dela engoliria o
    // dela. Nos outros tres caminhos do comando o `?` fica, porque neles nada
    // aconteceu antes da ordem que a tela precise contar.
    let ordem = ordem::devolver_o_windows(contexto.firmware);

    // O job so se encerra quando houve veredito sobre ele. Ver o cabecalho e
    // [`Encerramento`] — a gravacao acontece antes de imprimir, e o que ela
    // respondeu vai para a tela, em vez de decidir se ha tela.
    let encerramento = if encerra_o_job(&desfecho) {
        match estado::gravar(
            contexto.arquivos,
            &caminho_do_estado,
            &Estado {
                situacao: Situacao::Colhido,
                ..estado_do_job.clone()
            },
        ) {
            Ok(()) => Encerramento::Encerrado,
            Err(erro) => Encerramento::NaoDeuParaEncerrar {
                motivo: erro.to_string(),
            },
        }
    } else {
        Encerramento::ContinuaPendente
    };

    contexto.registro.info(format!(
        "colhido {} · selo {} · desfecho: {desfecho:?} · veredito: {} · job {encerramento:?}",
        estado_do_job.descricao(),
        estado_do_job.selo,
        descrever_veredito(pasta),
    ));

    // O que a sondagem produziu, lido **depois** de o job ser encerrado: ele e
    // para a tela, e uma leitura que falhe nao pode desfazer uma colheita que
    // ja aconteceu.
    let sondagem = ler_a_sondagem_do_job(contexto.arquivos, &raiz_do_vault, &estado_do_job);

    print!(
        "{}",
        montar(&Colheita {
            estado: &estado_do_job,
            desfecho: &desfecho,
            pasta,
            sondagem: sondagem.as_deref(),
            desarme: &desarme,
            ordem: ordem.as_ref().ok(),
            encerramento: &encerramento,
            pastas: &pastas,
            donos: donos.as_ref(),
            livre_bytes: dispositivo.vault.livre_bytes,
        })
    );

    // A ordem que nao voltou sobe **primeiro**, ja com a tela inteira impressa,
    // porque e a unica falha que a tela acima nao mostra: a de encerrar esta
    // no conselho, e o desfecho ruim nas linhas do desfecho. O texto dela diz
    // o que fazer antes de religar (WPC-699).
    ordem?;

    // S-5, e por ultimo: a saida ja foi impressa inteira. Estes erros existem
    // para o codigo de saida — quem chamou o ARCA de um script nao pode lê um
    // desfecho ruim como exito.
    //
    // A falha ao encerrar vem **antes** da de S-5, e nao por gravidade: ela e a
    // unica das duas que pede uma acao agora. Um desfecho ruim ja esta dito na
    // tela e nao muda mais; um job que ficou pendente por acidente vai
    // aparecer no proximo `arca status` como se houvesse algo esperando.
    if let Encerramento::NaoDeuParaEncerrar { motivo } = &encerramento {
        return Err(Erro::OperacaoNaoConcluida(format!(
            "nao deu para registrar a colheita: {motivo}. Rode `arca resultado` de novo"
        )));
    }

    let limpeza = depois_da_limpeza(&estado_do_job, &desfecho, sondagem.as_deref());
    match julgar_o_conjunto(&desfecho, pasta, estado_do_job.operacao.tipo())
        .or_else(|| limpeza.as_ref().and_then(julgar_a_limpeza))
    {
        Some(porque) => Err(Erro::OperacaoNaoConcluida(porque)),
        None => Ok(()),
    }
}

/// O que o `arca resultado --dry-run` achou no dispositivo.
pub enum Ensaiado<'a> {
    /// Nao ha `estado.json`.
    SemJob,

    /// O ultimo job ja foi colhido.
    JaColhido(&'a Estado),

    /// O job armado e de outro computador, e a colheita de antes do comando
    /// ja o disse na linha `Ha um job do WPC sem colher: ... O ensaio nao o
    /// colhe.` Repetir o desfecho aqui seria dizer duas vezes (WPC-678).
    DeOutro,

    /// O job que o comando de verdade colheria, com o que ele leria.
    PorColher {
        estado: &'a Estado,
        desfecho: Encontrado,
        pasta: Option<&'a Pasta>,
        sondagem: Option<Vec<crate::blkdev::DiscoDaImagem>>,
    },
}

/// O `arca resultado --dry-run`: le tudo o que o comando de verdade leria, e
/// nao escreve em lugar nenhum.
///
/// # Por que e uma funcao a parte, e nao um `if` em cada escrita
///
/// Ate a WPC-695 (10/12/2026) este arquivo nao consultava o `--dry-run`, e o
/// README dizia que o comando "ja so le". Ele desarma, devolve a ordem permanente
/// e encerra o job: quem o rodava com `--dry-run` para so olhar tinha o
/// `grub.cfg`, a NVRAM e o `estado.json` escritos. O comando de verdade
/// escreve em todo caminho que tem (o job armado, sem job, ja colhido e
/// colhido acima), e um `if` em cada um deixaria o proximo caminho livre para
/// esquecer o dele. Aqui o ensaio sai antes de todos, e nada do que esta
/// funcao chama escreve: `ordem::precisa_devolver` so enumera.
///
/// # O ensaio mostra o desfecho, e sai com zero
///
/// Ler nao e mexer, e o desfecho e o que alguem roda este comando para ver.
/// O codigo de saida nao segue S-5 aqui, como nao segue em
/// [`crate::colheita::falha_do_job_de_outro`]: nada foi colhido, e o erro de
/// S-5 e do comando que colhe.
fn ensaiar(
    contexto: &Contexto,
    dispositivo: &Dispositivo,
    antes: Option<&AntesDoComando>,
) -> Resultado<()> {
    let raiz_do_vault = dispositivo.raiz_do_vault()?;

    // As mesmas respostas do comando de verdade: "nao consegui entender" nunca
    // vira "nao ha job".
    let estado_do_job = match estado::ler(contexto.arquivos, &dispositivo.caminho_do_estado()?) {
        Ok(estado) => Some(estado),
        Err(erro) if erro.e_arquivo_ausente() => None,
        Err(erro) => return Err(erro),
    };
    let pastas = imagens::enumerar(contexto.arquivos, &raiz_do_vault)?;
    let donos = list::donos_do_diagnostico(contexto, &raiz_do_vault);

    // C-13 e conferido em todo caminho do comando de verdade, e aqui tambem.
    // Devendo este computador a ordem, a colheita ja disse a frase.
    let ordem_a_corrigir = !antes.is_some_and(crate::colheita::ordem_dita_pelo_ensaio)
        && ordem::precisa_devolver(contexto.firmware)?;

    let achado = match &estado_do_job {
        None => Ensaiado::SemJob,
        Some(estado) if estado.situacao == Situacao::Colhido => Ensaiado::JaColhido(estado),
        Some(_) if antes.is_some_and(crate::colheita::deixado_pelo_ensaio) => Ensaiado::DeOutro,
        Some(estado) => Ensaiado::PorColher {
            estado,
            desfecho: crate::desfecho::encontrar(
                contexto.arquivos,
                &raiz_do_vault,
                &estado.pasta_do_log(),
                &estado.selo,
                &estado.computador,
            ),
            pasta: estado.operacao.imagem().and_then(|nome| {
                pastas
                    .iter()
                    .find(|pasta| pasta.nome.eq_ignore_ascii_case(nome.como_texto()))
            }),
            sondagem: ler_a_sondagem_do_job(contexto.arquivos, &raiz_do_vault, estado),
        },
    };

    contexto.registro.info(match &achado {
        Ensaiado::SemJob => "ensaio do resultado · nao ha job a colher".to_string(),
        Ensaiado::JaColhido(estado) => format!(
            "ensaio do resultado · o job {} ja estava colhido",
            estado.descricao()
        ),
        Ensaiado::DeOutro => {
            "ensaio do resultado · o job e de outro computador, e nao foi colhido".to_string()
        }
        Ensaiado::PorColher {
            estado, desfecho, ..
        } => format!(
            "ensaio do resultado · {} · selo {} · desfecho: {desfecho:?} · nada foi alterado",
            estado.descricao(),
            estado.selo,
        ),
    });

    print!(
        "{}",
        montar_ensaio(
            &achado,
            ordem_a_corrigir,
            &pastas,
            donos.as_ref(),
            dispositivo.vault.livre_bytes
        )
    );
    Ok(())
}

/// A tela do `arca resultado --dry-run`.
///
/// Com um job por colher, o cabecalho e as linhas do desfecho sao os do
/// comando de verdade, e no lugar de `Desarmando dispositivo ... ok` vem a
/// frase do ensaio: a do `arca desarmar --dry-run`, que diz o que seria feito
/// e que nada foi alterado. Sem conselho: o de verdade fala do que fazer
/// depois de colhido, e aqui nada foi colhido.
///
/// Sem job e com o job ja colhido, a tela e a do comando de verdade, que
/// nesses dois caminhos so escreve a ordem permanente.
pub fn montar_ensaio(
    achado: &Ensaiado,
    ordem_a_corrigir: bool,
    pastas: &[Pasta],
    donos: Option<&Donos>,
    livre_bytes: u64,
) -> String {
    let mut saida = match achado {
        Ensaiado::SemJob => SEM_JOB.to_string(),
        Ensaiado::JaColhido(estado) => o_ultimo_ja_foi_colhido(estado),
        Ensaiado::DeOutro => String::new(),
        Ensaiado::PorColher {
            estado,
            desfecho,
            pasta,
            sondagem,
        } => {
            let mut saida = o_job_e_o_desfecho(estado, desfecho, *pasta, sondagem.as_deref());
            saida.push('\n');
            // O `arca-fim.txt` ilegivel deixa o job pendente tambem no comando
            // de verdade, que so desarma: dizer "seria colhido" seria falso.
            saida.push_str(if encerra_o_job(desfecho) {
                "Ensaio: o job seria colhido e o dispositivo desarmado. Nada foi alterado.\n"
            } else {
                "Ensaio: o dispositivo seria desarmado. Nada foi alterado.\n"
            });
            saida
        }
    };

    if ordem_a_corrigir {
        saida.push_str(crate::colheita::A_ORDEM_NO_ENSAIO);
    }
    if !saida.is_empty() {
        saida.push('\n');
    }
    saida.push_str(&list::montar_no_diagnostico(pastas, donos, livre_bytes));
    saida
}

/// Os discos que o job gravou na sondagem. `None` quando o job nao grava a
/// sondagem — so ela e a limpeza escrevem naquele lugar.
fn ler_a_sondagem_do_job(
    arquivos: &dyn Arquivos,
    raiz_do_vault: &Path,
    estado: &Estado,
) -> Option<Vec<crate::blkdev::DiscoDaImagem>> {
    estado
        .operacao
        .tipo()
        .grava_a_sondagem()
        .then_some(&estado.computador)
        // A sondagem do computador que armou, e nao a deste: e ela que o job
        // gravou (WPC-663).
        .and_then(|placa| crate::sondagem::ler(arquivos, raiz_do_vault, placa))
        .map(|lista| crate::blkdev::ler(&lista.texto))
}

/// O que a sondagem nova diz do disco, quando o job e uma limpeza e a receita
/// chegou ao miolo (WPC-677, LP-3).
///
/// So com o desfecho `concluida` ou `falhou`: nos dois o `lsblk` rodou depois
/// do `wipefs`. Sem `arca-fim.txt`, truncado ou recusado por S-7, o
/// `blkdev.list` que esta la e o de antes, e julga-lo diria "ficou" sobre uma
/// limpeza que nao rodou.
fn depois_da_limpeza(
    estado: &Estado,
    desfecho: &Encontrado,
    sondagem: Option<&[crate::blkdev::DiscoDaImagem]>,
) -> Option<Depois> {
    if estado.operacao.tipo() != Operacao::Limpeza
        || !matches!(
            desfecho,
            Encontrado::Arquivo(Julgamento::Concluida | Julgamento::Falhou)
        )
    {
        return None;
    }
    Some(limpeza::julgar_depois(sondagem, estado.operacao.disco()?))
}

/// S-5 aplicado a limpeza: `concluida` e o `wipefs` ter saido com zero, e o
/// que se queria e a sobra fora do disco. Os dois sao sinais diferentes, como
/// o desfecho e o veredito do backup.
fn julgar_a_limpeza(depois: &Depois) -> Option<String> {
    match depois {
        Depois::Saiu => None,
        Depois::Ficou { .. } => Some("a sobra continua no disco".to_string()),
        Depois::NaoSeSabe => Some("nao se sabe se a sobra saiu".to_string()),
    }
}

/// Se este desfecho e um veredito sobre o job, ou so a impossibilidade de
/// olhar.
pub(crate) fn encerra_o_job(desfecho: &Encontrado) -> bool {
    match desfecho {
        Encontrado::Arquivo(_) | Encontrado::SemArquivo => true,
        Encontrado::NaoDeuParaLer { .. } => false,
    }
}

/// Se o veredito da pasta e um parecer **sobre esta operacao**.
///
/// # A pergunta certa nao e "esta operacao mexe numa imagem?"
///
/// A E9 aprendeu isso na restauracao, e a E12 quase a desaprendeu escrevendo
/// "as que produzem imagem": pela producao, a **verificacao** ficaria de fora,
/// e ela e justamente uma das que devem entrar. Ela nao produz imagem nenhuma
/// e o `arca-check.log` que se lê e o `ocs-chkimg` **daquela** execucao.
///
/// | Operacao | A pasta e | Julga? |
/// |---|---|---|
/// | backup | o que a operacao acabou de gravar | **sim** |
/// | verificacao | a imagem que o `ocs-chkimg` acabou de julgar | **sim** |
/// | restauracao | a imagem de **origem**, de dias antes | nao |
/// | sondagem | nao ha pasta: ela nao opera sobre imagem | nao |
/// | limpeza | nao ha pasta: ela grava no disco, e quem a julga e a sondagem nova | nao |
fn o_veredito_fala_desta_operacao(operacao: Operacao) -> bool {
    match operacao {
        Operacao::Backup | Operacao::Verificacao => true,
        Operacao::Restauracao | Operacao::Sondagem | Operacao::Limpeza => false,
    }
}

/// S-5: o pior entre o desfecho e o veredito, ou `None` quando os dois
/// prestam.
///
/// A ordem e a mesma que o resto do projeto usa: **toda forma de nao ter dado
/// certo antes de toda forma de ter dado**. Um `ARCA_BACKUP=OK` com imagem
/// reprovada cai na segunda metade, e e exatamente o caso que S-5 nomeia.
///
/// # A restauracao para na primeira metade, e a E9 achou isso relendo esta
///
/// Ate a E9 esta funcao nao conhecia a operacao, e a segunda metade valia para
/// as duas. Numa restauracao ela estava **errada**, e do jeito mais caro: um
/// `ARCA_RESTORE=OK` cuja pasta nao tem `arca-check.log` saia reprovado por
/// "a imagem esta sem veredito", e uma restauracao bem-sucedida era relatada
/// como falha.
///
/// A confusao e de sujeito. No backup a pasta e **o que a operacao produziu**,
/// e o veredito dela e o segundo sinal que S-5 manda nao esconder. Na
/// restauracao a pasta e **a imagem de origem**: ela ja existia antes, o
/// veredito dela e do backup que a criou, e ele nao diz nada sobre a
/// restauracao ter dado certo. Julgar a operacao por ele e julgar uma coisa
/// pelo parecer de outra.
///
/// O que sobra na restauracao e o desfecho, sozinho — e P-6 aplicado a ela e a
/// razao de o [`conselho`] dizer isso na tela em vez de deixar por conta de
/// quem lê.
///
/// Achada relendo **esta funcao** procurando o que a restauracao muda nela, e
/// nao lendo o codigo novo procurando defeitos. E a mesma defesa que funcionou
/// na E4 e na E7.
///
/// WPC-670, 08/12/2026: as frases sao o `erro:` que sai depois da tela, e a
/// tela ja disse o desfecho e o veredito. Por que um `OK` com a imagem sem
/// veredito nao e exito — imagem nao verificada e suposicao — mora aqui, e nao
/// na frase.
pub(crate) fn julgar_o_conjunto(
    desfecho: &Encontrado,
    pasta: Option<&Pasta>,
    operacao: Operacao,
) -> Option<String> {
    if !matches!(desfecho, Encontrado::Arquivo(Julgamento::Concluida)) {
        // O desfecho ja saiu na linha `Desfecho` acima, e repeti-lo aqui
        // dobrava a frase mais longa da tela (WPC-670).
        return Some("a operacao nao deu certo".to_string());
    }

    if !o_veredito_fala_desta_operacao(operacao) {
        return None;
    }

    match pasta.map(|pasta| &pasta.especie) {
        Some(imagens::Especie::Imagem {
            veredito: Some(Veredito::Aprovada),
        }) => None,
        Some(imagens::Especie::Imagem {
            veredito: Some(Veredito::Reprovada),
        }) => Some("a imagem foi REPROVADA e nao serve para restaurar".to_string()),
        Some(imagens::Especie::Imagem { veredito: None }) => {
            Some("a imagem ficou sem veredito e nao conta como aprovada".to_string())
        }
        Some(imagens::Especie::Residuo) => Some("a pasta da imagem esta incompleta".to_string()),
        None => Some("a imagem nao esta no ARCAVAULT".to_string()),
    }
}

/// `backup` → `Backup`. ASCII por construção: [`Operacao::nome`] devolve
/// `backup` ou `restauracao`, e nao ha caractere multibyte a partir.
fn com_inicial_maiuscula(texto: &str) -> String {
    let mut letras = texto.chars();
    match letras.next() {
        Some(primeira) => primeira.to_uppercase().collect::<String>() + letras.as_str(),
        None => String::new(),
    }
}

fn descrever_veredito(pasta: Option<&Pasta>) -> String {
    match pasta.map(|pasta| &pasta.especie) {
        Some(imagens::Especie::Imagem { veredito }) => match veredito {
            Some(Veredito::Aprovada) => "APROVADA".to_string(),
            Some(Veredito::Reprovada) => "REPROVADA".to_string(),
            None => "sem veredito".to_string(),
        },
        Some(imagens::Especie::Residuo) => "pasta incompleta".to_string(),
        None => "imagem nao encontrada".to_string(),
    }
}

/// A §5.4 inteira.
///
/// # O que saiu dela na WPC-670 (08/12/2026)
///
/// A tela diz o que aconteceu e o que fazer; o porque mora aqui. Sairam:
///
/// - o selo, que e dado interno e nao muda o que a pessoa faz;
/// - o caminho do `grub.cfg` na linha do desarme;
/// - a linha `Job ..... encerrado`: encerrar e o normal, e os dois casos em
///   que o job fica pendente ja tem conselho proprio, que diz o que fazer;
/// - a linha da imagem de origem na restauracao. O veredito dela e do backup
///   que a criou, e nao diz nada desta operacao — era a confusao de sujeito
///   que `julgar_o_conjunto` cometia ate a E9, e a linha so existia para
///   desfaze-la;
/// - na verificacao, a explicacao de que desfecho e veredito sao o mesmo
///   sinal (o mesmo `if` sobre o codigo de saida do `ocs-chkimg`). A linha diz
///   so o veredito.
pub fn montar(colheita: &Colheita) -> String {
    let mut saida = o_job_e_o_desfecho(
        colheita.estado,
        colheita.desfecho,
        colheita.pasta,
        colheita.sondagem,
    );

    saida.push('\n');
    // "Desarmando SSD" ate a WPC-694 (09/12/2026): o dispositivo pode ser um
    // pendrive.
    saida.push_str(&linha("Desarmando dispositivo", "ok"));
    if let Some(ordem) = colheita.ordem {
        saida.push_str(&linha_da_ordem(ordem));
    }

    saida.push('\n');
    saida.push_str(&list::montar_no_diagnostico(
        colheita.pastas,
        colheita.donos,
        colheita.livre_bytes,
    ));

    saida.push_str(&conselho(colheita));
    saida
}

/// O cabecalho e as linhas do desfecho: o que o job deixou, sem o que o
/// comando fez com ele. E a parte da tela que o `arca resultado --dry-run`
/// tambem diz (WPC-695), e por isso mora fora do [`montar`].
fn o_job_e_o_desfecho(
    estado: &Estado,
    desfecho: &Encontrado,
    pasta: Option<&Pasta>,
    sondagem: Option<&[crate::blkdev::DiscoDaImagem]>,
) -> String {
    let mut saida = String::new();

    // O cabecalho nomeia a operacao e a imagem, como no §5.4, com a data e o
    // tamanho da pasta na mesma linha. Sem pasta nao ha o que acrescentar: na
    // sondagem e o normal, e no backup a linha do veredito ja diz que ela
    // falta.
    saida.push_str(&com_inicial_maiuscula(estado.operacao.tipo().nome()));
    if let Some(nome) = estado.operacao.imagem() {
        saida.push_str(&format!(" {nome}"));
    }
    if let Some(pasta) = pasta {
        saida.push_str(&format!(
            " · {} · {}",
            dia_e_mes(pasta.modificado_em),
            tamanho(pasta.tamanho_bytes)
        ));
    }
    saida.push('\n');

    // As duas linhas que S-5 exige lado a lado. Nenhuma esconde a outra: um
    // desfecho OK com veredito REPROVADA aparece assim mesmo, e e por isso
    // que sao duas linhas e nao uma conclusao.
    saida.push_str(&format!("  Desfecho: {desfecho}\n"));

    // S-7: a recusa diz logo abaixo que nada foi tocado (WPC-675).
    if matches!(
        desfecho,
        Encontrado::Arquivo(Julgamento::OutroComputador(_))
    ) {
        saida.push_str(&format!("  {}\n", crate::desfecho::NADA_FOI_FEITO));
    }

    // A segunda linha muda de **rotulo** conforme a operacao, e na restauracao
    // nao existe: ver o `///` do [`montar`].
    match estado.operacao.tipo() {
        Operacao::Backup => {
            saida.push_str(&format!("  Verificacao: {}\n", descrever_veredito(pasta)))
        }
        Operacao::Verificacao => {
            saida.push_str(&format!("  Veredito: {}\n", descrever_veredito(pasta)))
        }
        Operacao::Restauracao => {}
        // O que a sondagem produziu e um nome de disco, e a linha diz qual.
        Operacao::Sondagem => saida.push_str(&format!(
            "  Discos vistos: {}\n",
            match sondagem {
                Some(discos) if !discos.is_empty() => discos
                    .iter()
                    .map(|disco| format!("{} ({})", disco.nome, disco.modelo))
                    .collect::<Vec<_>>()
                    .join(", "),
                _ => "nenhum".to_string(),
            }
        )),
        // O que a limpeza quer e a sobra fora do disco, e a linha diz se ela
        // saiu, pela sondagem que a propria receita gravou (WPC-677).
        Operacao::Limpeza => {
            if let Some(depois) = depois_da_limpeza(estado, desfecho, sondagem) {
                saida.push_str(&format!("  Sobra: {}\n", descrever_a_sobra(&depois)));
            }
        }
    }

    saida
}

/// O nome da pasta da imagem, para as frases que falam dela.
///
/// Os dois ramos que a usam so sao alcancaveis por operacao que nomeia imagem
/// — o `Concluida` sem veredito e o `Truncado` —, e o vazio aqui e a rede que
/// impede uma frase falando de `` ` ` `` se um dia deixarem de ser.
fn nome_da_pasta(colheita: &Colheita) -> String {
    colheita
        .estado
        .operacao
        .imagem()
        .map(|nome| nome.to_string())
        .unwrap_or_default()
}

/// A linha `Sobra` da limpeza.
fn descrever_a_sobra(depois: &Depois) -> String {
    match depois {
        Depois::Saiu => "saiu".to_string(),
        Depois::Ficou { sobra } => format!("nao saiu · o disco ainda tem {sobra}"),
        Depois::NaoSeSabe => "nao se sabe · a lista de discos nova nao mostra o disco".to_string(),
    }
}

/// O que dizer depois de uma limpeza que o `wipefs` deu por concluida.
///
/// Saindo a sobra, o passo seguinte e o backup que ela impedia, e ele passa
/// sem `arca sondar`: a lista que ele le e a que a receita acabou de gravar.
fn conselho_da_limpeza(colheita: &Colheita) -> String {
    match depois_da_limpeza(colheita.estado, colheita.desfecho, colheita.sondagem) {
        Some(Depois::Saiu) => "\n  Proximo passo:  arca backup <nome>\n".to_string(),
        Some(Depois::Ficou { .. }) => format!(
            "\n  A sobra continua no disco. O que o wipefs disse esta em\n\
             \x20 ARCA-LOGS\\{}\\{}\n",
            colheita.estado.pasta_do_log(),
            crate::receita::REGISTRO_DO_WIPEFS
        ),
        Some(Depois::NaoSeSabe) | None => {
            "\n  Para saber se a sobra saiu, rode:  arca sondar\n".to_string()
        }
    }
}

/// O que a sondagem entrega, dito onde alguem le depois de ela rodar: o
/// proximo comando.
///
/// Ela nao produz imagem e nao tem veredito: o que ela produz e o nome que o
/// **Linux** da ao disco deste computador, e o valor disso e o `arca backup`, que
/// recusava, passar a funcionar. Ate a WPC-670 a tela dizia tambem onde a
/// lista ficou e sugeria um `--dry-run`; desde 08/12/2026 diz so o passo
/// seguinte.
fn conselho_da_sondagem(colheita: &Colheita) -> String {
    // A sobra de outro sistema e dita aqui, na hora em que e vista pela
    // primeira vez, e nao so quando o `arca backup` recusar (WPC-673). O
    // conselho de sempre ("proximo passo: arca backup") seria falso: com ela o
    // Clonezilla nao salva a tabela de particao, para pedindo Enter, e a
    // imagem sai reprovada.
    let com_sobra: Vec<String> = colheita
        .sondagem
        .unwrap_or_default()
        .iter()
        .filter_map(|disco| {
            disco
                .sobra
                .as_ref()
                .map(|sobra| format!("{} ({sobra})", disco.nome))
        })
        .collect();
    if !com_sobra.is_empty() {
        // O conselho e o da primeira sobra: num disco so, que e o caso visto,
        // e a unica. Desde a WPC-677 ele manda o `arca clean` quando a sobra e
        // a que ele tira.
        let primeira = colheita
            .sondagem
            .unwrap_or_default()
            .iter()
            .find_map(|disco| disco.sobra.as_deref())
            .unwrap_or_default();
        return format!(
            "\n  Sobra de outro sistema no disco: {}.\n  Com ela o backup sai reprovado. {}\n",
            com_sobra.join(", "),
            limpeza::como_tirar(primeira)
        );
    }

    match colheita.sondagem {
        Some(discos) if !discos.is_empty() => {
            "\n  Proximo passo:  arca backup <nome>\n".to_string()
        }

        // O desfecho diz `OK` e nao ha lista: as duas afirmacoes nao cabem
        // juntas, e a que vale e a segunda. E o caso que o `if` da receita
        // existe para tornar raro — com o `lsblk` falhando o desfecho diria
        // `FALHOU` —, e este ramo cobre o que sobra dele.
        _ => {
            "\n  A sondagem terminou sem lista de discos. Rode de novo:  arca sondar\n".to_string()
        }
    }
}

/// O que fazer a seguir, quando ha o que fazer.
///
/// Uma linha que so diz o que aconteceu empurra o problema de volta para quem
/// nao sabe resolve-lo — e a mesma regra que os avisos do pre-voo seguem.
fn conselho(colheita: &Colheita) -> String {
    // A falha ao encerrar fala primeiro, e nao por gravidade: e a unica que
    // pede uma acao **agora**. O desfecho ja esta dito nas linhas acima e nao
    // muda mais; um job que ficou pendente por acidente vai reaparecer no
    // proximo `arca status` como se houvesse alguma coisa esperando.
    //
    // WPC-670, 08/12/2026: a tela diz o que falhou e o que fazer. Que o
    // `estado.json` continua `armado`, que o dispositivo ja foi desarmado e
    // que o selo continua gravado e o porque de rodar de novo funcionar, e
    // mora aqui.
    if let Encerramento::NaoDeuParaEncerrar { motivo } = colheita.encerramento {
        return format!(
            "\n  O resultado foi lido, e nao deu para registrar a colheita:\n\
             \x20 {motivo}\n\
             \x20 Resolva isso e rode `arca resultado` de novo.\n"
        );
    }

    match colheita.desfecho {
        // A restauracao tem conselho proprio no ramo do exito, e o backup nao
        // tem nenhum: la o exito e exito, e ha dois sinais independentes
        // dizendo isso. Aqui ha um so.
        Encontrado::Arquivo(Julgamento::Concluida)
            if colheita.estado.operacao.tipo() == Operacao::Restauracao =>
        {
            conselho_da_restauracao()
        }

        // A sondagem concluida tem conselho proprio, e ele e o que ela existe
        // para dizer: o oraculo do §4.5 passou a existir, e o comando que
        // recusava agora funciona.
        Encontrado::Arquivo(Julgamento::Concluida)
            if colheita.estado.operacao.tipo() == Operacao::Sondagem =>
        {
            conselho_da_sondagem(colheita)
        }

        Encontrado::Arquivo(Julgamento::Concluida)
            if colheita.estado.operacao.tipo() == Operacao::Limpeza =>
        {
            conselho_da_limpeza(colheita)
        }

        // O ARCA nao apaga nada (B-10), e a pasta reprovada continua no
        // ARCAVAULT; a tela ja nao diz isso desde a WPC-670 (08/12/2026),
        // porque nao muda o que a pessoa faz. O outro nome e porque o ARCA
        // nunca escreve por cima (B-3).
        Encontrado::Arquivo(Julgamento::Concluida) => match colheita.pasta.map(|p| &p.especie) {
            Some(imagens::Especie::Imagem {
                veredito: Some(Veredito::Aprovada),
            }) => String::new(),
            _ => format!(
                "\n  A imagem `{}` nao esta aprovada e nao serve para restaurar.\n\
                 \x20 Para gravar de novo, use outro nome.\n",
                nome_da_pasta(colheita)
            ),
        },
        // So o backup deixa pasta pela metade: na verificacao e na
        // restauracao a pasta e a imagem que ja existia, e chama-la de
        // incompleta seria falso. Ate a WPC-670 a frase dizia `RESIDUO` nas
        // tres. Ela nao aparece para restaurar (L-2), e o ARCA nao a apaga
        // (B-10).
        Encontrado::Arquivo(Julgamento::Truncado)
            if colheita.estado.operacao.tipo() == Operacao::Backup =>
        {
            format!(
                "\n  O backup parou no meio, e a pasta `{}` ficou incompleta.\n\
                 \x20 Para gravar de novo, use outro nome.\n",
                nome_da_pasta(colheita)
            )
        }
        Encontrado::Arquivo(Julgamento::Truncado) => {
            "\n  A operacao parou no meio. Rode o comando de novo.\n".to_string()
        }
        // **A causa do F8 veio do marco da WPC-658, e o `arca status` nao a
        // via.** Em 06/12/2026 dois dispositivos armaram com a releitura de C-6
        // limpa — entrada apontada para o ARCABOOT, `bootsequence` marcado — e
        // o computador voltou direto para o Windows em 24 s. Um boot pelo F8
        // consertou. O teste da tarde derrubou a suspeita de que fosse a ordem
        // permanente: sem a entrada "UEFI OS" no `displayorder`, o boot unico
        // rodou do mesmo jeito. O que o F8 muda e estado do firmware que o
        // `bcdedit` nao mostra, e por isso o ARCA nao confere antes de reiniciar:
        // so diz a saida aqui, onde ela e util.
        //
        // O texto aprovado no WPC-661 listava as tres causas que deixam este
        // rastro (o firmware ignorou o boot unico, o Clonezilla abriu o menu,
        // o boot nao aconteceu) e mandava conferir o `arca status` nas outras
        // duas. A WPC-670, em 08/12/2026, deixou so o que fazer: rodar de novo
        // vale nos tres casos, e o boot a mao so no que tem conserto.
        Encontrado::SemArquivo => concat!(
            "\n  Rode o comando de novo. Se o computador tinha voltado direto ao Windows,\n",
            "  antes faca uma vez um boot pelo dispositivo, a mao: reinicie, aperte a\n",
            "  tecla do menu de boot (F8, F11 ou F12), escolha o dispositivo, espere o\n",
            "  menu do Clonezilla e desligue.\n"
        )
        .to_string(),
        // "Nao consegui olhar" nao e "nao rodou": a operacao pode ter dado
        // certo, e o job fica pendente para a colheita ser tentada de novo
        // com o mesmo selo (ADR-0005).
        Encontrado::NaoDeuParaLer { .. } => concat!(
            "\n  A operacao pode ter dado certo. Resolva o problema de leitura e rode\n",
            "  `arca resultado` de novo.\n"
        )
        .to_string(),
        // **A sondagem aponta o arquivo pelo nome, e as outras três não podem.**
        //
        // Nelas o log é do `ocs-sr` ou do `ocs-chkimg`, e o que está lá é
        // centenas de linhas de progresso — dizer "olhe a pasta" é o melhor que
        // se pode fazer. Na sondagem o arquivo tem **uma linha**, e ela é a
        // mensagem do `lsblk` dizendo o que ele recusou: mandar procurar na
        // pasta seria esconder a resposta a um `cd` de distância. Ela
        // sobrevive ao desligamento porque o `2>&1` da receita aponta para la,
        // e a causa provavel e uma flag que esta versao do util-linux nao
        // conhece: as flags sao reconstrucao do formato do arquivo, e nao ha
        // captura da linha de comando do Clonezilla (§10.2.5). Isso saiu da
        // tela na WPC-670 (08/12/2026).
        //
        // Medido na falha forçada de 24/08/2026: `lsblk: unknown column:
        // FLAGQUENAOEXISTE`, quarenta bytes, no `blkdev.list`.
        Encontrado::Arquivo(Julgamento::Falhou)
            if colheita.estado.operacao.tipo() == Operacao::Sondagem =>
        {
            format!(
                "\n  A sondagem falhou. A mensagem do erro esta em\n\
                 \x20 ARCA-LOGS\\{}\\blkdev.list\n",
                colheita.estado.pasta_do_log()
            )
        }

        // Na limpeza o log e uma linha so, a do `wipefs`, e a tela o nomeia
        // pela razao da sondagem acima (WPC-677).
        Encontrado::Arquivo(Julgamento::Falhou)
            if colheita.estado.operacao.tipo() == Operacao::Limpeza =>
        {
            format!(
                "\n  O wipefs falhou. A mensagem dele esta em\n\
                 \x20 ARCA-LOGS\\{}\\{}\n",
                colheita.estado.pasta_do_log(),
                crate::receita::REGISTRO_DO_WIPEFS
            )
        }

        Encontrado::Arquivo(Julgamento::Falhou) => format!(
            "\n  O Clonezilla falhou. O log esta em ARCA-LOGS\\{}\\\n",
            colheita.estado.pasta_do_log()
        ),
        // O arquivo continua onde estava: o ARCA nao acredita nele (C-11) e
        // nao o apaga (B-10).
        Encontrado::Arquivo(Julgamento::JobFantasma { .. })
        | Encontrado::Arquivo(Julgamento::NaoPertenceAoArca(_)) => {
            "\n  O resultado achado nao e deste job, e foi ignorado. Rode o comando de novo.\n"
                .to_string()
        }

        // S-7: o job ficou gasto, e o que resta e armar de novo no computador
        // que o armou. Nao ha pasta a olhar: nada foi gravado (WPC-675).
        Encontrado::Arquivo(Julgamento::OutroComputador(os_dois)) => format!(
            "\n  Para fazer esta operacao, rode o comando de novo no {}.\n",
            os_dois.quem_armou
        ),
    }
}

/// O que dizer depois de uma restauracao que o Clonezilla deu por concluida.
///
/// Tres linhas, uma frase em cada, e nenhuma delas e "deu tudo certo".
///
/// **A tela mandava religar, e quem a lê ja religou.** Ate 27/08/2026 o texto
/// fechava com "o juiz que falta e o Windows subir: religue e confira" — um
/// pedido impossivel de atender, porque atende-lo e a condicao para ver a
/// tela. [`crate::comandos::restore::montar_o_armado`] manda remover o
/// dispositivo, religar, e **so entao** reconectar para colher; o `arca.log`
/// destruido do paragrafo abaixo e a prova disso dentro do proprio texto.
/// Quem lê esta tela esta dentro do Windows que voltou da imagem, e o que
/// falta a ele nao e religar: e abrir o que restaurou.
///
/// **P-6 dói mais deste lado**, e por isso a linha do exito e morna. No backup
/// ha dois sinais independentes sobre o codigo de saida: a conferencia nativa
/// que o Clonezilla faz por padrao — e que `-scs` desligaria, razao de ele
/// ficar de fora (ADR-0004) — e o `ocs-chkimg` explicito de B-9. Na
/// restauracao ha uma conferencia parecida, e ela e sobre **outra pergunta**:
/// `-scr` desligaria a checagem de que a imagem e restauravel, e ela roda
/// **antes** de gravar. Nenhuma delas olha o resultado da gravacao. Se o
/// `ocs-sr` devolver zero ao falhar, o `if/then/else` de R-5 escreve `OK`
/// sobre uma restauracao quebrada, e o unico juiz que sobra e o Windows subir
/// — que e o que ja aconteceu, e e o que a tela diz.
///
/// **O `arca.log` deste lado foi destruido pela propria operacao.** Ele mora em
/// `%LOCALAPPDATA%\ARCA`, no `C:`, que e o que a restauracao substitui. E uma
/// consequencia de §4.1 que so agora tem dente: o registro do lado Windows de
/// que o job foi armado nao existe mais, e o que sobrevive e o `estado.json`
/// do `ARCABOOT` — que e exatamente o que §4.1 existe para garantir. O
/// `arca.log` que estiver la agora e o de **dentro da imagem**, e as linhas
/// dele sao de outro tempo.
///
/// **A janela do [ADR-0009] fechou aqui, e ela era destrutiva.** O desarmar ja
/// aconteceu — a linha acima diz isso —, e a partir de agora um reinicio com o
/// dispositivo conectado para no menu do Clonezilla em vez de restaurar de
/// novo. Esta e a unica das tres razoes que sobreviveu **como frase** na tela,
/// e o motivo e a hora: o dispositivo esta conectado neste instante, e ate a
/// WPC-671 o `arca restore` tinha avisado em caixa alta que religar com ele
/// plugado RESTAURARIA DE NOVO. Desde a WPC-675 a trava 1 de S-7 ja impedia
/// isso, e desde a WPC-671 o aviso diz que o reinicio do fim pode voltar ao
/// Clonezilla sem restaurar; a frase continua porque o medo e o mesmo, e
/// fecha-lo e o unico dos tres porques que muda o que a pessoa faz nos
/// proximos minutos.
///
/// **E so isso.** O resto — a comparacao com os dois sinais do backup, o
/// caminho do `%LOCALAPPDATA%`, o `estado.json` que sobreviveu, o numero do
/// ADR — e registro de projeto: mora aqui e nos ADRs, e quem colhe uma
/// restauracao nao o pediu. Mesmo corte de [`conselho_da_sondagem`] e
/// [`linha_da_ordem`], e pelo mesmo motivo.
///
/// A WPC-670, em 08/12/2026, cortou mais duas frases: onde ficou o log do
/// Clonezilla (`ARCA-LOGS\restauracao-<nome>\arca-restore.log`), que nao muda
/// nada para quem restaurou com sucesso, e que o `arca.log` do `C:` veio de
/// dentro da imagem, que e a consequencia de §4.1 contada acima.
///
/// A WPC-694, em 09/12/2026, trocou "o SSD" por "o dispositivo", porque um
/// pendrive preparado tambem e um. As duas linhas quebradas no meio da frase
/// ja nao cabiam com a palavra mais longa, e viraram tres, uma frase em cada,
/// com as mesmas palavras.
///
/// [ADR-0009]: ../../docs/adr/0009-a-ordem-permanente-muda-no-ciclo-de-boot.md
fn conselho_da_restauracao() -> String {
    concat!(
        "\n  Restauracao concluida: este Windows e o que voltou da imagem.\n",
        "  Confira seus programas e arquivos.\n",
        "  Religar com o dispositivo conectado nao restaura de novo.\n",
    )
    .to_string()
}

/// Nao ha `estado.json`: nao ha nada a colher (§5.5, ultima linha).
///
/// **Nao desarma**, e isso e deliberado. Sem job nao houve armar, e desarmar
/// aqui misturaria "colhi" com "arrumei". Quem quer desarmar sem colher tem
/// `arca desarmar`, que e o comando que a E4 criou exatamente para isso.
fn nada_a_colher(contexto: &Contexto, dispositivo: &Dispositivo) -> Resultado<()> {
    let raiz_do_vault = dispositivo.raiz_do_vault()?;
    let pastas = imagens::enumerar(contexto.arquivos, &raiz_do_vault)?;
    let donos = list::donos_do_diagnostico(contexto, &raiz_do_vault);

    // C-13 acontece **mesmo sem job**, e a razao é que ele não fala de job: a
    // ordem permanente é estado da NVRAM, e ela está suja ou não está,
    // independentemente de alguém ter armado alguma coisa. É a diferença para
    // o desarmar do parágrafo acima — aquele desfaz uma intenção do ARCA, e
    // sem job não houve intenção nenhuma.
    let ordem = ordem::devolver_o_windows(contexto.firmware)?;

    contexto.registro.info("resultado · nao ha job a colher");

    print!(
        "{}",
        montar_sem_job(
            &pastas,
            donos.as_ref(),
            dispositivo.vault.livre_bytes,
            &ordem
        )
    );
    Ok(())
}

/// A primeira linha de quando nao ha job, no comando de verdade e no ensaio.
const SEM_JOB: &str = "Nao ha job a colher.\n";

/// A tela de quando nao ha job.
///
/// Ate a WPC-670 ela explicava a falta do `estado.json` e lembrava o
/// `arca desarmar`. Desde 08/12/2026 diz so que nao ha o que colher: quem
/// rodou `arca resultado` para conferir nao pediu o porque.
pub fn montar_sem_job(
    pastas: &[Pasta],
    donos: Option<&Donos>,
    livre_bytes: u64,
    ordem: &OrdemDevolvida,
) -> String {
    let mut saida = SEM_JOB.to_string();
    saida.push_str(&linha_da_ordem(ordem));
    saida.push('\n');
    saida.push_str(&list::montar_no_diagnostico(pastas, donos, livre_bytes));
    saida
}

/// O job ja foi colhido antes. Nao se colhe duas vezes.
fn ja_colhido(contexto: &Contexto, dispositivo: &Dispositivo, estado: &Estado) -> Resultado<()> {
    let raiz_do_vault = dispositivo.raiz_do_vault()?;
    let pastas = imagens::enumerar(contexto.arquivos, &raiz_do_vault)?;
    let donos = list::donos_do_diagnostico(contexto, &raiz_do_vault);

    // C-13 também aqui, e este é o caso que o pedido de P-20 mais usa: colher
    // duas vezes é o que alguém faz quando quer conferir. O ADR-0008 decidiu
    // que colher não se repete, e isso continua valendo para o job — mas a
    // ordem permanente não é o job, e recusar-se a arrumá-la porque o desfecho já
    // foi lido seria deixar o computador bootando no dispositivo por um motivo
    // que não tem nada que ver.
    let ordem = ordem::devolver_o_windows(contexto.firmware)?;

    contexto.registro.info(format!(
        "resultado · o job {} ja estava colhido",
        estado.descricao()
    ));

    print!(
        "{}",
        montar_ja_colhido(
            estado,
            &pastas,
            donos.as_ref(),
            dispositivo.vault.livre_bytes,
            &ordem
        )
    );
    Ok(())
}

/// O job de outro computador, colhido pela colheita de antes do comando
/// (WPC-678).
///
/// Ele nao e colhido de novo: o desfecho ja saiu na linha `Havia um job do WPC
/// sem colher`, logo acima, e o desarme ja aconteceu. Falta o que a tela do
/// `arca resultado` diz depois do desfecho: a ordem permanente deste computador,
/// as imagens e o que fazer. O codigo de saida de S-5 e decidido em
/// [`crate::app::executar`], que ja o decidia para este caso.
fn do_job_colhido_acima(
    contexto: &Contexto,
    dispositivo: &Dispositivo,
    job: &JobDeOutro,
    desarme: &Desarme,
) -> Resultado<()> {
    let raiz_do_vault = dispositivo.raiz_do_vault()?;
    let pastas = imagens::enumerar(contexto.arquivos, &raiz_do_vault)?;
    let donos = list::donos_do_diagnostico(contexto, &raiz_do_vault);

    // C-13 deste computador, como no `ja_colhido`: a ordem permanente nao e o
    // job, e a do dono do job a colheita ja anotou para ele devolver.
    let ordem = ordem::devolver_o_windows(contexto.firmware)?;
    let sondagem = ler_a_sondagem_do_job(contexto.arquivos, &raiz_do_vault, &job.estado);

    contexto.registro.info(format!(
        "resultado · o job {} do {} foi colhido acima, antes do comando",
        job.estado.descricao(),
        job.de
    ));

    print!(
        "{}",
        montar_colhido_acima(&Colheita {
            estado: &job.estado,
            desfecho: &job.desfecho,
            pasta: job.pasta.as_ref(),
            sondagem: sondagem.as_deref(),
            desarme,
            ordem: Some(&ordem),
            encerramento: &Encerramento::Encerrado,
            pastas: &pastas,
            donos: donos.as_ref(),
            livre_bytes: dispositivo.vault.livre_bytes,
        })
    );
    Ok(())
}

/// A tela do `arca resultado` depois de a colheita ter encerrado o job de
/// outro computador.
///
/// Sem cabecalho, sem `Desfecho` e sem `Desarmando dispositivo`: a linha de
/// cima ja disse de quem era o job e como terminou, e repetir seria dizer duas
/// vezes. Sem `Nao ha job a colher`, que contradizia a linha de cima.
pub fn montar_colhido_acima(colheita: &Colheita) -> String {
    let mut saida = colheita.ordem.map(linha_da_ordem).unwrap_or_default();
    if !saida.is_empty() {
        saida.push('\n');
    }
    saida.push_str(&list::montar_no_diagnostico(
        colheita.pastas,
        colheita.donos,
        colheita.livre_bytes,
    ));
    saida.push_str(&conselho_do_job_de_outro(colheita));
    saida
}

/// O mesmo [`conselho`] do computador que armou, menos o que fala **deste**
/// computador.
///
/// A restauracao concluida diz que este Windows e o que voltou da imagem, e a
/// sondagem e a limpeza concluidas mandam o `arca backup` pela lista de discos
/// que gravaram. No computador que so colheu, as tres seriam falsas: o
/// Windows restaurado e a lista sao do dono do job. O `concluido` da linha de
/// cima basta.
fn conselho_do_job_de_outro(colheita: &Colheita) -> String {
    match (colheita.desfecho, colheita.estado.operacao.tipo()) {
        (
            Encontrado::Arquivo(Julgamento::Concluida),
            Operacao::Restauracao | Operacao::Sondagem | Operacao::Limpeza,
        ) => String::new(),
        _ => conselho(colheita),
    }
}

/// A primeira linha de quando o ultimo job ja foi colhido, no comando de
/// verdade e no ensaio.
fn o_ultimo_ja_foi_colhido(estado: &Estado) -> String {
    format!(
        "Nao ha job a colher: o ultimo ({}) ja foi colhido.\n",
        estado.descricao()
    )
}

/// A tela de quando o ultimo job ja foi colhido.
///
/// Ate a WPC-670 ela trazia o selo, a hora do armar ("informativo, nunca
/// comparado") e um paragrafo dizendo que colher duas vezes nao muda nada.
/// Desde 08/12/2026, uma linha: qual foi o ultimo job, e que ja foi colhido.
pub fn montar_ja_colhido(
    estado: &Estado,
    pastas: &[Pasta],
    donos: Option<&Donos>,
    livre_bytes: u64,
    ordem: &OrdemDevolvida,
) -> String {
    let mut saida = o_ultimo_ja_foi_colhido(estado);
    saida.push_str(&linha_da_ordem(ordem));
    saida.push('\n');
    saida.push_str(&list::montar_no_diagnostico(pastas, donos, livre_bytes));
    saida
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::desarme::MarcaDeBootUnico;
    use crate::desfecho::NaoEDesfecho;
    use crate::duplos::{datada, operacao_de_exemplo, pasta_de_imagem};
    use crate::estado::MomentoDoArmar;
    use crate::imagens::Especie;
    use crate::receita::{Operacao, OperacaoPedida, Selo};
    use std::path::PathBuf;

    const DO_JOB: &str = "a3f1c9e07b2d4856";

    /// A ordem que já estava certa, que é o caso em que C-13 não tem o que
    /// dizer.
    ///
    /// É o padrão dos testes desta seção de propósito: eles falam do desfecho
    /// e do job, e a linha sobre a ordem permanente no meio da saída faria as asserções deles passarem por coincidência de
    /// substring. Quem exercita o outro caso são os dois testes ao lado.
    fn ordem() -> OrdemDevolvida {
        OrdemDevolvida::JaEstavaNaFrente
    }

    use crate::duplos::placa_do_wpc;

    fn estado(situacao: Situacao) -> Estado {
        Estado {
            computador: placa_do_wpc(),
            selo: Selo::novo(DO_JOB).unwrap(),
            operacao: operacao_de_exemplo(Operacao::Backup),
            armado_em: MomentoDoArmar::agora(&crate::duplos::RelogioParado::em(
                "2026-08-22T19:14:03",
            )),
            situacao,
        }
    }

    fn imagem(nome: &str, veredito: Option<Veredito>) -> Pasta {
        datada(
            pasta_de_imagem(nome, 38_823_623_035, veredito),
            "2026-08-22T09:14:02",
        )
    }

    fn desarme() -> Desarme {
        Desarme {
            caminho_do_grub: PathBuf::from(r"R:\boot\grub\grub.cfg"),
            blocos_removidos: 1,
            default_devolvido: true,
            grub_regravado: true,
            boot_unico: MarcaDeBootUnico::Removida {
                entradas: vec!["{f4057bd0-65a4-11f1-b0f1-aa4ed9bd2b34}".to_string()],
            },
        }
    }

    fn colher(desfecho: Encontrado, veredito: Option<Veredito>) -> String {
        let encerramento = if encerra_o_job(&desfecho) {
            Encerramento::Encerrado
        } else {
            Encerramento::ContinuaPendente
        };
        colher_com(desfecho, veredito, encerramento)
    }

    fn colher_com(
        desfecho: Encontrado,
        veredito: Option<Veredito>,
        encerramento: Encerramento,
    ) -> String {
        colher_com_ordem(desfecho, veredito, encerramento, Some(ordem()))
    }

    /// `None` e a devolucao da ordem que falhou (WPC-699).
    fn colher_com_ordem(
        desfecho: Encontrado,
        veredito: Option<Veredito>,
        encerramento: Encerramento,
        ordem: Option<OrdemDevolvida>,
    ) -> String {
        let estado = estado(Situacao::Armado);
        let pastas = vec![
            imagem("2026-08-21_WindowsCompleto", Some(Veredito::Aprovada)),
            imagem("2026-08-22_Apps", veredito),
        ];
        let desarme = desarme();
        let pasta = pastas.iter().find(|p| p.nome == "2026-08-22_Apps");

        montar(&Colheita {
            estado: &estado,
            desfecho: &desfecho,
            pasta,
            sondagem: None,
            desarme: &desarme,
            ordem: ordem.as_ref(),
            encerramento: &encerramento,
            pastas: &pastas,
            donos: None,
            livre_bytes: 176_312_811_520,
        })
    }

    #[test]
    fn a_ordem_devolvida_sai_em_linha_propria_e_diz_que_liga_no_windows() {
        // A E8 registrou que misturar "colhi" com "arrumei" tira de quem le a
        // informacao de qual das duas aconteceu. Sao duas linhas. Desde a
        // WPC-670 a da ordem nao nomeia a entrada que estava na frente — e um
        // GUID —, e diz o que responde a pergunta que fez C-13 existir: e
        // agora, ligando com o dispositivo na mesa?
        let saida = colher_com_ordem(
            Encontrado::Arquivo(Julgamento::Concluida),
            Some(Veredito::Aprovada),
            Encerramento::Encerrado,
            Some(OrdemDevolvida::Devolvida {
                estava_na_frente: "ARCA · {f4057bd0-65a4-11f1-b0f1-aa4ed9bd2b34}".to_string(),
            }),
        );

        // WPC-694: as duas linhas como o usuario as aprovou em 09/12/2026. O
        // "corrigida:" saiu, e "o SSD" virou "o dispositivo".
        assert!(
            saida.contains(
                "  Ordem de boot ................... liga no Windows, com ou sem o dispositivo\n"
            ),
            "{saida}"
        );
        assert!(!saida.contains("{f4057bd0-"), "{saida}");
        assert!(!saida.contains("SSD"), "{saida}");

        // E a linha do desarmar continua sendo a do desarmar. As duas acoes
        // aconteceram, e nenhuma pode ser lida como a outra.
        assert!(
            saida.contains("  Desarmando dispositivo .......... ok\n"),
            "{saida}"
        );
    }

    #[test]
    fn sem_conserto_a_saida_nao_promete_conserto_nenhum() {
        // Um `ok` sobre acao que nao aconteceu e a mentira que este projeto ja
        // contou duas vezes (§11), e a E4 pegou a versao dela no desarmar —
        // "Havia receita armada" quando nao havia. Sem conserto, desde a
        // WPC-670, nao ha linha nenhuma sobre a ordem.
        let saida = colher(
            Encontrado::Arquivo(Julgamento::Concluida),
            Some(Veredito::Aprovada),
        );

        assert!(!saida.contains("Ordem de boot"), "{saida}");
        assert!(
            !saida.contains("liga no Windows"),
            "o conselho do conserto saiu sem conserto: {saida}"
        );
    }

    #[test]
    fn sem_a_ordem_devolvida_a_tela_ainda_diz_o_desfecho_e_o_desarme() {
        // WPC-699 (10/12/2026): a devolucao da ordem falhou depois de o
        // desfecho ser lido e de o dispositivo ser desarmado. Ate ali a tela
        // inteira se perdia atras do `erro:`. O erro sai depois desta tela, e
        // ela nao promete o conserto que nao houve.
        let saida = colher_com_ordem(
            Encontrado::Arquivo(Julgamento::Concluida),
            Some(Veredito::Aprovada),
            Encerramento::Encerrado,
            None,
        );

        assert!(
            saida.starts_with("Backup 2026-08-22_Apps · 22/08 · 36,2 GB\n"),
            "{saida}"
        );
        assert!(saida.contains("  Desfecho: concluida\n"), "{saida}");
        assert!(
            saida.contains("  Desarmando dispositivo .......... ok\n"),
            "{saida}"
        );
        assert!(saida.contains("Imagens em ARCAVAULT:"), "{saida}");
        assert!(!saida.contains("Ordem de boot"), "{saida}");
        assert!(!saida.contains("liga no Windows"), "{saida}");
    }

    #[test]
    fn a_ordem_e_consertada_tambem_quando_nao_ha_job() {
        // C-13 nao fala de job: a ordem permanente esta suja ou nao esta,
        // tenha alguem armado alguma coisa ou nao. E o caminho por onde o
        // conserto chega a quem rodou `arca resultado` so para conferir.
        let pastas = vec![imagem("2026-08-22_Apps", Some(Veredito::Aprovada))];
        let devolvida = OrdemDevolvida::Devolvida {
            estava_na_frente: "ARCA · {f4057bd0}".to_string(),
        };

        let sem_job = montar_sem_job(&pastas, None, 176_312_811_520, &devolvida);
        let ja_colhido = montar_ja_colhido(
            &estado(Situacao::Colhido),
            &pastas,
            None,
            176_312_811_520,
            &devolvida,
        );

        for saida in [&sem_job, &ja_colhido] {
            assert!(saida.contains("Ordem de boot"), "{saida}");
            // **O que muda para quem religa, e nao so o rotulo.** A primeira
            // versao deste teste cobrava so a linha, e com isso deixou passar
            // um `montar_ja_colhido` que tinha a linha e **nao** tinha o
            // conselho. Quem rodou o comando de verdade viu; o teste nao.
            assert!(
                saida.contains("liga no Windows, com ou sem o dispositivo"),
                "a saida conserta e nao diz o que isso significa: {saida}"
            );
            // E nenhum dos dois passa a dizer que desarmou: continuam sendo
            // os caminhos que **nao** desarmam.
            assert!(!saida.contains("Desarmando"), "{saida}");
        }
    }

    #[test]
    fn a_saida_tem_as_quatro_partes_do_paragrafo_5_4() {
        let saida = colher(
            Encontrado::Arquivo(Julgamento::Concluida),
            Some(Veredito::Aprovada),
        );

        // 1. o desfecho do job, 2. o veredito da imagem,
        // 3. o `Desarmando dispositivo`, 4. a listagem.
        assert!(saida.starts_with("Backup 2026-08-22_Apps · 22/08 · 36,2 GB\n"));
        assert!(saida.contains("Desfecho: concluida\n"));
        assert!(saida.contains("Verificacao: APROVADA\n"));
        assert!(saida.contains("  Desarmando dispositivo .......... ok\n"));
        assert!(saida.contains("Imagens em ARCAVAULT:"));
        assert!(saida.contains("164 GB livres"));

        // WPC-670: nada interno, nenhum identificador de regra, e nenhuma
        // linha que passe de 80 colunas.
        for vazamento in ["Selo", "grub.cfg", "Job ", "(S-", "(C-", "(B-"] {
            assert!(!saida.contains(vazamento), "vazou `{vazamento}`:\n{saida}");
        }
        for linha in saida.lines() {
            assert!(linha.chars().count() <= 80, "linha longa: {linha:?}");
        }
    }

    #[test]
    fn desfecho_ok_com_imagem_reprovada_mostra_os_dois_sem_um_esconder_o_outro() {
        // S-5 na letra. O caso construido e o **dificil**: os dois sinais
        // discordam, e o desenho inteiro do §5.5 e do ADR-0003 existe porque
        // eles sao independentes.
        let saida = colher(
            Encontrado::Arquivo(Julgamento::Concluida),
            Some(Veredito::Reprovada),
        );

        assert!(saida.contains("Desfecho: concluida"), "{saida}");
        assert!(saida.contains("Verificacao: REPROVADA"), "{saida}");
        assert!(saida.contains("nao serve para restaurar"), "{saida}");
    }

    // ──────────── a recusa por outro computador, da WPC-675 ────────────

    /// O dispositivo do caso 1 do WPC-675 depois de o `CARR` dar boot por
    /// ele: os dois computadores apresentados, e o que a trava 2 deixou na
    /// pasta do log de uma restauracao armada no `WPC`.
    fn recusada_no_note() -> crate::duplos::ArquivosEmMemoria {
        use crate::duplos::{NOME_DO_WPC_NO_DISPOSITIVO, PLACA_DO_NOTE};
        crate::duplos::ArquivosEmMemoria::novo()
            .com(NOME_DO_WPC_NO_DISPOSITIVO, "WPC\n")
            .com(
                format!(r"E:\ARCA-LOGS\sondagem-{PLACA_DO_NOTE}\computador.txt"),
                "CARR\n",
            )
            .com(
                r"E:\ARCA-LOGS\restauracao-2026-08-22_Apps\arca-fim.txt",
                &format!("ARCA_SELO={DO_JOB}\nARCA_COMPUTADOR=OUTRO\nARCA_FIM\n"),
            )
            // O `dmidecode` escreve em minuscula (`crate::computador`).
            .com(
                r"E:\ARCA-LOGS\restauracao-2026-08-22_Apps\arca-placa.txt",
                &format!("{}\n", PLACA_DO_NOTE.to_ascii_lowercase()),
            )
    }

    fn restauracao_do_wpc() -> Estado {
        Estado {
            operacao: operacao_de_exemplo(Operacao::Restauracao),
            ..estado(Situacao::Armado)
        }
    }

    /// O que o `arca resultado` lê no lugar do desfecho da restauracao do
    /// `WPC`, num `ARCAVAULT` em `E:`.
    fn desfecho_da_restauracao(arquivos: &dyn Arquivos) -> Encontrado {
        let estado = restauracao_do_wpc();
        crate::desfecho::encontrar(
            arquivos,
            Path::new(r"E:\"),
            &estado.pasta_do_log(),
            &estado.selo,
            &estado.computador,
        )
    }

    #[test]
    fn a_recusa_sai_lida_com_os_dois_computadores_nomeados() {
        let desfecho = desfecho_da_restauracao(&recusada_no_note());
        assert_eq!(
            desfecho.to_string(),
            "recusada · o dispositivo deu boot em CARR, e este job foi armado em WPC"
        );
        // E e veredito sobre o job: ele se encerra, e fica gasto.
        assert!(encerra_o_job(&desfecho));
        assert!(julgar_o_conjunto(&desfecho, None, Operacao::Restauracao).is_some());
    }

    #[test]
    fn o_computador_que_o_dispositivo_nao_conhece_sai_pelo_numero() {
        // So o WPC apresentado: o CARR nunca rodou `arca sondar` neste
        // dispositivo, e a tela diz o numero dele em vez de inventar um nome.
        let arquivos = recusada_no_note();
        let sem_o_note = crate::duplos::ArquivosEmMemoria::novo()
            .com(crate::duplos::NOME_DO_WPC_NO_DISPOSITIVO, "WPC\n")
            .com(
                r"E:\ARCA-LOGS\restauracao-2026-08-22_Apps\arca-fim.txt",
                &arquivos
                    .conteudo_de(r"E:\ARCA-LOGS\restauracao-2026-08-22_Apps\arca-fim.txt")
                    .unwrap(),
            )
            .com(
                r"E:\ARCA-LOGS\restauracao-2026-08-22_Apps\arca-placa.txt",
                &arquivos
                    .conteudo_de(r"E:\ARCA-LOGS\restauracao-2026-08-22_Apps\arca-placa.txt")
                    .unwrap(),
            );

        let desfecho = desfecho_da_restauracao(&sem_o_note);
        assert_eq!(
            desfecho.to_string(),
            format!(
                "recusada · o dispositivo deu boot em {}, e este job foi armado em WPC",
                crate::duplos::PLACA_DO_NOTE
            )
        );
    }

    #[test]
    fn o_arca_placa_que_nao_se_deixa_lê_nao_vira_arquivo_que_nao_diz() {
        // ADR-0005, aqui: "nao consegui olhar" nunca vira "nao ha nada la". A
        // revisao da WPC-675 pegou a primeira versao dizendo que o arquivo
        // "nao diz em que computador" foi o boot quando ele so nao se deixou
        // lê — e o motivo sumia.
        let arquivos = crate::duplos::ArquivosQueRecusam::com(
            r"E:\ARCA-LOGS\restauracao-2026-08-22_Apps\arca-placa.txt",
            std::io::ErrorKind::PermissionDenied,
            "acesso negado",
        )
        .com_arquivo(crate::duplos::NOME_DO_WPC_NO_DISPOSITIVO, "WPC\n")
        .com_arquivo(
            r"E:\ARCA-LOGS\restauracao-2026-08-22_Apps\arca-fim.txt",
            &format!("ARCA_SELO={DO_JOB}\nARCA_COMPUTADOR=OUTRO\nARCA_FIM\n"),
        );

        let desfecho = desfecho_da_restauracao(&arquivos);
        let texto = desfecho.to_string();
        assert!(texto.starts_with("recusada · "), "{texto}");
        assert!(texto.contains("acesso negado"), "{texto}");
        assert!(texto.contains("armado em WPC"), "{texto}");
        assert!(!texto.contains("nao diz"), "{texto}");
    }

    #[test]
    fn a_tela_da_recusa_diz_que_nada_foi_feito_e_manda_armar_de_novo() {
        // O texto do WPC-675, caso 1: a linha do desfecho e, logo abaixo, a
        // de que nada foi tocado (encurtada na WPC-670).
        let desfecho = desfecho_da_restauracao(&recusada_no_note());
        let saida = colher_restauracao(desfecho, Some(Veredito::Aprovada));

        assert!(
            saida.contains(
                "  Desfecho: recusada · o dispositivo deu boot em CARR, e este job foi armado em WPC\n  Nada foi feito em disco nenhum.\n"
            ),
            "{saida}"
        );
        assert!(
            saida.contains("Para fazer esta operacao, rode o comando de novo no WPC."),
            "{saida}"
        );
        assert!(!saida.contains("(S-7)"), "{saida}");
        // A recusa nao e restauracao concluida: o conselho do exito nao sai.
        assert!(!saida.contains("Restauracao concluida"), "{saida}");
    }

    /// A mesma colheita, com o job sendo uma **restauracao**.
    fn colher_restauracao(desfecho: Encontrado, veredito: Option<Veredito>) -> String {
        let estado = Estado {
            operacao: operacao_de_exemplo(Operacao::Restauracao),
            ..estado(Situacao::Armado)
        };
        let pastas = vec![imagem("2026-08-22_Apps", veredito)];
        let desarme = desarme();
        let pasta = pastas.first();

        montar(&Colheita {
            estado: &estado,
            desfecho: &desfecho,
            pasta,
            sondagem: None,
            desarme: &desarme,
            ordem: Some(&ordem()),
            encerramento: &Encerramento::Encerrado,
            pastas: &pastas,
            donos: None,
            livre_bytes: 176_312_811_520,
        })
    }

    #[test]
    fn a_colheita_de_uma_restauracao_nao_mostra_o_veredito_da_imagem_de_origem() {
        // O veredito da imagem de origem e do backup que a criou, e nao diz
        // nada desta operacao. Ate a WPC-670 ele saia numa linha que explicava
        // isso; desde 08/12/2026 nao sai.
        let saida = colher_restauracao(
            Encontrado::Arquivo(Julgamento::Concluida),
            Some(Veredito::Aprovada),
        );

        assert!(saida.contains("Restauracao 2026-08-22_Apps"), "{saida}");
        assert!(saida.contains("Desfecho: concluida"), "{saida}");
        for rotulo in ["Verificacao:", "Veredito:", "Imagem de origem:"] {
            assert!(!saida.contains(rotulo), "{rotulo}\n{saida}");
        }
    }

    /// A mesma colheita, com o job sendo uma **verificacao armada** (V-2, E11).
    fn colher_verificacao(desfecho: Encontrado, veredito: Option<Veredito>) -> String {
        let estado = Estado {
            operacao: operacao_de_exemplo(Operacao::Verificacao),
            ..estado(Situacao::Armado)
        };
        let pastas = vec![imagem("2026-08-22_Apps", veredito)];
        let desarme = desarme();
        let pasta = pastas.first();

        montar(&Colheita {
            estado: &estado,
            desfecho: &desfecho,
            pasta,
            sondagem: None,
            desarme: &desarme,
            ordem: Some(&ordem()),
            encerramento: &Encerramento::Encerrado,
            pastas: &pastas,
            donos: None,
            livre_bytes: 176_312_811_520,
        })
    }

    #[test]
    fn a_colheita_de_uma_verificacao_diz_o_veredito_numa_linha_curta() {
        // Aqui o desfecho e o veredito saem do **mesmo** `if`, sobre o mesmo
        // codigo de saida do `ocs-chkimg` — num backup eles sao independentes
        // (§4.3, S-5). Ate a WPC-670 a linha explicava isso na tela; desde
        // 08/12/2026 diz so o veredito, e a explicacao mora em `montar`.
        let saida = colher_verificacao(
            Encontrado::Arquivo(Julgamento::Concluida),
            Some(Veredito::Aprovada),
        );

        assert!(saida.contains("Verificacao 2026-08-22_Apps"), "{saida}");
        assert!(saida.contains("Desfecho: concluida"), "{saida}");
        assert!(saida.contains("  Veredito: APROVADA\n"), "{saida}");
        assert!(!saida.contains("mesmo sinal"), "{saida}");
        assert!(
            !saida.contains("Imagem de origem:"),
            "esse rotulo era da restauracao:\n{saida}"
        );
    }

    #[test]
    fn uma_verificacao_reprovada_sai_como_falha() {
        // S-5 vale igual: uma imagem reprovada pelo `ocs-chkimg` e falha, e o
        // comando sai com codigo diferente de zero depois de imprimir a tela.
        let saida = colher_verificacao(
            Encontrado::Arquivo(Julgamento::Concluida),
            Some(Veredito::Reprovada),
        );

        assert!(saida.contains("Veredito: REPROVADA"), "{saida}");
        assert!(saida.contains("nao serve para restaurar"), "{saida}");
    }

    #[test]
    fn uma_verificacao_nao_ganha_o_conselho_da_restauracao() {
        // As linhas do §6.3 falam de coisas que so acontecem numa restauracao:
        // o `arca.log` que veio de dentro da imagem, o Windows que acabou de
        // voltar, o dispositivo que ainda esta conectado. Numa verificacao
        // nenhuma delas e verdade, e um conselho que sai onde nao vale e ruido
        // que ensina quem lê a pular o texto.
        let saida = colher_verificacao(
            Encontrado::Arquivo(Julgamento::Concluida),
            Some(Veredito::Aprovada),
        );

        assert!(!saida.contains("Restauracao concluida"), "{saida}");
        assert!(!saida.contains("Religar com o"), "{saida}");
    }

    #[test]
    fn uma_restauracao_concluida_sem_veredito_nao_sai_como_falha_parcial() {
        // O defeito de sujeito, agora pelo lado da tela. Ate a E9 esta saida
        // trazia `FALHA PARCIAL E FALHA TOTAL (S-5)` numa restauracao que deu
        // certo, porque a imagem de origem nao tinha `arca-check.log`.
        let saida = colher_restauracao(Encontrado::Arquivo(Julgamento::Concluida), None);

        assert!(!saida.contains("nao serve para restaurar"), "{saida}");
        assert!(saida.contains("Restauracao concluida"), "{saida}");
    }

    #[test]
    fn a_restauracao_concluida_diz_o_que_conferir_e_que_religar_nao_restaura() {
        let saida = colher_restauracao(
            Encontrado::Arquivo(Julgamento::Concluida),
            Some(Veredito::Aprovada),
        );

        // **Quem le esta tela ja religou**, e a versao anterior mandava
        // religar. Ver [`super::conselho_da_restauracao`]: o Windows subir e
        // pre-requisito para o comando rodar, e nao tarefa pendente.
        //
        // WPC-694: as mesmas palavras de antes, uma frase por linha, e "o
        // dispositivo" no lugar de "o SSD" — o texto aprovado em 09/12/2026.
        assert!(
            saida.contains(concat!(
                "\n  Restauracao concluida: este Windows e o que voltou da imagem.\n",
                "  Confira seus programas e arquivos.\n",
                // A janela do ADR-0009, que o desarmar acima fechou — o medo
                // que o `arca restore` deixou antes de reiniciar.
                "  Religar com o dispositivo conectado nao restaura de novo.\n",
            )),
            "{saida}"
        );
        assert!(!saida.contains("SSD"), "{saida}");
        for linha in saida.lines() {
            assert!(linha.chars().count() <= 80, "linha longa: {linha:?}");
        }
        // WPC-670: onde ficou o log e de onde veio o `arca.log` sairam.
        assert!(!saida.contains("arca-restore.log"), "{saida}");
        assert!(!saida.contains("arca.log"), "{saida}");
    }

    #[test]
    fn o_conselho_da_restauracao_nao_explica_o_projeto() {
        // Irmao de `o_conselho_nao_explica_o_projeto`, e a quarta tela deste
        // projeto a perder a explicacao. Aqui eram tres paragrafos: a
        // comparacao com os dois sinais do backup (`ocs-chkimg`, B-9, P-6), o
        // caminho do `%LOCALAPPDATA%` com o `estado.json` de §4.1, e o
        // mecanismo da janela do ADR-0009.
        //
        // Quem acabou de restaurar quer saber **o que conferir**, **onde o log
        // ficou** e **se pode religar com o dispositivo plugado**. Por que nao
        // ha segundo juiz do resultado e registro de projeto: mora no `///` de
        // [`super::conselho_da_restauracao`] e nos ADRs.
        let saida = colher_restauracao(
            Encontrado::Arquivo(Julgamento::Concluida),
            Some(Veredito::Aprovada),
        );

        for vazamento in [
            "(P-6)",
            "§4.1",
            "%LOCALAPPDATA%",
            "ocs-chkimg",
            "ocs-sr",
            "B-9",
            "ADR-",
            "estado.json",
            "UM sinal so",
            "arca-restore.log",
            "(S-",
            "(C-",
        ] {
            assert!(
                !saida.contains(vazamento),
                "o conselho vazou `{vazamento}`, que e registro de projeto:\n{saida}"
            );
        }

        // E o pedido impossivel que saiu em 27/08/2026: quem lê ja religou.
        assert!(
            !saida.contains("religue e confira"),
            "a tela voltou a mandar religar quem ja religou:\n{saida}"
        );
    }

    #[test]
    fn uma_restauracao_que_falhou_continua_apontando_o_log() {
        let saida = colher_restauracao(
            Encontrado::Arquivo(Julgamento::Falhou),
            Some(Veredito::Aprovada),
        );

        assert!(
            saida.contains(
                r"O Clonezilla falhou. O log esta em ARCA-LOGS\restauracao-2026-08-22_Apps\"
            ),
            "{saida}"
        );
        assert!(!saida.contains("Restauracao concluida"), "{saida}");
    }

    #[test]
    fn o_conjunto_e_julgado_pelo_pior_dos_dois() {
        let aprovada = imagem("2026-08-22_Apps", Some(Veredito::Aprovada));
        let reprovada = imagem("2026-08-22_Apps", Some(Veredito::Reprovada));
        let sem_veredito = imagem("2026-08-22_Apps", None);
        let residuo = Pasta {
            especie: Especie::Residuo,
            ..aprovada.clone()
        };
        let concluida = Encontrado::Arquivo(Julgamento::Concluida);

        assert!(julgar_o_conjunto(&concluida, Some(&aprovada), Operacao::Backup).is_none());

        // Cada um destes e uma forma de nao ter dado certo, e nenhuma delas
        // pode sair como exito.
        for (pasta, o_que) in [
            (Some(&reprovada), "reprovada"),
            (Some(&sem_veredito), "sem veredito"),
            (Some(&residuo), "residuo"),
            (None, "sem pasta"),
        ] {
            assert!(
                julgar_o_conjunto(&concluida, pasta, Operacao::Backup).is_some(),
                "desfecho OK com imagem {o_que} passou por exito"
            );
        }

        // E o desfecho ruim reprova qualquer que seja o veredito.
        for desfecho in [
            Encontrado::Arquivo(Julgamento::Falhou),
            Encontrado::Arquivo(Julgamento::Truncado),
            Encontrado::Arquivo(Julgamento::JobFantasma {
                encontrado: Selo::novo("7e02b4d1af963c85").unwrap(),
            }),
            Encontrado::Arquivo(Julgamento::NaoPertenceAoArca(NaoEDesfecho::SemLinhaDeSelo)),
            Encontrado::SemArquivo,
            Encontrado::NaoDeuParaLer {
                motivo: "x".to_string(),
            },
        ] {
            assert!(
                julgar_o_conjunto(&desfecho, Some(&aprovada), Operacao::Backup).is_some(),
                "`{desfecho}` com imagem aprovada passou por exito"
            );
        }
    }

    #[test]
    fn numa_restauracao_o_veredito_da_imagem_de_origem_nao_reprova_a_operacao() {
        // O defeito que a E9 achou relendo `julgar_o_conjunto` procurando o
        // que a restauracao muda nela. A pasta e a imagem **de origem**: o
        // veredito dela e do backup que a criou, e nao diz nada sobre esta
        // operacao ter dado certo.
        //
        // O caso caro e o `sem veredito`: uma imagem trazida de outro
        // dispositivo, ou verificada por `arca verify` em vez de por B-9, nao
        // tem `arca-check.log` — e ate a E9 uma restauracao bem-sucedida a
        // partir dela saia relatada como falha.
        let concluida = Encontrado::Arquivo(Julgamento::Concluida);

        for (pasta, o_que) in [
            (
                Some(imagem("2026-08-22_Apps", Some(Veredito::Aprovada))),
                "aprovada",
            ),
            (
                Some(imagem("2026-08-22_Apps", Some(Veredito::Reprovada))),
                "reprovada",
            ),
            (Some(imagem("2026-08-22_Apps", None)), "sem veredito"),
            (None, "sem pasta"),
        ] {
            assert!(
                julgar_o_conjunto(&concluida, pasta.as_ref(), Operacao::Restauracao).is_none(),
                "uma restauracao concluida com a imagem de origem {o_que} tem de passar"
            );
        }

        // E o desfecho continua mandando: a restauracao nao ganhou passe
        // livre, ela perdeu o segundo juiz — que era de outra pergunta.
        let origem = imagem("2026-08-22_Apps", Some(Veredito::Aprovada));
        assert!(
            julgar_o_conjunto(
                &Encontrado::Arquivo(Julgamento::Falhou),
                Some(&origem),
                Operacao::Restauracao
            )
            .is_some(),
            "`ARCA_RESTORE=FALHOU` tem de reprovar"
        );
        assert!(
            julgar_o_conjunto(&Encontrado::SemArquivo, None, Operacao::Restauracao).is_some(),
            "ausencia de desfecho e falha, nunca silencio (C-12)"
        );
    }

    #[test]
    fn numa_sondagem_a_falta_de_pasta_nao_reprova_a_operacao() {
        // **A mutação que a falsificação pegou faltando.** Trocar a linha da
        // sondagem em `o_veredito_fala_desta_operacao` por `true` passava por
        // toda a suíte — e o estrago é grande: **toda sondagem bem-sucedida
        // sairia com código de erro**, porque não há pasta de imagem para
        // julgar e o ramo `None` diz *"o que a receita disse ter gravado não
        // está lá"*.
        //
        // É a mesma confusão de sujeito que a E9 achou na restauração, na
        // terceira operação em que ela aparece: a sondagem não produz imagem
        // nenhuma, e exigir uma dela é julgar uma coisa pelo parecer de outra.
        let concluida = Encontrado::Arquivo(Julgamento::Concluida);

        assert!(
            julgar_o_conjunto(&concluida, None, Operacao::Sondagem).is_none(),
            "uma sondagem concluida saiu como falha por nao haver pasta de imagem"
        );

        // E o desfecho continua mandando, como em toda operação.
        for desfecho in [
            Encontrado::Arquivo(Julgamento::Falhou),
            Encontrado::Arquivo(Julgamento::Truncado),
            Encontrado::SemArquivo,
        ] {
            assert!(
                julgar_o_conjunto(&desfecho, None, Operacao::Sondagem).is_some(),
                "`{desfecho}` numa sondagem tem de reprovar"
            );
        }
    }

    #[test]
    fn a_pergunta_certa_nao_e_se_a_operacao_mexe_numa_imagem() {
        // A tabela inteira num lugar só, e ela existe porque a formulação
        // errada é **plausível**: "as que produzem imagem" deixaria a
        // verificação de fora, e ela é justamente uma das que devem entrar — o
        // `arca-check.log` que ela lê é o `ocs-chkimg` **daquela** execução.
        assert!(o_veredito_fala_desta_operacao(Operacao::Backup));
        assert!(o_veredito_fala_desta_operacao(Operacao::Verificacao));
        assert!(!o_veredito_fala_desta_operacao(Operacao::Restauracao));
        assert!(!o_veredito_fala_desta_operacao(Operacao::Sondagem));
    }

    // ────────── a limpeza (WPC-677) ──────────

    /// A sondagem do `CARR`, com a sobra no disco inteiro, como a lista de
    /// depois de um `wipefs` que nao a tirou.
    const COM_SOBRA_NO_CARR: &str = include_str!(
        "../../recursos/capturas/blkdev-list-da-sondagem-2026-12-07-disco-com-zfs-member.txt"
    );

    fn estado_da_limpeza() -> Estado {
        Estado {
            operacao: operacao_de_exemplo(Operacao::Limpeza),
            computador: placa_do_wpc(),
            ..estado(Situacao::Armado)
        }
    }

    /// A tela da colheita de uma limpeza, com o desfecho e a lista nova dados.
    fn colher_a_limpeza(desfecho: Encontrado, lista: Option<&str>) -> String {
        let discos = lista.map(crate::blkdev::ler);
        let estado = estado_da_limpeza();
        let desarme = desarme();
        montar(&Colheita {
            estado: &estado,
            desfecho: &desfecho,
            pasta: None,
            sondagem: discos.as_deref(),
            desarme: &desarme,
            ordem: Some(&OrdemDevolvida::JaEstavaNaFrente),
            encerramento: &Encerramento::Encerrado,
            pastas: &[],
            donos: None,
            livre_bytes: 176_000_000_000,
        })
    }

    #[test]
    fn a_limpeza_que_tirou_a_sobra_diz_que_saiu_e_manda_o_backup() {
        // O criterio da WPC-677: o `arca resultado` julga pela sondagem que a
        // propria receita gravou, e o passo seguinte e o backup que a sobra
        // impedia, sem `arca sondar` no meio.
        let limpa = COM_SOBRA_NO_CARR.replace("zfs_member", "          ");
        let saida = colher_a_limpeza(Encontrado::Arquivo(Julgamento::Concluida), Some(&limpa));

        assert!(saida.starts_with("Limpeza\n"), "{saida}");
        assert!(saida.contains("  Sobra: saiu\n"), "{saida}");
        assert!(
            saida.contains("Proximo passo:  arca backup <nome>"),
            "{saida}"
        );
        assert!(!saida.contains("arca sondar"), "{saida}");
    }

    #[test]
    fn a_limpeza_que_nao_tirou_a_sobra_diz_que_nao_saiu() {
        // O `wipefs` saiu com zero, e a lista nova ainda mostra a sobra: o
        // desfecho e `concluida`, e a limpeza nao deu certo. Os dois sinais
        // aparecem, como o desfecho e o veredito do backup (S-5).
        let saida = colher_a_limpeza(
            Encontrado::Arquivo(Julgamento::Concluida),
            Some(COM_SOBRA_NO_CARR),
        );

        assert!(
            saida.contains("  Sobra: nao saiu · o disco ainda tem zfs_member\n"),
            "{saida}"
        );
        assert!(saida.contains("A sobra continua no disco"), "{saida}");
        assert!(saida.contains("arca-wipefs.log"), "{saida}");
        assert!(!saida.contains("Proximo passo"), "{saida}");
    }

    #[test]
    fn sem_o_disco_na_lista_nova_a_limpeza_nao_diz_que_saiu() {
        let saida = colher_a_limpeza(
            Encontrado::Arquivo(Julgamento::Concluida),
            Some("lsblk: unknown column: X\n"),
        );

        assert!(saida.contains("  Sobra: nao se sabe"), "{saida}");
        assert!(saida.contains("arca sondar"), "{saida}");
        assert!(!saida.contains("Proximo passo"), "{saida}");
    }

    #[test]
    fn o_wipefs_que_falhou_aponta_o_log_dele() {
        let saida = colher_a_limpeza(
            Encontrado::Arquivo(Julgamento::Falhou),
            Some(COM_SOBRA_NO_CARR),
        );

        assert!(saida.contains("O wipefs falhou"), "{saida}");
        assert!(
            saida.contains(&format!(
                "ARCA-LOGS\\limpeza-{}\\arca-wipefs.log",
                crate::duplos::PLACA_DO_WPC
            )),
            "{saida}"
        );
        assert!(saida.contains("  Sobra: nao saiu"), "{saida}");
    }

    #[test]
    fn a_limpeza_que_nao_rodou_nao_julga_a_lista_velha() {
        // Sem `arca-fim.txt`, a lista que esta la e a de antes, com a sobra.
        // Dizer "nao saiu" seria julgar uma limpeza que nao aconteceu.
        for desfecho in [
            Encontrado::SemArquivo,
            Encontrado::Arquivo(Julgamento::Truncado),
            Encontrado::Arquivo(Julgamento::OutroComputador(
                crate::desfecho::OsDoisComputadores {
                    onde_bootou: Some("CARR".to_string()),
                    quem_armou: "WPC".to_string(),
                    nao_se_leu: Vec::new(),
                },
            )),
        ] {
            let saida = colher_a_limpeza(desfecho, Some(COM_SOBRA_NO_CARR));
            assert!(!saida.contains("Sobra:"), "{saida}");
        }
    }

    #[test]
    fn o_codigo_de_saida_da_limpeza_segue_a_sobra_e_nao_so_o_desfecho() {
        let concluida = Encontrado::Arquivo(Julgamento::Concluida);
        let estado = estado_da_limpeza();
        let limpa = crate::blkdev::ler(&COM_SOBRA_NO_CARR.replace("zfs_member", "          "));
        let suja = crate::blkdev::ler(COM_SOBRA_NO_CARR);

        assert_eq!(julgar_o_conjunto(&concluida, None, Operacao::Limpeza), None);
        let julgar = |discos: Option<&[crate::blkdev::DiscoDaImagem]>| {
            depois_da_limpeza(&estado, &concluida, discos)
                .as_ref()
                .and_then(julgar_a_limpeza)
        };
        assert_eq!(julgar(Some(&limpa)), None);
        assert_eq!(
            julgar(Some(&suja)).as_deref(),
            Some("a sobra continua no disco")
        );
        assert!(julgar(None).is_some());
    }

    #[test]
    fn a_colheita_de_uma_sondagem_com_sobra_no_disco_avisa_e_nao_manda_seguir() {
        // WPC-673: a sondagem do `CARR`, de 07/12/2026, trazia `zfs_member` na
        // linha do disco inteiro, e esta tela dizia que o backup ja podia ser
        // feito. Ele parou pedindo Enter e saiu reprovado.
        let discos = crate::blkdev::ler(include_str!(
            "../../recursos/capturas/blkdev-list-da-sondagem-2026-12-07-disco-com-zfs-member.txt"
        ));
        let estado = Estado {
            operacao: OperacaoPedida::Sondagem,
            computador: placa_do_wpc(),
            ..estado(Situacao::Armado)
        };
        let desarme = desarme();
        let desfecho = Encontrado::Arquivo(Julgamento::Concluida);

        let saida = montar(&Colheita {
            estado: &estado,
            desfecho: &desfecho,
            pasta: None,
            sondagem: Some(&discos),
            desarme: &desarme,
            ordem: Some(&OrdemDevolvida::JaEstavaNaFrente),
            encerramento: &Encerramento::Encerrado,
            pastas: &[],
            donos: None,
            livre_bytes: 176_000_000_000,
        });

        assert!(
            saida.contains("Sobra de outro sistema no disco: nvme0n1 (zfs_member)"),
            "{saida}"
        );
        assert!(saida.contains("arca clean"), "{saida}");
        assert!(
            !saida.contains("Proximo passo"),
            "mandou fazer o backup que vai sair reprovado: {saida}"
        );
    }

    #[test]
    fn a_colheita_de_uma_sondagem_diz_os_discos_e_manda_seguir() {
        // O que a sondagem entrega não é um veredito sobre imagem: é o nome
        // que o **Linux** dá ao disco deste computador. Sem esta linha, quem
        // colhesse leria `ARCA_PROBE=OK` e não saberia o que fazer com aquilo.
        let discos = crate::blkdev::ler(concat!(
            "KNAME     NAME          SIZE TYPE FSTYPE MOUNTPOINT MODEL\n",
            "nvme0n1   nvme0n1     465.8G disk                   KINGSTON SNV3S500G\n",
        ));
        let estado = Estado {
            operacao: OperacaoPedida::Sondagem,
            computador: placa_do_wpc(),
            ..estado(Situacao::Armado)
        };
        let desarme = desarme();
        let desfecho = Encontrado::Arquivo(Julgamento::Concluida);

        let saida = montar(&Colheita {
            estado: &estado,
            desfecho: &desfecho,
            pasta: None,
            sondagem: Some(&discos),
            desarme: &desarme,
            ordem: Some(&OrdemDevolvida::JaEstavaNaFrente),
            encerramento: &Encerramento::Encerrado,
            pastas: &[],
            donos: None,
            livre_bytes: 176_000_000_000,
        });

        // O cabeçalho não inventa nome de imagem nenhum, e a ausência de
        // imagem não vira queixa nem nota.
        assert!(saida.starts_with("Sondagem\n"), "{saida}");
        assert!(!saida.contains("nao ha pasta"), "{saida}");
        assert!(!saida.contains("imagem nenhuma"), "{saida}");

        // O que ela viu, e o que fazer com isso.
        assert!(
            saida.contains("Discos vistos: nvme0n1 (KINGSTON SNV3S500G)"),
            "{saida}"
        );
        // Qual e o proximo comando. **Nao** onde o arquivo ficou nem por que
        // ele existe: desde a WPC-670 isso mora no `///` de
        // `conselho_da_sondagem`.
        assert!(
            saida.contains("Proximo passo:  arca backup <nome>"),
            "{saida}"
        );
        assert!(!saida.contains("blkdev.list"), "{saida}");
    }

    #[test]
    fn o_conselho_nao_explica_o_projeto() {
        // **A terceira tela deste projeto a perder a explicação, e as três
        // saíram pelo mesmo motivo.** As outras duas são do `arca prepare`: o
        // parágrafo que justificava o esquema de partição, e o que explicava
        // por que sondar.
        //
        // Quem acabou de colher um job quer saber **o que ficou onde** e **qual
        // é o próximo comando**. O oráculo do §4.5, o mecanismo do ciclo de
        // boot e o número da regra que foi respeitada são registro de projeto —
        // moram nos ADRs, e quem lê a tela não os pediu.
        let discos = crate::blkdev::ler(concat!(
            "KNAME     NAME          SIZE TYPE FSTYPE MOUNTPOINT MODEL\n",
            "nvme0n1   nvme0n1     465.8G disk                   KINGSTON SNV3S500G\n",
        ));
        let estado = Estado {
            operacao: OperacaoPedida::Sondagem,
            computador: placa_do_wpc(),
            ..estado(Situacao::Armado)
        };
        let desarme = desarme();
        let desfecho = Encontrado::Arquivo(Julgamento::Concluida);

        // A ordem **consertada**, que é o caso em que o conselho da ordem
        // aparece: o ciclo de boot tinha posto o `ARCA` na frente.
        let saida = montar(&Colheita {
            estado: &estado,
            desfecho: &desfecho,
            pasta: None,
            sondagem: Some(&discos),
            desarme: &desarme,
            ordem: Some(&OrdemDevolvida::Devolvida {
                estava_na_frente: "ARCA".to_string(),
            }),
            encerramento: &Encerramento::Encerrado,
            pastas: &[],
            donos: None,
            livre_bytes: 176_000_000_000,
        });

        for vazamento in [
            "§4.5",
            "ORACULO",
            "(C-13)",
            "ADR-",
            "boot unico nenhum",
            "ciclo de boot",
            // WPC-670: onde a lista ficou e o `--dry-run` sairam tambem.
            "blkdev.list",
            "--dry-run",
            "{",
        ] {
            assert!(
                !saida.contains(vazamento),
                "o conselho vazou `{vazamento}`, que e registro de projeto:\n{saida}"
            );
        }

        // E o que ele **tem** de dizer continua lá.
        assert!(saida.contains("arca backup"), "o proximo comando: {saida}");
        assert!(
            saida.contains("liga no Windows"),
            "o que muda para quem religa o computador: {saida}"
        );
    }

    #[test]
    fn uma_sondagem_que_falhou_aponta_o_arquivo_que_tem_a_mensagem() {
        // **A primeira tela de `FALHOU` deste projeto**, rodada em hardware em
        // 24/08/2026 com uma coluna inventada no `lsblk`. O conselho genérico
        // dizia *"o log da operação está em ARCA-LOGS\sondagem\"* — e ali há
        // **um** arquivo com **uma** linha, que é a resposta. Mandar procurar
        // na pasta seria esconder a resposta a um `cd` de distância.
        //
        // Nas outras três o log tem centenas de linhas de progresso, e "olhe a
        // pasta" é o melhor que se pode dizer. Por isso a sondagem tem conselho
        // próprio, e não uma frase que serve mal às quatro. Desde a WPC-670 o
        // conselho é só o arquivo: por que a mensagem sobreviveu (`2>&1`) e a
        // causa provável (as flags são reconstrução) moram no código.
        let estado = Estado {
            operacao: OperacaoPedida::Sondagem,
            computador: placa_do_wpc(),
            ..estado(Situacao::Armado)
        };
        let desarme = desarme();
        let desfecho = Encontrado::Arquivo(Julgamento::Falhou);

        let saida = montar(&Colheita {
            estado: &estado,
            desfecho: &desfecho,
            pasta: None,
            sondagem: Some(&[]),
            desarme: &desarme,
            ordem: Some(&OrdemDevolvida::JaEstavaNaFrente),
            encerramento: &Encerramento::Encerrado,
            pastas: &[],
            donos: None,
            livre_bytes: 176_000_000_000,
        });

        assert!(
            saida.contains(&format!(
                r"ARCA-LOGS\sondagem-{}\blkdev.list",
                crate::duplos::PLACA_DO_WPC
            )),
            "{saida}"
        );
        assert!(saida.contains("A sondagem falhou"), "{saida}");
        assert!(!saida.contains("2>&1"), "{saida}");
        assert!(!saida.contains("RECONSTRUCAO"), "{saida}");
        assert!(
            !saida.contains("O Clonezilla falhou"),
            "quem falhou foi a sondagem, e a tela tem de dizer isso: {saida}"
        );
    }

    #[test]
    fn uma_sondagem_que_concluiu_sem_lista_diz_que_as_duas_coisas_nao_cabem_juntas() {
        // O desfecho diz `OK` e não há `blkdev.list`: duas afirmações que não
        // cabem juntas, e quem lê precisa saber que a segunda vale. É o caso
        // que o `if` da receita torna raro — com o `lsblk` falhando o desfecho
        // diria `FALHOU` —, e este ramo cobre o que sobra dele.
        let estado = Estado {
            operacao: OperacaoPedida::Sondagem,
            computador: placa_do_wpc(),
            ..estado(Situacao::Armado)
        };
        let desarme = desarme();
        let desfecho = Encontrado::Arquivo(Julgamento::Concluida);

        let saida = montar(&Colheita {
            estado: &estado,
            desfecho: &desfecho,
            pasta: None,
            sondagem: None,
            desarme: &desarme,
            ordem: Some(&OrdemDevolvida::JaEstavaNaFrente),
            encerramento: &Encerramento::Encerrado,
            pastas: &[],
            donos: None,
            livre_bytes: 176_000_000_000,
        });

        assert!(saida.contains("Discos vistos: nenhum"), "{saida}");
        assert!(
            saida.contains("terminou sem lista de discos. Rode de novo:  arca sondar"),
            "a tela tem de dizer o que fazer: {saida}"
        );
        assert!(!saida.contains("Proximo passo"), "{saida}");
    }

    #[test]
    fn nao_ter_conseguido_lê_nao_encerra_o_job() {
        // A distincao que a revisao da E5 pagou caro. Um `arca-fim.txt`
        // ilegivel nao e veredito nenhum: o backup pode ter terminado bem, e o
        // que falhou foi olhar. Encerrar o job aqui perderia o selo que liga o
        // desfecho ao job, e a colheita nao poderia ser tentada de novo.
        assert!(!encerra_o_job(&Encontrado::NaoDeuParaLer {
            motivo: "acesso negado".to_string()
        }));

        // As duas que **sao** veredito, inclusive a ausencia de arquivo — que
        // e o C-12 na letra: o boot nao aconteceu, e isso e uma resposta.
        assert!(encerra_o_job(&Encontrado::SemArquivo));
        assert!(encerra_o_job(&Encontrado::Arquivo(Julgamento::Concluida)));
        assert!(encerra_o_job(&Encontrado::Arquivo(Julgamento::Falhou)));
        assert!(encerra_o_job(&Encontrado::Arquivo(Julgamento::Truncado)));
    }

    #[test]
    fn o_relatorio_sai_inteiro_mesmo_quando_o_job_nao_pode_ser_encerrado() {
        // Achado da revisao desta etapa. Gravar antes de imprimir e o certo —
        // uma linha `Job: encerrado` impressa antes da gravacao seria um `ok`
        // sobre uma acao que nao aconteceu (§11) —, mas gravar com `?` fazia o
        // relatorio inteiro se perder quando a escrita falhava. O ARCA teria
        // lido o desfecho do backup e o jogado fora.
        //
        // As duas propriedades cabem juntas: grava-se antes, e o que a
        // gravacao respondeu vai para a linha.
        let saida = colher_com(
            Encontrado::Arquivo(Julgamento::Concluida),
            Some(Veredito::Aprovada),
            Encerramento::NaoDeuParaEncerrar {
                motivo: "escrever em R:\\arca\\estado.json falhou: acesso negado".to_string(),
            },
        );

        // O relatorio inteiro continua la.
        assert!(saida.contains("Desfecho: concluida"), "{saida}");
        assert!(saida.contains("Verificacao: APROVADA"), "{saida}");
        assert!(saida.contains("Imagens em ARCAVAULT:"), "{saida}");

        // E a tela nao afirma o que nao houve.
        assert!(
            saida.contains("nao deu para registrar a colheita"),
            "{saida}"
        );
        assert!(saida.contains("acesso negado"), "{saida}");
        assert!(saida.contains("rode `arca resultado` de novo"), "{saida}");
        assert!(
            !saida.contains("encerrado"),
            "a tela disse `encerrado` sem ter encerrado:\n{saida}"
        );
    }

    #[test]
    fn a_falha_ao_encerrar_e_distinta_de_nao_haver_veredito() {
        // As duas deixam o job pendente, e pedem coisas diferentes: uma tem o
        // que consertar agora, a outra e o desenho funcionando.
        let por_acidente = colher_com(
            Encontrado::Arquivo(Julgamento::Concluida),
            Some(Veredito::Aprovada),
            Encerramento::NaoDeuParaEncerrar {
                motivo: "x".to_string(),
            },
        );
        let de_proposito = colher(
            Encontrado::NaoDeuParaLer {
                motivo: "acesso negado".to_string(),
            },
            Some(Veredito::Aprovada),
        );

        assert!(
            por_acidente.contains("nao deu para registrar a colheita"),
            "{por_acidente}"
        );
        assert!(
            de_proposito.contains("pode ter dado certo"),
            "{de_proposito}"
        );
        assert!(
            !de_proposito.contains("registrar a colheita"),
            "as duas saidas se confundiram:\n{de_proposito}"
        );
    }

    #[test]
    fn a_saida_diz_quando_o_job_continua_pendente() {
        // "Nao consegui olhar" nao vira "nao rodou" (ADR-0005): a tela diz que
        // a operacao pode ter dado certo, e o que fazer.
        let saida = colher(
            Encontrado::NaoDeuParaLer {
                motivo: "acesso negado".to_string(),
            },
            Some(Veredito::Aprovada),
        );

        assert!(
            saida.contains("Desfecho: nao deu para ler o resultado (acesso negado)"),
            "{saida}"
        );
        assert!(saida.contains("pode ter dado certo"), "{saida}");
        assert!(saida.contains("`arca resultado` de novo"), "{saida}");
        assert!(!saida.contains("nao rodou"), "{saida}");
    }

    #[test]
    fn sem_arca_fim_a_saida_diz_que_o_clonezilla_nao_rodou_e_o_boot_pelo_menu() {
        // C-12: ausencia de desfecho e falha, nunca silencio. O texto
        // aprovado na WPC-661 (06/12/2026) listava as tres causas; a WPC-670
        // (08/12/2026) deixou o veredito na linha do desfecho e, no conselho,
        // so o que fazer. O bloco inteiro e comparado, como antes: uma frase
        // reescrita aqui tem de voltar pelo issue.
        const TEXTO: &str = concat!(
            "\n  Rode o comando de novo. Se o computador tinha voltado direto ao Windows,\n",
            "  antes faca uma vez um boot pelo dispositivo, a mao: reinicie, aperte a\n",
            "  tecla do menu de boot (F8, F11 ou F12), escolha o dispositivo, espere o\n",
            "  menu do Clonezilla e desligue.\n",
        );
        let saida = colher(Encontrado::SemArquivo, None);

        assert!(
            saida.contains("Desfecho: o Clonezilla nao rodou\n"),
            "{saida}"
        );
        assert!(saida.contains(TEXTO), "{saida}");
        assert!(!saida.contains("(C-12)"), "{saida}");
        assert!(!saida.contains("arca-fim.txt"), "{saida}");
    }

    #[test]
    fn com_arca_fim_o_boot_pelo_menu_nao_aparece() {
        // O conselho do F8 so cabe quando nada rodou. Num desfecho lido, ele
        // mandaria a pessoa refazer um boot que funcionou.
        for desfecho in [
            Encontrado::Arquivo(Julgamento::Concluida),
            Encontrado::Arquivo(Julgamento::Falhou),
            Encontrado::Arquivo(Julgamento::Truncado),
        ] {
            let saida = colher(desfecho, Some(Veredito::Aprovada));
            assert!(!saida.contains("menu de boot"), "{saida}");
            assert!(!saida.contains("nao rodou"), "{saida}");
        }
    }

    #[test]
    fn o_backup_truncado_diz_que_a_pasta_ficou_incompleta() {
        let saida = colher(Encontrado::Arquivo(Julgamento::Truncado), None);
        assert!(saida.contains("Desfecho: interrompida no meio"), "{saida}");
        assert!(
            saida.contains("a pasta `2026-08-22_Apps` ficou incompleta"),
            "{saida}"
        );
        assert!(saida.contains("use outro nome"), "{saida}");
        assert!(
            !saida.contains("(B-10)") && !saida.contains("(L-2)"),
            "{saida}"
        );
    }

    #[test]
    fn a_verificacao_truncada_nao_chama_a_imagem_de_incompleta() {
        // Na verificacao a pasta e a imagem que ja existia: o desligamento no
        // meio do `ocs-chkimg` nao a estraga. Ate a WPC-670 a tela a chamava
        // de RESIDUO assim mesmo.
        let saida = colher_verificacao(Encontrado::Arquivo(Julgamento::Truncado), None);
        assert!(saida.contains("parou no meio"), "{saida}");
        assert!(!saida.contains("incompleta"), "{saida}");
    }

    #[test]
    fn a_listagem_e_a_mesma_do_list_e_nao_uma_segunda_versao() {
        // Duas versoes da mesma listagem divergem na primeira mudanca. O
        // `arca status` reusa `list::montar_no_diagnostico`; a colheita tambem.
        let pastas = vec![imagem("2026-08-22_Apps", Some(Veredito::Aprovada))];
        let saida = colher(
            Encontrado::Arquivo(Julgamento::Concluida),
            Some(Veredito::Aprovada),
        );

        assert!(
            saida.contains(
                list::montar_no_diagnostico(&pastas, None, 176_312_811_520)
                    .lines()
                    .next()
                    .unwrap()
            )
        );
    }

    #[test]
    fn toda_tela_mostra_as_imagens_de_dois_computadores_agrupadas() {
        // WPC-727, o caso de 13/12/2026: depois do backup no computador do
        // trabalho, o `arca resultado` deste mostrou a imagem de la na mesma
        // lista que as daqui, sem dizer de quem era cada uma.
        use crate::computador::Donos;
        use crate::duplos::{PLACA_DO_NOTE, PLACA_DO_WPC, computador_apresentado, da_placa};

        let donos = Donos::novo(
            Some(placa_do_wpc()),
            vec![
                computador_apresentado(PLACA_DO_WPC, "WPC"),
                computador_apresentado(PLACA_DO_NOTE, "NOTE-TRABALHO"),
            ],
        );
        let pastas = vec![
            da_placa(
                imagem("01_2026-12-12_Etapa1", Some(Veredito::Aprovada)),
                PLACA_DO_NOTE,
            ),
            da_placa(
                imagem("2026-08-22_Apps", Some(Veredito::Aprovada)),
                PLACA_DO_WPC,
            ),
        ];
        const AGRUPADA: &str = "Imagens em ARCAVAULT:\n\
             \n\
             WPC (este computador):\n\
             \x20 2026-08-22_Apps        22/08 · 36,2 GB · aprovada\n\
             \n\
             NOTE-TRABALHO:\n\
             \x20 01_2026-12-12_Etapa1   22/08 · 36,2 GB · aprovada\n\
             \n\
             164 GB livres\n";

        let armado = estado(Situacao::Armado);
        let colhido = estado(Situacao::Colhido);
        let desarme = desarme();
        let concluida = Encontrado::Arquivo(Julgamento::Concluida);
        let colheita = Colheita {
            estado: &armado,
            desfecho: &concluida,
            pasta: pastas.get(1),
            sondagem: None,
            desarme: &desarme,
            ordem: Some(&OrdemDevolvida::JaEstavaNaFrente),
            encerramento: &Encerramento::Encerrado,
            pastas: &pastas,
            donos: Some(&donos),
            livre_bytes: 176_312_811_520,
        };

        for (tela, saida) in [
            ("colheita", montar(&colheita)),
            ("colhido acima", montar_colhido_acima(&colheita)),
            (
                "sem job",
                montar_sem_job(&pastas, Some(&donos), 176_312_811_520, &ordem()),
            ),
            (
                "ja colhido",
                montar_ja_colhido(&colhido, &pastas, Some(&donos), 176_312_811_520, &ordem()),
            ),
            (
                "ensaio",
                montar_ensaio(
                    &Ensaiado::SemJob,
                    false,
                    &pastas,
                    Some(&donos),
                    176_312_811_520,
                ),
            ),
        ] {
            assert!(saida.contains(AGRUPADA), "{tela}:\n{saida}");
        }
    }

    #[test]
    fn sem_job_a_saida_diz_so_que_nao_ha_o_que_colher() {
        let pastas = vec![imagem("2026-08-22_Apps", Some(Veredito::Aprovada))];
        let saida = montar_sem_job(&pastas, None, 176_312_811_520, &ordem());

        assert!(saida.starts_with("Nao ha job a colher.\n"), "{saida}");
        assert!(saida.contains("Imagens em ARCAVAULT:"));
        // WPC-670: a explicacao do `estado.json` saiu, e nao ha desarme a
        // relatar.
        assert!(!saida.contains("estado.json"), "{saida}");
        assert!(!saida.contains("Desarmando"), "{saida}");
    }

    #[test]
    fn um_job_ja_colhido_nao_e_colhido_de_novo() {
        // O que fecha a contradicao da E5: depois de colhido, o job deixa de
        // ser pendente e o `arca status` para de mostra-lo como tal.
        let estado = estado(Situacao::Colhido);
        let pastas = vec![imagem("2026-08-22_Apps", Some(Veredito::Aprovada))];
        let saida = montar_ja_colhido(&estado, &pastas, None, 176_312_811_520, &ordem());

        assert!(
            saida.starts_with(
                "Nao ha job a colher: o ultimo (backup `2026-08-22_Apps`) ja foi colhido.\n"
            ),
            "{saida}"
        );
        // WPC-670: o selo e a hora do armar sairam.
        assert!(!saida.contains(DO_JOB), "{saida}");
        assert!(!saida.contains("informativo"), "{saida}");
    }

    // ──────── o job de outro computador colhido logo acima, da WPC-678 ────────

    /// O que o `arca resultado` imprime no `CARR` depois de a colheita de
    /// antes do comando ter colhido o job do `WPC`, ja encerrado.
    fn colhido_acima(
        estado: Estado,
        desfecho: Encontrado,
        sondagem: Option<&[crate::blkdev::DiscoDaImagem]>,
        ordem: OrdemDevolvida,
    ) -> (String, String) {
        let estado = Estado {
            situacao: Situacao::Colhido,
            ..estado
        };
        let pastas = vec![imagem("2026-08-22_Apps", Some(Veredito::Aprovada))];
        let desarme = desarme();
        let saida = montar_colhido_acima(&Colheita {
            estado: &estado,
            desfecho: &desfecho,
            pasta: pastas.first(),
            sondagem,
            desarme: &desarme,
            ordem: Some(&ordem),
            encerramento: &Encerramento::Encerrado,
            pastas: &pastas,
            donos: None,
            livre_bytes: 176_312_811_520,
        });
        (
            saida,
            list::montar_no_diagnostico(&pastas, None, 176_312_811_520),
        )
    }

    #[test]
    fn a_recusa_colhida_acima_diz_o_que_fazer_e_nao_que_nao_ha_job() {
        // O passo 6 da WPC-676: o WPC armou, o HD deu boot no CARR, e o
        // `arca resultado` no CARR dizia "Nao ha job a colher" logo abaixo de
        // "Havia um job do WPC sem colher", sem dizer o que fazer.
        let desfecho = desfecho_da_restauracao(&recusada_no_note());
        let (saida, listagem) = colhido_acima(restauracao_do_wpc(), desfecho, None, ordem());

        assert_eq!(
            saida,
            format!("{listagem}\n  Para fazer esta operacao, rode o comando de novo no WPC.\n")
        );
    }

    #[test]
    fn o_backup_aprovado_colhido_acima_sai_so_com_a_listagem() {
        // O desfecho ja saiu uma vez, na linha `Havia um job do WPC...`, e o
        // exito nao tem conselho, como no WPC.
        let (saida, listagem) = colhido_acima(
            estado(Situacao::Armado),
            Encontrado::Arquivo(Julgamento::Concluida),
            None,
            ordem(),
        );
        assert_eq!(saida, listagem);
    }

    #[test]
    fn a_ordem_consertada_neste_computador_vem_antes_da_listagem() {
        let (saida, listagem) = colhido_acima(
            estado(Situacao::Armado),
            Encontrado::Arquivo(Julgamento::Concluida),
            None,
            OrdemDevolvida::Devolvida {
                estava_na_frente: "ARCA · {f4057bd0}".to_string(),
            },
        );
        assert_eq!(
            saida,
            format!(
                "{}\n{listagem}",
                linha("Ordem de boot", "liga no Windows, com ou sem o dispositivo")
            )
        );
    }

    #[test]
    fn o_conselho_que_fala_deste_computador_nao_sai_no_outro() {
        // No WPC, a restauracao concluida diz "este Windows e o que voltou da
        // imagem", e a sondagem concluida manda o `arca backup`. No CARR, as
        // duas frases seriam falsas: o Windows e a sondagem sao do WPC.
        let restauracao = colhido_acima(
            restauracao_do_wpc(),
            Encontrado::Arquivo(Julgamento::Concluida),
            None,
            ordem(),
        );
        let discos = crate::blkdev::ler(concat!(
            "KNAME     NAME          SIZE TYPE FSTYPE MOUNTPOINT MODEL\n",
            "nvme0n1   nvme0n1     465.8G disk                   KINGSTON SNV3S500G\n",
        ));
        let sondagem = colhido_acima(
            Estado {
                operacao: OperacaoPedida::Sondagem,
                ..estado(Situacao::Armado)
            },
            Encontrado::Arquivo(Julgamento::Concluida),
            Some(&discos),
            ordem(),
        );
        let limpeza = colhido_acima(
            estado_da_limpeza(),
            Encontrado::Arquivo(Julgamento::Concluida),
            Some(&discos),
            ordem(),
        );

        for (saida, listagem) in [restauracao, sondagem, limpeza] {
            assert_eq!(saida, listagem);
        }
    }

    /// A tela do ensaio sobre o job de `estado(Situacao::Armado)`, e a
    /// listagem que tem de fechar a tela.
    fn ensaiar_com(
        desfecho: Encontrado,
        veredito: Option<Veredito>,
        ordem_a_corrigir: bool,
    ) -> (String, String) {
        let estado = estado(Situacao::Armado);
        let pastas = vec![imagem("2026-08-22_Apps", veredito)];
        let saida = montar_ensaio(
            &Ensaiado::PorColher {
                estado: &estado,
                desfecho,
                pasta: pastas.first(),
                sondagem: None,
            },
            ordem_a_corrigir,
            &pastas,
            None,
            176_312_811_520,
        );
        (
            saida,
            list::montar_no_diagnostico(&pastas, None, 176_312_811_520),
        )
    }

    #[test]
    fn o_ensaio_mostra_o_desfecho_e_diz_que_nada_foi_alterado() {
        // WPC-695: quem roda `arca resultado --dry-run` quer olhar sem mexer.
        // A tela mostra o que o job deixou e diz, no lugar do `Desarmando
        // dispositivo ... ok`, o que o comando de verdade faria.
        let (saida, listagem) = ensaiar_com(
            Encontrado::Arquivo(Julgamento::Concluida),
            Some(Veredito::Aprovada),
            false,
        );

        assert_eq!(
            saida,
            format!(
                "Backup 2026-08-22_Apps · 22/08 · 36,2 GB\n\
                 \x20 Desfecho: concluida\n\
                 \x20 Verificacao: APROVADA\n\
                 \n\
                 Ensaio: o job seria colhido e o dispositivo desarmado. Nada foi alterado.\n\
                 \n\
                 {listagem}"
            )
        );
        for linha in saida.lines() {
            assert!(linha.chars().count() <= 80, "linha longa: {linha:?}");
        }
    }

    #[test]
    fn o_ensaio_nao_diz_que_colheria_o_job_que_ficaria_pendente() {
        // O `arca-fim.txt` ilegivel deixa o job pendente no comando de
        // verdade, que so desarma. O ensaio diz o mesmo.
        let (saida, _) = ensaiar_com(
            Encontrado::NaoDeuParaLer {
                motivo: "acesso negado".to_string(),
            },
            None,
            false,
        );

        assert!(
            saida.contains("\nEnsaio: o dispositivo seria desarmado. Nada foi alterado.\n"),
            "{saida}"
        );
        assert!(!saida.contains("seria colhido"), "{saida}");
    }

    #[test]
    fn o_ensaio_diz_a_ordem_permanente_que_o_comando_de_verdade_corrigiria() {
        // C-13 com job, sem job e depois de colhido, como no comando de
        // verdade — e com a frase
        // que a colheita de antes do comando ja usa, e nao com a do conserto,
        // que seria um `ok` sobre uma acao que nao aconteceu.
        const A_CORRIGIR: &str = "Ordem de boot a corrigir: o ensaio nao a corrige.\n";
        let colhido = estado(Situacao::Colhido);
        let pastas = vec![imagem("2026-08-22_Apps", Some(Veredito::Aprovada))];
        let listagem = list::montar_no_diagnostico(&pastas, None, 176_312_811_520);

        let (por_colher, _) = ensaiar_com(
            Encontrado::Arquivo(Julgamento::Concluida),
            Some(Veredito::Aprovada),
            true,
        );
        assert!(
            por_colher.contains(&format!("Nada foi alterado.\n{A_CORRIGIR}\n{listagem}")),
            "{por_colher}"
        );

        assert_eq!(
            montar_ensaio(&Ensaiado::SemJob, true, &pastas, None, 176_312_811_520),
            format!("Nao ha job a colher.\n{A_CORRIGIR}\n{listagem}")
        );
        assert_eq!(
            montar_ensaio(
                &Ensaiado::JaColhido(&colhido),
                true,
                &pastas,
                None,
                176_312_811_520
            ),
            format!(
                "Nao ha job a colher: o ultimo (backup `2026-08-22_Apps`) ja foi colhido.\n\
                 {A_CORRIGIR}\n{listagem}"
            )
        );

        // Com ou sem o que corrigir, nenhuma das telas diz que o conserto ou o
        // desarme aconteceram.
        for saida in [
            ensaiar_com(
                Encontrado::Arquivo(Julgamento::Concluida),
                Some(Veredito::Aprovada),
                false,
            )
            .0,
            montar_ensaio(&Ensaiado::SemJob, false, &pastas, None, 176_312_811_520),
            montar_ensaio(
                &Ensaiado::JaColhido(&colhido),
                false,
                &pastas,
                None,
                176_312_811_520,
            ),
            por_colher,
        ] {
            assert!(!saida.contains("liga no Windows"), "{saida}");
            assert!(!saida.contains("Desarmando"), "{saida}");
        }
        assert_eq!(
            montar_ensaio(&Ensaiado::SemJob, false, &pastas, None, 176_312_811_520),
            format!("Nao ha job a colher.\n\n{listagem}")
        );
    }

    #[test]
    fn o_ensaio_nao_repete_o_job_de_outro_computador() {
        // A linha `Ha um job do WPC sem colher: ... O ensaio nao o colhe.` ja
        // saiu, logo acima. Abaixo dela vem so a listagem, como na tela de
        // quem colheu acima (WPC-678).
        let pastas = vec![imagem("2026-08-22_Apps", Some(Veredito::Aprovada))];
        let listagem = list::montar_no_diagnostico(&pastas, None, 176_312_811_520);

        assert_eq!(
            montar_ensaio(&Ensaiado::DeOutro, false, &pastas, None, 176_312_811_520),
            listagem
        );
    }
}
