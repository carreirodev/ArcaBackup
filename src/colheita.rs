//! O job que ficou sem colher noutro computador, e a ordem permanente que o dono
//! dele ainda deve devolver (WPC-668, ADR-0030, decisao 8).
//!
//! # O caso
//!
//! A receita de backup termina em `poweroff` (as outras tres voltam ao
//! Windows desde a WPC-671). O `WPC` faz o backup da noite e desliga, e de
//! manha o dispositivo vai para o `NOTE-TRABALHO` sem ninguem
//! ter rodado `arca resultado`. Ate aqui o job do `WPC` ficava armado, e o
//! proximo armar no `NOTE-TRABALHO` o sobrescrevia sem aviso.
//!
//! Agora todo comando, menos o `prepare`, faz duas coisas antes do que foi
//! pedido, e quem as chama e [`crate::app::executar`]:
//!
//! 1. **Colhe o job de outro computador**, e diz de quem era:
//!    `Havia um job do WPC sem colher: backup 2026-12-05_Completo — concluido.`
//!    Julga pelo selo, como o `arca resultado` (S-6), desarma o `grub.cfg` do
//!    dispositivo e marca o `estado.json` como colhido (ADR-0008). O job do
//!    proprio computador fica para o `arca resultado`, como sempre.
//! 2. **Devolve a ordem permanente deste computador, se ele a deve.** Devolver o
//!    `{bootmgr}` ao topo (C-13, ADR-0013) e escrever na NVRAM, e o
//!    `NOTE-TRABALHO` nao alcanca a do `WPC`. Quem colhe o job de outro anota a
//!    placa do dono em [`crate::dispositivo::ORDEM_A_DEVOLVER`]; o dono, no
//!    comando seguinte, devolve a ordem e tira a propria placa da lista.
//!
//! # Por que a lista, e nao o `estado.json` nem a ordem conferida sempre
//!
//! O `estado.json` e de um job so, e o `NOTE-TRABALHO` pode armar o dele por
//! cima antes de o `WPC` voltar: o aviso sumiria junto. Conferir a ordem em
//! todo comando, devendo ou nao, faria `arca status` e `arca list` escreverem
//! na NVRAM de todo computador, a cada vez. Com a lista, eles so escrevem na
//! do computador que deve a ordem, e uma vez. O ADR-0013 deixou o `status` so
//! lendo, e a lista limita a excecao ao computador que deve. Guardar no `C:`
//! do `WPC` nao serve: uma restauracao o troca.
//!
//! # Nada aqui impede o comando pedido
//!
//! Uma falha vira linha na tela, e o comando segue. O `arca desarmar` nao pode
//! ficar preso atras de uma colheita que nao deu certo (C-1), e o `arca status`
//! e justamente o que alguem roda para entender o que nao deu certo. Sem
//! dispositivo conectado nao ha linha nenhuma: quem recusa pela descoberta e o
//! comando pedido, na vez dele, com a mensagem de sempre.

use crate::app::Contexto;
use crate::comandos::resultado::{self, Encerramento};
use crate::computador::{self, NumeroDaPlaca};
use crate::desarme::Desarme;
use crate::desfecho::{Encontrado, Julgamento};
use crate::dispositivo::{self, Dispositivo};
use crate::erro::{Erro, Resultado};
use crate::estado::{self, Estado, Situacao};
use crate::imagens::{self, Especie, Pasta, Veredito};
use crate::ordem::{self, OrdemDevolvida};
use crate::portas::{Arquivos, Sistema};
use std::cell::RefCell;
use std::path::Path;

/// O job de outro computador que estava armado neste dispositivo.
#[derive(Debug)]
pub struct JobDeOutro {
    /// Como o dono se chama neste dispositivo, ou o numero da placa dele
    /// quando o dispositivo nao lhe conhece nome.
    pub de: String,
    pub estado: Estado,
    pub desfecho: Encontrado,

    /// A pasta da imagem, para S-5: um `concluido` com a imagem reprovada nao
    /// pode sair dito so como `concluido`.
    pub pasta: Option<Pasta>,

    /// O que aconteceu com o job. `None` no ensaio, que nao colhe.
    pub encerramento: Option<Encerramento>,

    /// O desarme que a colheita fez. `None` no ensaio, que nao desarma. O
    /// `arca resultado` precisa dele para a tela que diz o desarme
    /// (WPC-678): ele nao desarma de novo um job que ja foi colhido.
    pub desarme: Option<Desarme>,
}

/// O que se fez com a ordem permanente que este computador devia.
#[derive(Debug)]
pub enum OrdemDoDono {
    Devolvida(OrdemDevolvida),

    /// Este computador deve a ordem, e o ensaio nao escreve na NVRAM.
    Ensaio,
}

/// As duas coisas que acontecem antes do comando pedido. Cada uma pode ter
/// falhado sem que a outra falhe.
#[derive(Debug)]
pub struct AntesDoComando {
    pub job_de_outro: Resultado<Option<JobDeOutro>>,
    pub ordem: Resultado<Option<OrdemDoDono>>,
}

impl AntesDoComando {
    fn nada() -> AntesDoComando {
        AntesDoComando {
            job_de_outro: Ok(None),
            ordem: Ok(None),
        }
    }
}

/// Colhe o job de outro computador e devolve a ordem permanente deste, quando
/// cabe. Ver o cabecalho do modulo.
pub fn antes_do_comando(contexto: &Contexto) -> AntesDoComando {
    // Qualquer recusa da descoberta e do comando pedido: ele procura o
    // dispositivo logo em seguida, recusa com a mensagem de sempre, e a do
    // `arca backup` com nome invalido continua vindo antes dela (B-2). Dizer
    // aqui o que ele vai dizer daqui a pouco seria dizer duas vezes.
    let Ok(dispositivo) = dispositivo::encontrar(contexto.discos) else {
        return AntesDoComando::nada();
    };

    let este = Este::novo(contexto.sistema);
    let antes = AntesDoComando {
        job_de_outro: colher_o_job_de_outro(contexto, &dispositivo, &este),
        ordem: devolver_a_ordem_deste(contexto, &dispositivo, &este),
    };

    if let Err(erro) = &antes.job_de_outro {
        contexto.registro.aviso(format!(
            "nao deu para conferir o job de outro computador: {erro}"
        ));
    }
    if let Err(erro) = &antes.ordem {
        contexto.registro.aviso(format!(
            "nao deu para devolver a ordem deste computador: {erro}"
        ));
    }
    antes
}

/// Este computador, perguntado ao WMI so quando alguem precisa saber.
///
/// A pergunta custa um PowerShell, e quase todo comando termina sem faze-la:
/// sem job armado e sem ninguem devendo a ordem, nao ha o que comparar.
struct Este<'a> {
    sistema: &'a dyn Sistema,
    lido: RefCell<Option<Option<NumeroDaPlaca>>>,
}

impl<'a> Este<'a> {
    fn novo(sistema: &'a dyn Sistema) -> Este<'a> {
        Este {
            sistema,
            lido: RefCell::new(None),
        }
    }

    /// A placa deste computador, ou `None` quando ela nao informa numero
    /// unico.
    ///
    /// A placa sem numero nao e erro aqui, como nao e no `arca list`: um
    /// computador assim nunca e apresentado e nunca arma (WPC-665), entao todo
    /// job que ele encontra e de outro, e ele nunca deve ordem nenhuma. A falha
    /// do WMI, essa sim, sobe.
    fn placa(&self) -> Resultado<Option<NumeroDaPlaca>> {
        if let Some(lido) = self.lido.borrow().as_ref() {
            return Ok(lido.clone());
        }
        let placa = NumeroDaPlaca::novo(&self.sistema.computador()?.numero_da_placa).ok();
        *self.lido.borrow_mut() = Some(placa.clone());
        Ok(placa)
    }
}

fn colher_o_job_de_outro(
    contexto: &Contexto,
    dispositivo: &Dispositivo,
    este: &Este,
) -> Resultado<Option<JobDeOutro>> {
    let estado_do_job = match estado::ler(contexto.arquivos, &dispositivo.caminho_do_estado()?) {
        Ok(estado) => estado,
        Err(erro) if erro.e_arquivo_ausente() => return Ok(None),
        // "Nao consegui lê" nunca vira "nao ha job de outro": pode haver um, e
        // a linha da tela diz que nao deu para conferir (ADR-0005).
        Err(erro) => return Err(erro),
    };

    // Depois de colhido aqui, o job nao e colhido de novo em lugar nenhum: o
    // `estado.json` diz `colhido`, e e isso que se confere.
    if estado_do_job.situacao != Situacao::Armado {
        return Ok(None);
    }

    // O job deste computador fica para o `arca resultado`, como sempre. So o
    // dono devolve a ordem permanente, e e o `arca resultado` que faz as duas
    // coisas juntas.
    if este.placa()?.as_ref() == Some(&estado_do_job.computador) {
        return Ok(None);
    }

    let raiz_do_vault = dispositivo.raiz_do_vault()?;
    let de = nome_do_dono(contexto.arquivos, &raiz_do_vault, &estado_do_job.computador)?;

    // Pelo selo, e pela mesma leitura do `arca resultado` (S-6): a pasta e a
    // do job, e na sondagem e a do computador que armou, que o `estado.json`
    // traz.
    let desfecho = crate::desfecho::encontrar(
        contexto.arquivos,
        &raiz_do_vault,
        &estado_do_job.pasta_do_log(),
        &estado_do_job.selo,
        &estado_do_job.computador,
    );

    let pasta = match estado_do_job.operacao.imagem() {
        Some(nome) => imagens::enumerar(contexto.arquivos, &raiz_do_vault)?
            .into_iter()
            .find(|pasta| pasta.nome.eq_ignore_ascii_case(nome.como_texto())),
        None => None,
    };

    if contexto.dry_run {
        return Ok(Some(JobDeOutro {
            de,
            estado: estado_do_job,
            desfecho,
            pasta,
            encerramento: None,
            desarme: None,
        }));
    }

    // Desarmar o `grub.cfg` do dispositivo vem antes de tudo o que escreve.
    // Armado, ele levaria a receita do `WPC` a qualquer computador que bootasse
    // pelo dispositivo, inclusive este — e uma restauracao nomeia um disco pelo
    // nome que o Linux lhe da, que nao diz de qual computador ele e. O desarme
    // relê a ordem permanente deste computador para provar que nao a tocou
    // (C-5), e e so isso que se faz com ela aqui.
    let desarme = crate::desarme::executar(
        contexto.arquivos,
        contexto.firmware,
        &dispositivo.caminho_do_grub()?,
    )?;

    // A placa do dono vai para a lista **antes** de o job ser encerrado. Na
    // ordem inversa, uma gravacao que falhasse entre as duas deixaria o job
    // colhido e o `WPC` sem saber que deve a ordem; nesta, o pior e o job
    // continuar armado e ser colhido de novo no proximo comando.
    acrescentar_a_ordem_a_devolver(
        contexto.arquivos,
        &dispositivo.caminho_da_ordem_a_devolver()?,
        &estado_do_job.computador,
    )?;

    // Encerra nas mesmas condicoes do `arca resultado`: houve veredito sobre o
    // job, inclusive "o Clonezilla nao rodou". O `arca-fim.txt` ilegivel deixa
    // o job pendente, e o proximo comando tenta de novo.
    let encerramento = if resultado::encerra_o_job(&desfecho) {
        match estado::gravar(
            contexto.arquivos,
            &dispositivo.caminho_do_estado()?,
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
        "colhido o job de {de} ({}): {} · selo {} · desfecho: {desfecho:?} · desarme: {} bloco(s), boot unico {:?} · job {encerramento:?}",
        estado_do_job.computador,
        estado_do_job.descricao(),
        estado_do_job.selo,
        desarme.blocos_removidos,
        desarme.boot_unico,
    ));

    Ok(Some(JobDeOutro {
        de,
        estado: estado_do_job,
        desfecho,
        pasta,
        encerramento: Some(encerramento),
        desarme: Some(desarme),
    }))
}

/// O nome que o dono do job tem neste dispositivo.
///
/// Quem armou foi apresentado antes (WPC-665), entao o nome existe; sem ele,
/// sobra o numero da placa — ver [`computador::como_se_chama`].
fn nome_do_dono(
    arquivos: &dyn Arquivos,
    raiz_do_vault: &Path,
    placa: &NumeroDaPlaca,
) -> Resultado<String> {
    Ok(computador::como_se_chama(
        &computador::apresentados(arquivos, raiz_do_vault)?,
        placa,
    ))
}

fn devolver_a_ordem_deste(
    contexto: &Contexto,
    dispositivo: &Dispositivo,
    este: &Este,
) -> Resultado<Option<OrdemDoDono>> {
    let caminho = dispositivo.caminho_da_ordem_a_devolver()?;
    let devedores = match ler_a_ordem_a_devolver(contexto.arquivos, &caminho) {
        Ok(devedores) => devedores,
        Err(erro) if erro.e_arquivo_ausente() => return Ok(None),
        Err(erro) => return Err(erro),
    };

    // A lista vazia nao pergunta ao WMI: e o caso de quase todo comando.
    if devedores.is_empty() {
        return Ok(None);
    }
    let Some(placa) = este.placa()? else {
        return Ok(None);
    };
    if !devedores.contains(&placa) {
        return Ok(None);
    }

    if contexto.dry_run {
        return Ok(Some(OrdemDoDono::Ensaio));
    }

    // Antes do desarme do comando pedido, e isso nao repete o erro que o
    // ADR-0013 evitou no `arca resultado`: o desarme compara a ordem que ele
    // proprio leu antes e depois de escrever, e esta escrita ja terminou
    // quando ele comeca.
    let devolvida = ordem::devolver_o_windows(contexto.firmware)?;

    // A placa sai da lista so depois de a ordem voltar, conferida pela
    // releitura de C-3. Regravada, e nao apagada (B-10): a lista vazia e um
    // arquivo vazio.
    let restantes: Vec<NumeroDaPlaca> = devedores
        .into_iter()
        .filter(|devedor| *devedor != placa)
        .collect();
    gravar_a_ordem_a_devolver(contexto.arquivos, &caminho, &restantes)?;

    contexto.registro.info(format!(
        "ordem de boot devolvida pelo dono ({placa}): {devolvida:?}"
    ));
    Ok(Some(OrdemDoDono::Devolvida(devolvida)))
}

/// Os computadores que devem devolver a ordem permanente, um numero de placa por
/// linha.
///
/// So o ARCA escreve este arquivo, e o leitor recusa o que ele nao escreveria:
/// uma linha que nao e placa nao vira "ninguem deve", que deixaria o dono com
/// o computador bootando no dispositivo.
fn ler_a_ordem_a_devolver(
    arquivos: &dyn Arquivos,
    caminho: &Path,
) -> Resultado<Vec<NumeroDaPlaca>> {
    let texto = arquivos.ler_texto(caminho)?;
    texto
        .lines()
        .filter(|linha| !linha.trim().is_empty())
        .map(|linha| {
            NumeroDaPlaca::novo(linha.trim()).map_err(|recusa| Erro::OrdemADevolverIlegivel {
                caminho: caminho.to_path_buf(),
                motivo: format!("`{}`: {recusa}", linha.trim()),
            })
        })
        .collect()
}

fn gravar_a_ordem_a_devolver(
    arquivos: &dyn Arquivos,
    caminho: &Path,
    devedores: &[NumeroDaPlaca],
) -> Resultado<()> {
    let mut placas: Vec<&NumeroDaPlaca> = devedores.iter().collect();
    placas.sort();
    placas.dedup();

    if let Some(pasta) = caminho.parent() {
        arquivos.criar_diretorio(pasta)?;
    }
    arquivos.escrever_atomico(
        caminho,
        &placas
            .iter()
            .map(|placa| format!("{placa}\n"))
            .collect::<String>(),
    )
}

fn acrescentar_a_ordem_a_devolver(
    arquivos: &dyn Arquivos,
    caminho: &Path,
    dono: &NumeroDaPlaca,
) -> Resultado<()> {
    let mut devedores = match ler_a_ordem_a_devolver(arquivos, caminho) {
        Ok(devedores) => devedores,
        Err(erro) if erro.e_arquivo_ausente() => Vec::new(),
        Err(erro) => return Err(erro),
    };
    devedores.push(dono.clone());
    gravar_a_ordem_a_devolver(arquivos, caminho, &devedores)
}

/// Por que o job de outro computador, colhido aqui, nao deu certo: o desfecho
/// e o veredito juntos, como o `arca resultado` os julga (S-5). `None` quando
/// deu, quando nao houve job, e no ensaio, que nao colhe.
pub fn falha_do_job_de_outro(antes: &AntesDoComando) -> Option<String> {
    let Ok(Some(job)) = &antes.job_de_outro else {
        return None;
    };
    job.encerramento.as_ref()?;
    resultado::julgar_o_conjunto(
        &job.desfecho,
        job.pasta.as_ref(),
        job.estado.operacao.tipo(),
    )
    .map(|porque| format!("o job do {} colhido acima: {porque}", job.de))
}

/// O job de outro computador que a colheita acabou de encerrar, e o desarme
/// que ela fez. `None` quando nao houve, no ensaio, e quando o job continuou
/// pendente: ai o `estado.json` ainda diz `armado`, e o `arca resultado` o
/// colhe ele mesmo.
///
/// O `arca resultado` precisa saber disso porque, logo depois, encontra o
/// job ja colhido. Ate a WPC-678 ele dizia entao `Nao ha job a colher` logo
/// abaixo de `Havia um job do WPC sem colher`, e nao dizia o que fazer:
/// visto no passo 6 da WPC-676, em 08/12/2026, no `CARR`.
pub fn colhido_acima(antes: &AntesDoComando) -> Option<(&JobDeOutro, &Desarme)> {
    let Ok(Some(job)) = &antes.job_de_outro else {
        return None;
    };
    match (&job.encerramento, &job.desarme) {
        (Some(Encerramento::Encerrado), Some(desarme)) => Some((job, desarme)),
        _ => None,
    }
}

/// Se o ensaio achou um job de outro computador e o deixou sem colher. A
/// linha `Ha um job do WPC sem colher: ... O ensaio nao o colhe.` ja saiu.
///
/// O `arca resultado --dry-run` precisa saber disso pelo motivo de
/// [`colhido_acima`]: logo depois ele encontra esse mesmo job armado, e ate a
/// WPC-695 (10/12/2026) o colhia como se fosse deste computador, sem anotar a
/// placa do dono na lista — o dono ficava sem receber a ordem permanente de
/// volta.
pub fn deixado_pelo_ensaio(antes: &AntesDoComando) -> bool {
    matches!(&antes.job_de_outro, Ok(Some(job)) if job.encerramento.is_none())
}

/// Se a linha `Ordem de boot a corrigir: o ensaio nao a corrige.` ja saiu. O
/// `arca resultado --dry-run` le a mesma ordem logo abaixo, e nao a diz duas
/// vezes.
pub fn ordem_dita_pelo_ensaio(antes: &AntesDoComando) -> bool {
    matches!(&antes.ordem, Ok(Some(OrdemDoDono::Ensaio)))
}

/// A frase do ensaio sobre a ordem permanente que o comando de verdade
/// corrigiria. Uma so, aqui e no `arca resultado --dry-run`.
pub(crate) const A_ORDEM_NO_ENSAIO: &str = "Ordem de boot a corrigir: o ensaio nao a corrige.\n";

/// O que sai na tela antes do comando pedido. Vazio quando nao houve nada.
///
/// A ordem devolvida sai so na linha `Ordem de boot` do `arca resultado`. Ate
/// a WPC-670 uma frase antes dela contava que o ultimo job deste computador
/// tinha sido colhido noutro; desde 08/12/2026 a tela diz so o que muda para
/// quem religa, que e a mesma linha nos dois comandos.
pub fn montar(antes: &AntesDoComando) -> String {
    let mut saida = String::new();

    match &antes.job_de_outro {
        Ok(None) => {}
        Ok(Some(job)) => saida.push_str(&linha_do_job(job)),
        Err(erro) => saida.push_str(&format!(
            "Nao deu para conferir o job de outro computador: {erro}\n"
        )),
    }

    match &antes.ordem {
        // Sem conserto, nao ha o que dizer: uma linha sobre uma ordem que ja
        // estava certa sairia em todo comando do dono, e nao muda nada para
        // quem a le. `linha_da_ordem` devolve vazio nesse caso.
        Ok(None) => {}
        Ok(Some(OrdemDoDono::Devolvida(devolvida))) => {
            saida.push_str(&resultado::linha_da_ordem(devolvida));
        }
        Ok(Some(OrdemDoDono::Ensaio)) => {
            saida.push_str(A_ORDEM_NO_ENSAIO);
        }
        Err(erro) => saida.push_str(&format!("Nao deu para corrigir a ordem de boot: {erro}\n")),
    }

    if !saida.is_empty() {
        saida.push('\n');
    }
    saida
}

/// `Havia um job do WPC sem colher: backup 2026-12-05_Completo — concluido.`
///
/// O texto foi aprovado na WPC-657, com o desfecho no fim. Ele muda de forma
/// so onde dizer `Havia` seria mentira: o ensaio, que nao colhe, e o job que
/// continuou pendente.
fn linha_do_job(job: &JobDeOutro) -> String {
    let operacao = match job.estado.operacao.imagem() {
        Some(nome) => format!("{} {nome}", job.estado.operacao.tipo().nome()),
        None => job.estado.operacao.tipo().nome().to_string(),
    };
    let resumo = resumo(job);
    let de = &job.de;

    match &job.encerramento {
        None => {
            format!("Ha um job do {de} sem colher: {operacao} — {resumo}. O ensaio nao o colhe.\n")
        }
        Some(Encerramento::Encerrado) => {
            format!("Havia um job do {de} sem colher: {operacao} — {resumo}.\n")
        }
        Some(Encerramento::ContinuaPendente) => format!(
            "Ha um job do {de} sem colher: {operacao} — {resumo}. O proximo comando tenta de novo.\n"
        ),
        Some(Encerramento::NaoDeuParaEncerrar { motivo }) => format!(
            "Havia um job do {de} sem colher: {operacao} — {resumo}. Nao deu para registrar a colheita ({motivo}); o proximo comando tenta de novo.\n"
        ),
    }
}

/// O desfecho em poucas palavras, e o veredito quando ele desmente o
/// `concluido` (S-5).
///
/// A linha vem antes do que o usuario pediu, e diz o bastante para ele saber
/// se precisa ir olhar. Ate a WPC-670 o `falhou` levava o caminho do log e o
/// truncado dizia que a pasta era residuo; desde 08/12/2026 o resumo e so o
/// desfecho.
fn resumo(job: &JobDeOutro) -> String {
    match &job.desfecho {
        Encontrado::Arquivo(Julgamento::Concluida) => {
            format!("concluido{}", veredito_que_desmente(job))
        }
        Encontrado::Arquivo(Julgamento::Falhou) => "falhou".to_string(),
        Encontrado::Arquivo(Julgamento::Truncado) => "interrompido no meio".to_string(),
        Encontrado::Arquivo(Julgamento::JobFantasma { .. })
        | Encontrado::Arquivo(Julgamento::NaoPertenceAoArca(_)) => {
            "o resultado achado nao e deste job".to_string()
        }
        // S-7: a frase inteira da recusa, porque e ela que diz onde o
        // dispositivo foi parar. O `CARR` que colhe o job do `WPC` lê aqui que
        // o boot foi nele mesmo, e que nada foi feito (WPC-675).
        desfecho @ Encontrado::Arquivo(Julgamento::OutroComputador(_)) => format!(
            "{desfecho}. {}",
            // Sem o ponto final: `linha_do_job` poe o dela.
            crate::desfecho::NADA_FOI_FEITO.trim_end_matches('.')
        ),
        Encontrado::SemArquivo => "o Clonezilla nao rodou".to_string(),
        Encontrado::NaoDeuParaLer { motivo } => {
            format!("nao deu para ler o resultado ({motivo})")
        }
    }
}

/// O que acompanha o `concluido` quando a imagem nao confirma o desfecho.
///
/// So no backup e na verificacao, pelo motivo de
/// `resultado::o_veredito_fala_desta_operacao`: na restauracao a pasta e a
/// imagem de origem, e o veredito dela nao fala desta operacao.
fn veredito_que_desmente(job: &JobDeOutro) -> String {
    use crate::receita::Operacao;
    if !matches!(
        job.estado.operacao.tipo(),
        Operacao::Backup | Operacao::Verificacao
    ) {
        return String::new();
    }
    match job.pasta.as_ref().map(|pasta| &pasta.especie) {
        Some(Especie::Imagem {
            veredito: Some(Veredito::Aprovada),
        }) => String::new(),
        Some(Especie::Imagem {
            veredito: Some(Veredito::Reprovada),
        }) => ", e a imagem foi REPROVADA".to_string(),
        Some(Especie::Imagem { veredito: None }) => ", e a imagem ficou sem veredito".to_string(),
        Some(Especie::Residuo) => ", e a pasta da imagem esta incompleta".to_string(),
        None => ", e a imagem nao esta no ARCAVAULT".to_string(),
    }
}

#[cfg(test)]
mod testes {
    //! O caso do WPC-668 com os duplos: um dispositivo, dois computadores.
    //!
    //! O `ARCAVAULT` e o `ARCABOOT` sao um [`ArquivosEmMemoria`] so, e cada
    //! computador tem o firmware e o Windows dele. O que o Clonezilla faz do
    //! outro lado do reinicio e escrito a mao, como o `arca-fim.txt` que ele
    //! deixa, e o firmware que poe o dispositivo na frente da ordem e o
    //! [`FirmwareDeMentira`] modelado recebendo o `/addfirst` que o ciclo de
    //! boot produz (ADR-0009).
    use super::*;
    use crate::adaptadores::RelogioDoSistema;
    use crate::cli::Cli;
    use crate::duplos::{
        ArquivosEmMemoria, ConsoleDeMentira, DiscosDeMentira, EntropiaDeMentira, FirmwareDeMentira,
        NOME_DO_WPC_NO_DISPOSITIVO, PLACA_DO_NOTE, PLACA_DO_WPC, ParticionadorDeMentira,
        RelogioParado, SistemaDeMentira,
    };
    use crate::portas::Firmware;
    use crate::registro::Registro;
    use clap::Parser;

    const NOME: &str = "2026-12-05_Completo";
    const SELO: &str = "a3f1c9e07b2d4856";
    const ESTADO: &str = r"R:\arca\estado.json";
    const GRUB: &str = r"R:\boot\grub\grub.cfg";
    const ORDEM: &str = r"R:\arca\ordem-a-devolver.txt";
    const GRUB_INERTE: &str = include_str!("../recursos/capturas/grub-inerte-arcaboot.cfg");
    const FIRMWARE_PT: &str = include_str!("../recursos/capturas/bcdedit-enum-firmware-pt.txt");

    /// A entrada `ARCA` da captura desta mesa.
    const ENTRADA_DO_ARCA: &str = "{f4057bd0-65a4-11f1-b0f1-aa4ed9bd2b34}";

    const BLKDEV: &str = concat!(
        "KNAME     NAME          SIZE TYPE FSTYPE   MOUNTPOINT                           MODEL\n",
        "nvme0n1   nvme0n1     465.8G disk                                               KINGSTON SNV3S500G\n",
    );

    /// Um computador: o firmware e o Windows dele, e o que ele digita.
    struct Computador {
        firmware: FirmwareDeMentira,
        sistema: SistemaDeMentira,
        console: ConsoleDeMentira,
    }

    impl Computador {
        /// O firmware da captura, com a entrada `ARCA` e o Windows sozinho na
        /// ordem permanente: um computador apresentado, como pede quem arma.
        ///
        /// So as entradas da captura, e sem o `{fwbootmgr}` dela: o modelo
        /// escreve o dele na frente, e com os dois a ordem lida seria a da
        /// captura, que nao muda quando o ciclo de boot a suja.
        fn com_a_entrada(sistema: SistemaDeMentira) -> Computador {
            let entradas = &FIRMWARE_PT[FIRMWARE_PT
                .find("\r\nGerenciador de Inicialização do Windows")
                .expect("a captura tem o bloco do {bootmgr} depois do {fwbootmgr}")..];
            Computador {
                firmware: FirmwareDeMentira::novo()
                    .respondendo("firmware", entradas)
                    .modelando_o_fwbootmgr(&["{bootmgr}"]),
                sistema,
                console: ConsoleDeMentira::mudo(),
            }
        }

        fn wpc() -> Computador {
            Computador::com_a_entrada(SistemaDeMentira::novo())
        }

        /// O WPC depois do ciclo de boot, com a entrada do dispositivo na
        /// frente da ordem e um `bcdedit` que recusa toda escrita.
        ///
        /// O desarme passa assim mesmo, porque o boot unico ja foi consumido
        /// pelo boot e ele confere pela releitura. Quem falha e a devolucao da
        /// ordem, que e o caso da WPC-699.
        fn wpc_que_nao_devolve_a_ordem() -> Computador {
            let mut wpc = Computador::wpc();
            wpc.firmware = std::mem::take(&mut wpc.firmware)
                .modelando_o_fwbootmgr(&[ENTRADA_DO_ARCA, "{bootmgr}"])
                .recusando_o_executar(Erro::FerramentaRecusou {
                    ferramenta: "bcdedit",
                    codigo: 1,
                    saida: "Acesso negado.".to_string(),
                });
            wpc
        }

        fn note() -> Computador {
            Computador::com_a_entrada(
                SistemaDeMentira::novo().no_computador(PLACA_DO_NOTE, "NOTE-TRABALHO"),
            )
        }

        fn digitando(mut self, linhas: &[&str]) -> Computador {
            self.console = ConsoleDeMentira::respondendo(linhas);
            self
        }

        /// O que o ciclo de boot pelo dispositivo faz com o firmware: consome
        /// o boot unico e poe a entrada do dispositivo na frente da ordem
        /// permanente (ADR-0009). Pelo `bcdedit` do duplo, que e o que ele
        /// modela.
        fn bootar_pelo_dispositivo(&self) {
            let _ = self
                .firmware
                .executar(&["/deletevalue", "{fwbootmgr}", "bootsequence"]);
            let _ = self.firmware.executar(&[
                "/set",
                "{fwbootmgr}",
                "displayorder",
                ENTRADA_DO_ARCA,
                "/addfirst",
            ]);
        }

        fn escreveu_na_ordem(&self) -> bool {
            self.firmware
                .executados()
                .iter()
                .any(|argumentos| argumentos.iter().any(|a| a == "displayorder"))
        }
    }

    /// O dispositivo, que vai de um computador para o outro.
    struct Mesa {
        arquivos: ArquivosEmMemoria,
        discos: DiscosDeMentira,
        relogio: RelogioParado,
        entropia: EntropiaDeMentira,
        particionador: ParticionadorDeMentira,
        registro: Registro,
    }

    impl Mesa {
        /// Os dois computadores apresentados, e uma imagem do `WPC` de onde o
        /// oraculo tira o nome do disco.
        fn nova() -> Mesa {
            Mesa {
                arquivos: ArquivosEmMemoria::novo()
                    .com(NOME_DO_WPC_NO_DISPOSITIVO, "WPC\n")
                    .com(
                        format!(r"E:\ARCA-LOGS\sondagem-{PLACA_DO_NOTE}\computador.txt"),
                        "NOTE-TRABALHO\n",
                    )
                    .com(r"E:\2026-11-28_Apps\MD5SUMS", "abc")
                    .com(r"E:\2026-11-28_Apps\blkdev.list", BLKDEV)
                    .com(
                        r"E:\2026-11-28_Apps\Info-dmi.txt",
                        &crate::duplos::info_dmi(PLACA_DO_WPC),
                    )
                    .com(GRUB, GRUB_INERTE),
                discos: DiscosDeMentira::com_dispositivo(),
                relogio: RelogioParado::em("2026-12-05T22:10:00"),
                entropia: EntropiaDeMentira::com(&[0xa3, 0xf1, 0xc9, 0xe0, 0x7b, 0x2d, 0x48, 0x56]),
                particionador: ParticionadorDeMentira::desta_mesa(),
                registro: Registro::em(
                    std::env::temp_dir().join(format!(
                        "arca-colheita-{}-{:?}",
                        std::process::id(),
                        std::thread::current().id()
                    )),
                    Box::new(RelogioDoSistema),
                ),
            }
        }

        fn em<'a>(&'a self, computador: &'a Computador, dry_run: bool) -> Contexto<'a> {
            Contexto {
                dry_run,
                registro: &self.registro,
                firmware: &computador.firmware,
                discos: &self.discos,
                arquivos: &self.arquivos,
                relogio: &self.relogio,
                sistema: &computador.sistema,
                entropia: &self.entropia,
                console: &computador.console,
                particionador: &self.particionador,
            }
        }

        fn escrever(&self, caminho: &str, conteudo: &str) {
            let caminho = Path::new(caminho);
            self.arquivos
                .criar_diretorio(caminho.parent().unwrap())
                .unwrap();
            self.arquivos.escrever_atomico(caminho, conteudo).unwrap();
        }

        /// O que o Clonezilla deixa no `ARCAVAULT` depois de um backup bom.
        fn o_clonezilla_gravou_o_backup(&self, veredito: &str) {
            self.escrever(&format!(r"E:\{NOME}\MD5SUMS"), "abc");
            self.escrever(
                &format!(r"E:\{NOME}\arca-check.log"),
                &format!("ARCA_VEREDITO={veredito}\n"),
            );
            self.escrever(
                &format!(r"E:\ARCA-LOGS\backup-{NOME}\arca-fim.txt"),
                &format!("ARCA_SELO={SELO}\nARCA_BACKUP=OK\nARCA_FIM\n"),
            );
        }

        fn estado(&self) -> Estado {
            estado::ler(&self.arquivos, Path::new(ESTADO)).expect("estado legivel")
        }

        fn devedores(&self) -> String {
            self.arquivos.conteudo_de(ORDEM).unwrap_or_default()
        }
    }

    impl Drop for Mesa {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(self.registro.caminho().parent().unwrap());
        }
    }

    /// O ensaio vem da linha de comando, como no `main`.
    fn rodar(mesa: &Mesa, computador: &Computador, argumentos: &[&str]) -> Resultado<()> {
        let cli = Cli::parse_from(argumentos);
        crate::app::executar(&cli, &mesa.em(computador, cli.dry_run))
    }

    /// O passo 1: o backup da noite no `WPC`, pelo comando de verdade, e o que
    /// acontece do outro lado do reinicio.
    fn o_wpc_fez_o_backup_da_noite(mesa: &Mesa, wpc: &Computador) {
        rodar(mesa, wpc, &["arca", "backup", NOME]).expect("o WPC arma o backup");

        let estado = mesa.estado();
        assert_eq!(estado.computador.como_texto(), PLACA_DO_WPC);
        assert_eq!(estado.situacao, Situacao::Armado);
        assert!(
            mesa.arquivos
                .conteudo_de(GRUB)
                .unwrap()
                .contains("set default=\"arca-backup\""),
            "o backup nao armou o grub.cfg"
        );

        wpc.bootar_pelo_dispositivo();
        mesa.o_clonezilla_gravou_o_backup("APROVADA");
        assert_eq!(
            wpc.firmware.ordem_permanente().first().map(String::as_str),
            Some(ENTRADA_DO_ARCA),
            "o ciclo de boot devia ter sujado a ordem do WPC"
        );
    }

    #[test]
    fn os_tres_passos_do_caso_concreto() {
        let mesa = Mesa::nova();
        let wpc = Computador::wpc().digitando(&[NOME]);
        let note = Computador::note();

        // 1. O WPC arma, faz o backup e desliga.
        o_wpc_fez_o_backup_da_noite(&mesa, &wpc);

        // 2. De manha, o dispositivo no NOTE-TRABALHO. O primeiro comando colhe.
        let antes = antes_do_comando(&mesa.em(&note, false));
        let saida = montar(&antes);
        assert!(
            saida.starts_with(&format!(
                "Havia um job do WPC sem colher: backup {NOME} — concluido.\n"
            )),
            "{saida}"
        );

        let estado = mesa.estado();
        assert_eq!(
            estado.situacao,
            Situacao::Colhido,
            "o job nao foi encerrado"
        );
        assert_eq!(estado.selo.como_texto(), SELO);
        assert!(
            !mesa
                .arquivos
                .conteudo_de(GRUB)
                .unwrap()
                .contains("set default=\"arca-backup\""),
            "o grub.cfg continua armado com a receita do WPC"
        );
        assert_eq!(mesa.devedores(), format!("{PLACA_DO_WPC}\n"));

        // A ordem do NOTE-TRABALHO nao e tocada por causa do job do WPC.
        assert!(
            !note.escreveu_na_ordem(),
            "{:?}",
            note.firmware.executados()
        );
        assert_eq!(note.firmware.ordem_permanente(), vec!["{bootmgr}"]);

        // Colhido, o job nao e colhido de novo: nem no NOTE-TRABALHO...
        let de_novo = antes_do_comando(&mesa.em(&note, false));
        assert!(matches!(de_novo.job_de_outro, Ok(None)), "{de_novo:?}");
        assert_eq!(montar(&de_novo), "");

        // 3. De volta ao WPC: o comando seguinte devolve a ordem dele.
        let antes = antes_do_comando(&mesa.em(&wpc, false));
        // ...nem no WPC, que e o dono.
        assert!(matches!(antes.job_de_outro, Ok(None)), "{antes:?}");
        let saida = montar(&antes);
        assert!(saida.contains("Ordem de boot"), "{saida}");
        assert!(
            saida.contains("liga no Windows, com ou sem o dispositivo"),
            "{saida}"
        );
        assert_eq!(
            wpc.firmware.ordem_permanente().first().map(String::as_str),
            Some("{bootmgr}")
        );
        assert_eq!(
            mesa.devedores(),
            "",
            "o WPC continua na lista depois de devolver"
        );

        // E o comando seguinte a esse ja nao tem o que devolver.
        let depois = antes_do_comando(&mesa.em(&wpc, false));
        assert!(matches!(depois.ordem, Ok(None)), "{depois:?}");
    }

    #[test]
    fn o_job_do_wpc_recusado_no_note_e_colhido_la_e_diz_onde_bootou() {
        // O caso 1 da WPC-675 com o backup: o WPC arma, e quem da boot pelo
        // dispositivo e o NOTE-TRABALHO. A trava 2 de S-7 recusa la, e o
        // primeiro comando no NOTE colhe a recusa, dizendo onde foi o boot.
        let mesa = Mesa::nova();
        let wpc = Computador::wpc().digitando(&[NOME]);
        let note = Computador::note();

        rodar(&mesa, &wpc, &["arca", "backup", NOME]).expect("o WPC arma o backup");
        assert!(
            mesa.arquivos
                .conteudo_de(GRUB)
                .unwrap()
                .contains(&format!("if grep -qi {PLACA_DO_WPC} arca-placa.txt;")),
            "a receita armada no WPC nao compara com a placa dele"
        );

        // O que a receita deixa no NOTE: o selo, a recusa e o fim, e a placa
        // do NOTE como o `dmidecode` a escreve.
        mesa.escrever(
            &format!(r"E:\ARCA-LOGS\backup-{NOME}\arca-fim.txt"),
            &format!("ARCA_SELO={SELO}\nARCA_COMPUTADOR=OUTRO\nARCA_FIM\n"),
        );
        mesa.escrever(
            &format!(r"E:\ARCA-LOGS\backup-{NOME}\arca-placa.txt"),
            &format!("{}\n", PLACA_DO_NOTE.to_ascii_lowercase()),
        );

        let antes = antes_do_comando(&mesa.em(&note, false));
        assert_eq!(
            montar(&antes),
            format!(
                "Havia um job do WPC sem colher: backup {NOME} — recusada · o dispositivo deu boot em NOTE-TRABALHO, e este job foi armado em WPC. Nada foi feito em disco nenhum.\n\n"
            )
        );
        assert_eq!(mesa.estado().situacao, Situacao::Colhido);
        assert!(
            falha_do_job_de_outro(&antes).is_some(),
            "a recusa saiu como job que deu certo"
        );
    }

    #[test]
    fn o_wpc_devolve_a_ordem_mesmo_depois_de_o_note_armar_um_job_proprio() {
        // O aviso nao pode morar so no `estado.json`: o NOTE-TRABALHO armou
        // por cima antes de o WPC voltar, e o `estado.json` agora e dele.
        let mesa = Mesa::nova();
        let wpc = Computador::wpc().digitando(&[NOME]);
        let note = Computador::note();

        o_wpc_fez_o_backup_da_noite(&mesa, &wpc);
        antes_do_comando(&mesa.em(&note, false));

        let do_wpc = mesa.estado();
        let disco = do_wpc
            .operacao
            .disco()
            .cloned()
            .expect("o backup nomeia o disco");
        let do_note = Estado {
            computador: NumeroDaPlaca::novo(PLACA_DO_NOTE).unwrap(),
            operacao: crate::receita::OperacaoPedida::Backup {
                nome: crate::nome::Nome::novo("2026-12-06_Trabalho").unwrap(),
                disco,
            },
            situacao: Situacao::Armado,
            ..do_wpc
        };
        estado::gravar(&mesa.arquivos, Path::new(ESTADO), &do_note).unwrap();

        let antes = antes_do_comando(&mesa.em(&wpc, false));

        assert!(
            matches!(antes.ordem, Ok(Some(OrdemDoDono::Devolvida(ref o))) if o.houve_conserto()),
            "{antes:?}"
        );
        assert_eq!(
            wpc.firmware.ordem_permanente().first().map(String::as_str),
            Some("{bootmgr}")
        );

        // E o job do NOTE-TRABALHO, que para o WPC e de outro computador, e
        // colhido aqui pelo mesmo caminho: a regra vale nos dois sentidos.
        let saida = montar(&antes);
        assert!(
            saida.starts_with(
                "Havia um job do NOTE-TRABALHO sem colher: backup 2026-12-06_Trabalho — "
            ),
            "{saida}"
        );
        assert_eq!(mesa.devedores(), format!("{PLACA_DO_NOTE}\n"));
    }

    #[test]
    fn o_job_do_proprio_computador_fica_para_o_arca_resultado() {
        let mesa = Mesa::nova();
        let wpc = Computador::wpc().digitando(&[NOME]);
        o_wpc_fez_o_backup_da_noite(&mesa, &wpc);

        let antes = antes_do_comando(&mesa.em(&wpc, false));

        assert!(matches!(antes.job_de_outro, Ok(None)), "{antes:?}");
        assert!(matches!(antes.ordem, Ok(None)), "{antes:?}");
        assert_eq!(mesa.estado().situacao, Situacao::Armado);
        assert_eq!(
            wpc.firmware.ordem_permanente().first().map(String::as_str),
            Some(ENTRADA_DO_ARCA),
            "a ordem e do `arca resultado`, e nao de quem vem antes dele"
        );
    }

    #[test]
    fn todo_comando_menos_o_prepare_colhe_antes() {
        for argumentos in [
            vec!["arca", "backup", "2026-12-06_Trabalho"],
            vec!["arca", "restore", "2026-11-28_Apps"],
            vec!["arca", "verify", "2026-11-28_Apps"],
            vec!["arca", "verify", "2026-11-28_Apps", "--completo"],
            vec!["arca", "sondar"],
            vec!["arca", "list"],
            vec!["arca", "status"],
            vec!["arca", "resultado"],
            vec!["arca", "desarmar"],
        ] {
            let mesa = Mesa::nova();
            let wpc = Computador::wpc().digitando(&[NOME]);
            let note = Computador::note();
            o_wpc_fez_o_backup_da_noite(&mesa, &wpc);

            // O comando pedido pode recusar por um motivo dele — o NOTE-TRABALHO
            // nao tem sondagem, e ninguem digita confirmacao —, e o que se
            // cobra aqui e o que aconteceu antes dele.
            let _ = rodar(&mesa, &note, &argumentos);

            assert_eq!(
                mesa.arquivos
                    .conteudo_de(ESTADO)
                    .map(|texto| Estado::de_json(&texto).unwrap().selo.to_string()),
                Some(SELO.to_string()),
                "{argumentos:?}: o job do WPC foi sobrescrito sem ser colhido"
            );
            assert_eq!(
                mesa.estado().situacao,
                Situacao::Colhido,
                "{argumentos:?} nao colheu o job do WPC"
            );
            assert_eq!(
                mesa.devedores(),
                format!("{PLACA_DO_WPC}\n"),
                "{argumentos:?}"
            );

            // A ordem do NOTE-TRABALHO sai do comando como entrou. O
            // `arca resultado` escreve nela assim mesmo — C-13 nao fala de job,
            // e ele poe o Windows na frente com ou sem job a colher (ADR-0013)
            // —, mas o Windows ja era o primeiro, e nada do job do WPC muda
            // isso.
            assert_eq!(
                note.firmware.ordem_permanente(),
                vec!["{bootmgr}"],
                "{argumentos:?} mexeu na ordem do NOTE-TRABALHO"
            );
            if argumentos[1] != "resultado" {
                assert!(
                    !note.escreveu_na_ordem(),
                    "{argumentos:?}: {:?}",
                    note.firmware.executados()
                );
            }
        }
    }

    #[test]
    fn os_tres_passos_pelos_comandos_de_verdade() {
        // O mesmo caso de `os_tres_passos_do_caso_concreto`, sem chamar a
        // colheita direto: `arca backup` no WPC, `arca list` no
        // NOTE-TRABALHO, `arca status` de volta no WPC.
        let mesa = Mesa::nova();
        let wpc = Computador::wpc().digitando(&[NOME]);
        let note = Computador::note();

        o_wpc_fez_o_backup_da_noite(&mesa, &wpc);
        rodar(&mesa, &note, &["arca", "list"]).expect("o list roda no NOTE-TRABALHO");
        assert_eq!(mesa.estado().situacao, Situacao::Colhido);

        rodar(&mesa, &wpc, &["arca", "status"]).expect("o status roda no WPC");

        assert_eq!(
            wpc.firmware.ordem_permanente(),
            vec!["{bootmgr}", ENTRADA_DO_ARCA],
            "o Windows voltou ao topo, e nada saiu da ordem"
        );
        assert_eq!(mesa.devedores(), "");
    }

    #[test]
    fn o_arca_resultado_no_note_sai_com_erro_se_o_job_do_wpc_falhou() {
        // S-5: quem chama o ARCA de um script nao pode lê um desfecho ruim
        // como exito. Antes da WPC-668 o `arca resultado` colhia esse job ele
        // mesmo e saia com erro; colhido antes dele, ele cai em "ja colhido",
        // e o codigo de saida tem de continuar dizendo a verdade.
        let mesa = Mesa::nova();
        let wpc = Computador::wpc().digitando(&[NOME]);
        let note = Computador::note();
        rodar(&mesa, &wpc, &["arca", "backup", NOME]).unwrap();
        mesa.escrever(
            &format!(r"E:\ARCA-LOGS\backup-{NOME}\arca-fim.txt"),
            &format!("ARCA_SELO={SELO}\nARCA_BACKUP=FALHOU\nARCA_FIM\n"),
        );

        match rodar(&mesa, &note, &["arca", "resultado"]) {
            Err(Erro::OperacaoNaoConcluida(porque)) => {
                assert!(porque.contains("o job do WPC"), "{porque}")
            }
            outro => panic!("esperava a falha do job do WPC, veio {outro:?}"),
        }
        assert_eq!(mesa.estado().situacao, Situacao::Colhido);
    }

    #[test]
    fn o_arca_resultado_que_nao_devolve_a_ordem_colhe_antes_de_dizer_o_erro() {
        // WPC-699 (10/12/2026): a devolucao da ordem subia como erro antes do
        // `print!`, e a tela mostrava so o `erro:`, sem o desfecho ja lido e
        // sem o desarme ja feito. A tela sai pelo `print!`, que o teste nao
        // lê; o `arca.log` diz que a colheita chegou ate ela, e a tela sem a
        // ordem e testada em `comandos::resultado`.
        let mesa = Mesa::nova();
        let wpc = Computador::wpc().digitando(&[NOME]);
        o_wpc_fez_o_backup_da_noite(&mesa, &wpc);

        match rodar(
            &mesa,
            &Computador::wpc_que_nao_devolve_a_ordem(),
            &["arca", "resultado"],
        ) {
            Err(Erro::OrdemNaoDevolvida { .. }) => {}
            outro => panic!("esperava a ordem que nao voltou, veio {outro:?}"),
        }

        // A ordem permanente nao e o job: o desfecho foi lido, e o job se
        // encerra como se a ordem tivesse voltado.
        assert_eq!(mesa.estado().situacao, Situacao::Colhido);
        assert!(
            !mesa
                .arquivos
                .conteudo_de(GRUB)
                .unwrap()
                .contains("set default=\"arca-backup\""),
            "o grub.cfg continua armado"
        );
        let log = std::fs::read_to_string(mesa.registro.caminho()).expect("arca.log legivel");
        assert!(log.contains("job Encerrado"), "{log}");
    }

    #[test]
    fn o_arca_resultado_no_note_fala_do_job_colhido_acima_e_nao_de_um_ja_colhido() {
        // WPC-678: a colheita de antes do comando colhe o job do WPC, e o
        // `arca resultado` caia em "ja colhido" e dizia "Nao ha job a colher"
        // logo abaixo de "Havia um job do WPC sem colher". A tela sai pelo
        // `print!`, que o teste nao lê; o `arca.log` diz por qual caminho o
        // comando passou, e a tela de cada caminho e testada em
        // `comandos::resultado`.
        let mesa = Mesa::nova();
        let wpc = Computador::wpc().digitando(&[NOME]);
        let note = Computador::note();
        rodar(&mesa, &wpc, &["arca", "backup", NOME]).unwrap();
        mesa.escrever(
            &format!(r"E:\ARCA-LOGS\backup-{NOME}\arca-fim.txt"),
            &format!("ARCA_SELO={SELO}\nARCA_COMPUTADOR=OUTRO\nARCA_FIM\n"),
        );
        mesa.escrever(
            &format!(r"E:\ARCA-LOGS\backup-{NOME}\arca-placa.txt"),
            &format!("{}\n", PLACA_DO_NOTE.to_ascii_lowercase()),
        );

        assert!(
            rodar(&mesa, &note, &["arca", "resultado"]).is_err(),
            "a recusa saiu com codigo zero (S-5)"
        );

        let log = std::fs::read_to_string(mesa.registro.caminho()).expect("arca.log legivel");
        assert!(log.contains("foi colhido acima"), "{log}");
        assert!(!log.contains("ja estava colhido"), "{log}");
    }

    #[test]
    fn os_outros_comandos_nao_herdam_a_falha_do_job_de_outro() {
        // O `arca list` foi chamado para listar. O desfecho ruim do job do WPC
        // esta dito na linha de cima, e nao decide o codigo de saida dele.
        let mesa = Mesa::nova();
        let wpc = Computador::wpc().digitando(&[NOME]);
        let note = Computador::note();
        rodar(&mesa, &wpc, &["arca", "backup", NOME]).unwrap();

        rodar(&mesa, &note, &["arca", "list"]).expect("o list nao herda a falha");
        assert_eq!(mesa.estado().situacao, Situacao::Colhido);
    }

    #[test]
    fn o_arca_resultado_no_note_sai_com_zero_se_o_job_do_wpc_deu_certo() {
        let mesa = Mesa::nova();
        let wpc = Computador::wpc().digitando(&[NOME]);
        let note = Computador::note();
        o_wpc_fez_o_backup_da_noite(&mesa, &wpc);

        rodar(&mesa, &note, &["arca", "resultado"]).expect("o job do WPC deu certo");
    }

    #[test]
    fn o_prepare_nao_colhe() {
        // Ele apaga o dispositivo, e colher o que vai ser apagado nao serve a
        // ninguem. Aqui ele recusa pelo disco, antes de qualquer coisa.
        let mesa = Mesa::nova();
        let wpc = Computador::wpc().digitando(&[NOME]);
        let note = Computador::note();
        o_wpc_fez_o_backup_da_noite(&mesa, &wpc);

        let _ = rodar(&mesa, &note, &["arca", "prepare", "--dispositivo", "9"]);

        assert_eq!(mesa.estado().situacao, Situacao::Armado);
        assert_eq!(mesa.devedores(), "");
    }

    #[test]
    fn o_ensaio_diz_e_nao_colhe() {
        let mesa = Mesa::nova();
        let wpc = Computador::wpc().digitando(&[NOME]);
        let note = Computador::note();
        o_wpc_fez_o_backup_da_noite(&mesa, &wpc);
        let grub_armado = mesa.arquivos.conteudo_de(GRUB);

        let saida = montar(&antes_do_comando(&mesa.em(&note, true)));

        assert_eq!(
            saida,
            format!(
                "Ha um job do WPC sem colher: backup {NOME} — concluido. O ensaio nao o colhe.\n\n"
            )
        );
        assert_eq!(mesa.estado().situacao, Situacao::Armado);
        assert_eq!(mesa.arquivos.conteudo_de(GRUB), grub_armado);
        assert_eq!(mesa.devedores(), "");
        assert!(note.firmware.executados().is_empty());
    }

    #[test]
    fn o_ensaio_do_arca_resultado_nao_colhe_o_job_deste_computador() {
        // WPC-695: ate 10/12/2026 o `arca resultado` nao consultava o
        // `--dry-run`. Quem o rodava para so olhar tinha o dispositivo
        // desarmado, a ordem permanente reescrita e o job encerrado de verdade.
        let mesa = Mesa::nova();
        let wpc = Computador::wpc().digitando(&[NOME]);
        o_wpc_fez_o_backup_da_noite(&mesa, &wpc);
        let grub_armado = mesa.arquivos.conteudo_de(GRUB);
        let estado_gravado = mesa.arquivos.conteudo_de(ESTADO);
        let mandados_ate_aqui = wpc.firmware.executados();

        rodar(&mesa, &wpc, &["arca", "resultado", "--dry-run"]).expect("o ensaio roda");

        assert_eq!(
            mesa.estado().situacao,
            Situacao::Armado,
            "o ensaio encerrou o job"
        );
        assert_eq!(
            mesa.arquivos.conteudo_de(ESTADO),
            estado_gravado,
            "o ensaio regravou o estado.json"
        );
        assert_eq!(mesa.devedores(), "");
        assert_eq!(
            mesa.arquivos.conteudo_de(GRUB),
            grub_armado,
            "o ensaio desarmou o dispositivo"
        );
        assert_eq!(
            wpc.firmware.executados(),
            mandados_ate_aqui,
            "o ensaio mandou o bcdedit fazer alguma coisa"
        );
        assert_eq!(
            wpc.firmware.ordem_permanente().first().map(String::as_str),
            Some(ENTRADA_DO_ARCA),
            "o ensaio devolveu a ordem de boot"
        );
    }

    #[test]
    fn o_ensaio_do_arca_resultado_nao_colhe_o_job_de_outro_computador() {
        // WPC-695, o agravante: a colheita de antes do comando dizia `O ensaio
        // nao o colhe`, e logo abaixo o `arca resultado` colhia esse mesmo job
        // como se fosse deste computador. A placa do dono nao entrava na
        // lista, e o WPC ficava sem receber a ordem permanente de volta.
        let mesa = Mesa::nova();
        let wpc = Computador::wpc().digitando(&[NOME]);
        let note = Computador::note();
        o_wpc_fez_o_backup_da_noite(&mesa, &wpc);
        let grub_armado = mesa.arquivos.conteudo_de(GRUB);
        let estado_gravado = mesa.arquivos.conteudo_de(ESTADO);

        rodar(&mesa, &note, &["arca", "resultado", "--dry-run"]).expect("o ensaio roda");

        assert_eq!(
            mesa.estado().situacao,
            Situacao::Armado,
            "o ensaio encerrou o job do WPC"
        );
        assert_eq!(
            mesa.arquivos.conteudo_de(ESTADO),
            estado_gravado,
            "o ensaio regravou o estado.json"
        );
        assert_eq!(
            mesa.arquivos.conteudo_de(GRUB),
            grub_armado,
            "o ensaio desarmou o dispositivo"
        );
        assert_eq!(mesa.devedores(), "");
        assert!(
            note.firmware.executados().is_empty(),
            "{:?}",
            note.firmware.executados()
        );

        // A tela sai pelo `print!`, que o teste nao lê; o `arca.log` diz por
        // qual caminho o comando passou, e a tela de cada um e testada em
        // `comandos::resultado`.
        let log = std::fs::read_to_string(mesa.registro.caminho()).expect("arca.log legivel");
        assert!(log.contains("o job e de outro computador"), "{log}");

        // E o comando de verdade, depois do ensaio, colhe como se o ensaio
        // nao tivesse acontecido: o dono entra na lista.
        rodar(&mesa, &note, &["arca", "resultado"]).expect("o job do WPC deu certo");
        assert_eq!(mesa.estado().situacao, Situacao::Colhido);
        assert_eq!(mesa.devedores(), format!("{PLACA_DO_WPC}\n"));
    }

    #[test]
    fn o_ensaio_do_arca_resultado_sai_com_zero_sobre_um_job_que_falhou() {
        // S-5 e do comando que colhe. O ensaio nao colheu nada: o desfecho
        // ruim esta dito na tela, e o job continua esperando o comando de
        // verdade, que sai com erro.
        let mesa = Mesa::nova();
        let wpc = Computador::wpc().digitando(&[NOME]);
        rodar(&mesa, &wpc, &["arca", "backup", NOME]).unwrap();
        mesa.escrever(
            &format!(r"E:\ARCA-LOGS\backup-{NOME}\arca-fim.txt"),
            &format!("ARCA_SELO={SELO}\nARCA_BACKUP=FALHOU\nARCA_FIM\n"),
        );

        rodar(&mesa, &wpc, &["arca", "resultado", "--dry-run"]).expect("o ensaio nao julga");
        assert_eq!(mesa.estado().situacao, Situacao::Armado);

        assert!(matches!(
            rodar(&mesa, &wpc, &["arca", "resultado"]),
            Err(Erro::OperacaoNaoConcluida(_))
        ));
        assert_eq!(mesa.estado().situacao, Situacao::Colhido);
    }

    #[test]
    fn o_ensaio_do_arca_resultado_nao_devolve_a_ordem_sem_job_nem_depois_de_colhido() {
        // Os dois caminhos que nao colhem tambem escreviam: C-13 poe o Windows
        // na frente com ou sem job (ADR-0013), e o ensaio so olha.
        let mesa = Mesa::nova();
        let wpc = Computador::wpc().digitando(&[NOME]);

        // Sem job: o dispositivo nunca armou, e a ordem esta suja.
        wpc.bootar_pelo_dispositivo();
        let mandados_ate_aqui = wpc.firmware.executados();
        rodar(&mesa, &wpc, &["arca", "resultado", "--dry-run"]).expect("o ensaio roda");
        assert_eq!(wpc.firmware.executados(), mandados_ate_aqui, "sem job");

        // Ja colhido: o comando de verdade colhe, e a ordem volta a sujar.
        o_wpc_fez_o_backup_da_noite(&mesa, &wpc);
        rodar(&mesa, &wpc, &["arca", "resultado"]).expect("o backup deu certo");
        assert_eq!(mesa.estado().situacao, Situacao::Colhido);
        wpc.bootar_pelo_dispositivo();
        let mandados_ate_aqui = wpc.firmware.executados();
        rodar(&mesa, &wpc, &["arca", "resultado", "--dry-run"]).expect("o ensaio roda");
        assert_eq!(wpc.firmware.executados(), mandados_ate_aqui, "ja colhido");
        assert_eq!(
            wpc.firmware.ordem_permanente().first().map(String::as_str),
            Some(ENTRADA_DO_ARCA)
        );
    }

    #[test]
    fn a_imagem_reprovada_nao_some_atras_do_concluido() {
        // S-5: o desfecho e o veredito sao independentes, e a linha curta nao
        // pode esconder o segundo.
        let mesa = Mesa::nova();
        let wpc = Computador::wpc().digitando(&[NOME]);
        let note = Computador::note();
        rodar(&mesa, &wpc, &["arca", "backup", NOME]).unwrap();
        mesa.o_clonezilla_gravou_o_backup("REPROVADA");

        let saida = montar(&antes_do_comando(&mesa.em(&note, false)));

        assert!(
            saida.starts_with(&format!(
                "Havia um job do WPC sem colher: backup {NOME} — concluido, e a imagem foi REPROVADA.\n"
            )),
            "{saida}"
        );
    }

    #[test]
    fn sem_desfecho_o_job_e_colhido_como_o_clonezilla_nao_rodou() {
        // C-12: nao achar `arca-fim.txt` e uma resposta, e o job se encerra
        // como no `arca resultado`.
        let mesa = Mesa::nova();
        let wpc = Computador::wpc().digitando(&[NOME]);
        let note = Computador::note();
        rodar(&mesa, &wpc, &["arca", "backup", NOME]).unwrap();

        let saida = montar(&antes_do_comando(&mesa.em(&note, false)));

        assert!(
            saida.starts_with(&format!(
                "Havia um job do WPC sem colher: backup {NOME} — o Clonezilla nao rodou.\n"
            )),
            "{saida}"
        );
        assert_eq!(mesa.estado().situacao, Situacao::Colhido);
    }

    #[test]
    fn um_estado_ilegivel_vira_linha_e_nao_impede_o_comando() {
        // "Nao consegui olhar" nao vira "nao ha job de outro" (ADR-0005), e
        // tambem nao prende o `arca desarmar` atras de si (C-1).
        let mesa = Mesa::nova();
        let note = Computador::note();
        mesa.escrever(ESTADO, "{ \"selo\": ");

        let antes = antes_do_comando(&mesa.em(&note, false));

        assert!(antes.job_de_outro.is_err(), "{antes:?}");
        assert!(
            montar(&antes).starts_with("Nao deu para conferir o job de outro computador: "),
            "{}",
            montar(&antes)
        );
        rodar(&mesa, &note, &["arca", "desarmar"]).expect("o desarmar roda assim mesmo");
    }

    #[test]
    fn sem_dispositivo_nao_ha_linha_e_a_recusa_e_do_comando() {
        let mut mesa = Mesa::nova();
        mesa.discos = DiscosDeMentira::default();
        let note = Computador::note();

        assert_eq!(montar(&antes_do_comando(&mesa.em(&note, false))), "");
        assert!(matches!(
            rodar(&mesa, &note, &["arca", "list"]),
            Err(Erro::DispositivoAusente)
        ));
    }

    #[test]
    fn sem_job_nem_divida_o_wmi_nao_e_consultado() {
        // A pergunta ao WMI custa um PowerShell, e o caso de quase todo
        // comando e nao ter o que perguntar.
        let mesa = Mesa::nova();
        let mut note = Computador::note();
        note.sistema.computador = Err(Erro::FerramentaRecusou {
            ferramenta: "powershell",
            codigo: 1,
            saida: "o WMI nao devia ter sido consultado".to_string(),
        });

        let antes = antes_do_comando(&mesa.em(&note, false));

        assert!(matches!(antes.job_de_outro, Ok(None)), "{antes:?}");
        assert!(matches!(antes.ordem, Ok(None)), "{antes:?}");
    }

    #[test]
    fn a_lista_de_quem_deve_a_ordem_recusa_o_que_o_arca_nao_escreve() {
        let mesa = Mesa::nova();
        mesa.escrever(ORDEM, "WPC\n");

        let antes = antes_do_comando(&mesa.em(&Computador::wpc(), false));

        assert!(
            matches!(antes.ordem, Err(Erro::OrdemADevolverIlegivel { .. })),
            "{antes:?}"
        );
    }
}
