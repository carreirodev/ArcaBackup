//! O que o Clonezilla deixou escrito, e a quem aquilo pertence (§5.5, C-11,
//! C-12, R-6).
//!
//! O `arca-fim.txt` e a unica coisa que atravessa o reinicio no sentido de
//! volta. Este modulo lê esse arquivo, o julga contra o selo do job pendente
//! e, na recusa de S-7, da nome aos dois computadores — e nada mais: quem
//! desarma, lê o veredito da imagem e imprime a §5.4 e a etapa E8.
//!
//! # A recusa sai daqui ja com os nomes
//!
//! [`julgar`] so lê o `arca-fim.txt`, e os nomes moram noutros dois arquivos.
//! Ate 10/12/2026 ele devolvia a recusa com os nomes vazios, e cada leitor do
//! desfecho tinha de nomea-los logo depois; a revisao da WPC-675 (08/12/2026)
//! apontou que um leitor que esquecesse mostraria a frase sem nomes. Agora o
//! julgamento sem nomes nao cabe em [`Encontrado`], e quem chega a tela passa
//! por [`encontrar`], que lê, julga e nomeia de uma vez (WPC-656).
//!
//! # Por selo, e nunca por data
//!
//! O Clonezilla lê o RTC — hora local do Windows — como se fosse UTC e roda
//! 3 h adiantado, de forma permanente (P-7). Uma trava construida sobre
//! comparacao de datas ja reprovou um backup perfeito neste projeto. Nada
//! aqui olha para data nenhuma, e `tests/s6_o_tempo_nao_decide.rs` cobra isso
//! a cada build.
//!
//! # Toda forma de nao ter dado certo vem antes de toda forma de ter dado
//!
//! A ordem do julgamento nao e estetica. E a mesma licao que a revisao da E3
//! impos ao leitor do `arca-check.log`: as duas marcas cabem no mesmo arquivo,
//! e ler a boa primeiro transforma uma falha em exito. Aqui vale igual — a
//! receita **acrescenta** ao `arca-fim.txt` com `>>`, e um arquivo que
//! recebesse duas passadas ficaria com as duas marcas.
//!
//! # A linha que o §5.5 nao tinha: `arca-fim.txt` sem selo nenhum
//!
//! O unico `arca-fim.txt` que existe neste dispositivo tem exatamente duas
//! linhas — `ARCA_RESTORE=OK` e `ARCA_FIM` — e **nenhum `ARCA_SELO=`**. E o
//! P-16 outra vez: ele veio do trabalho manual de validacao, e nao de receita
//! nenhuma. A tabela do §5.5 nao tinha linha para ele: tem "selo nao bate" e
//! tem "sem `ARCA_FIM`", e este arquivo nao e nem um nem outro.
//!
//! Dizer "o selo nao bate" seria mentira, porque nao ha selo a bater. Dai a
//! linha propria — e ela **vale codigo**, por duas razoes medidas:
//!
//! - **Aquele arquivo e inalcancavel hoje**, e isso e verdade: a E3 decidiu
//!   que a pasta do log leva a operacao no nome (`restauracao-<nome>`), e ele
//!   esta em `ARCA-LOGS\2026-08-21_WindowsCompleto\`. O ARCA de hoje nunca vai
//!   olhar para la.
//! - **Mas "sem selo" e alcancavel por outro caminho.** Toda receita comeca
//!   com `echo ARCA_SELO=... > arca-fim.txt`, e o `>` **trunca ao abrir**,
//!   antes de o `echo` rodar. Medido: um redirecionamento que abre e nao
//!   escreve deixa o arquivo em zero byte. Um desligamento nessa janela deixa
//!   exatamente um `arca-fim.txt` sem linha de selo — o caso que §4.3 diz que
//!   o selo cobre, com o selo sendo justamente o que foi cortado.
//!
//! Sem esta linha, esse arquivo cairia no ramo que o codigo tomasse por
//! descuido, e o ramo natural — comparar o selo achado com o esperado —
//! produziria a mensagem que este modulo existe para nao dar.

use crate::computador::{self, NumeroDaPlaca};
use crate::portas::Arquivos;
use crate::receita::{MARCA_DE_OUTRO_COMPUTADOR, MARCA_DO_FIM, MARCA_DO_SELO, Selo};
use std::fmt;
use std::path::Path;

/// A segunda linha do desfecho de uma recusa de S-7, que o `arca resultado`
/// mostra logo abaixo da primeira. Nasceu na WPC-675 dizendo tambem que "a
/// receita nao rodou"; a WPC-670, em 08/12/2026, a deixou so com o que tira o
/// medo de quem le: nenhum disco foi tocado.
pub const NADA_FOI_FEITO: &str = "Nada foi feito em disco nenhum.";

/// O que o `arca-fim.txt` diz, antes de ser julgado contra job nenhum.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Arquivo {
    /// O selo da primeira linha, quando ha um que se reconheca.
    pub selo: Option<Selo>,
    /// Quantas linhas comecam por `ARCA_SELO=`. Mais de uma e recusa.
    pub linhas_de_selo: usize,
    /// Se apareceu algum `ARCA_<algo>=FALHOU`.
    pub falhou: bool,
    /// Se apareceu algum `ARCA_<algo>=OK`.
    pub deu_certo: bool,
    /// Se a linha `ARCA_FIM` esta la.
    pub fim: bool,
    /// Se a trava 2 de S-7 escreveu que a receita deu boot noutro computador
    /// (WPC-675).
    pub outro_computador: bool,
}

/// Lê o `arca-fim.txt` sem julgar de quem ele e.
///
/// O selo sai da **primeira linha, e so dela**. A receita o escreve com `>`,
/// que trunca: num arquivo que a receita produziu ele nao pode estar em outro
/// lugar. Aceitar um selo achado no meio faria um arquivo com rastro de dois
/// jobs passar pelo segundo deles.
pub fn ler(texto: &str) -> Arquivo {
    let mut linhas = texto.lines().map(str::trim);

    let primeira = linhas.next().unwrap_or_default();
    let selo = primeira
        .strip_prefix(MARCA_DO_SELO)
        .and_then(|bruto| Selo::novo(bruto).ok());

    let mut arquivo = Arquivo {
        selo,
        linhas_de_selo: 0,
        falhou: false,
        deu_certo: false,
        fim: false,
        outro_computador: false,
    };

    for linha in texto.lines().map(str::trim) {
        if linha.starts_with(MARCA_DO_SELO) {
            arquivo.linhas_de_selo += 1;
        }
        if linha == MARCA_DO_FIM {
            arquivo.fim = true;
        }
        if linha == MARCA_DE_OUTRO_COMPUTADOR {
            arquivo.outro_computador = true;
        }
        // Por sufixo, e nao pelo marcador inteiro: o `ARCA_BACKUP` e o
        // `ARCA_RESTORE` sao os dois de hoje, e um terceiro amanha continuaria
        // a ser lido. O que decide e o desfecho, nao qual operacao o escreveu.
        if let Some(resto) = linha.strip_prefix("ARCA_") {
            match resto.split_once('=') {
                Some((_, "FALHOU")) => arquivo.falhou = true,
                Some((_, "OK")) => arquivo.deu_certo = true,
                _ => {}
            }
        }
    }

    arquivo
}

/// Por que um arquivo encontrado nao e desfecho de job nenhum do ARCA.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NaoEDesfecho {
    /// A primeira linha nao e `ARCA_SELO=` com dezesseis digitos.
    ///
    /// Um arquivo anterior ao mecanismo, escrito por outra coisa, ou cortado
    /// na janela entre o `>` truncar e o `echo` escrever.
    SemLinhaDeSelo,

    /// Mais de uma linha de selo. Duas receitas escreveram no mesmo arquivo
    /// sem que a segunda o truncasse — o que nao deveria acontecer, e por isso
    /// mesmo nao se adivinha qual das duas vale.
    SeloRepetido,

    /// Selo e `ARCA_FIM` no lugar, e nenhuma linha dizendo o que aconteceu.
    /// O `if/then/else` de R-5 sempre escreve uma; um arquivo sem ela nao veio
    /// de uma receita inteira.
    SemMarcadorDeDesfecho,
}

/// WPC-670, 08/12/2026: a tela diz so o que falta no arquivo; por que cada
/// falta acontece mora na documentacao de cada variante.
impl fmt::Display for NaoEDesfecho {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            NaoEDesfecho::SemLinhaDeSelo => write!(f, "sem selo"),
            NaoEDesfecho::SeloRepetido => write!(f, "com dois selos"),
            NaoEDesfecho::SemMarcadorDeDesfecho => write!(f, "sem dizer se deu certo"),
        }
    }
}

/// A tabela do §5.5, com um desfecho encontrado na mao.
///
/// `Nomes` e o que a recusa de S-7 carrega: `()` saindo de [`julgar`], que so
/// lê o `arca-fim.txt`, e [`OsDoisComputadores`] depois de [`encontrar`] os
/// achar. So o segundo cabe em [`Encontrado`], e por isso um leitor que
/// pulasse a nomeacao nao compila — ver o cabecalho do modulo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Julgamento<Nomes = OsDoisComputadores> {
    /// Selo bate, `ARCA_FIM` presente, desfecho `OK`.
    Concluida,

    /// Selo bate, desfecho `FALHOU`. O Clonezilla falhou e disse.
    Falhou,

    /// Selo bate, sem `ARCA_FIM`: desligamento no meio. A pasta e residuo.
    Truncado,

    /// Selo nao bate: o desfecho e de outro job (R-6).
    JobFantasma { encontrado: Selo },

    /// O arquivo existe e nao e desfecho de job nenhum. **Linha nova do
    /// §5.5**, aberta na etapa E5 — ver o cabecalho deste modulo.
    NaoPertenceAoArca(NaoEDesfecho),

    /// Selo bate, `ARCA_FIM` presente, e a trava 2 de S-7 recusou: o
    /// dispositivo deu boot noutro computador, e nada foi lido nem gravado
    /// (WPC-675). O job fica gasto: para rodar, arma-se de novo.
    OutroComputador(Nomes),
}

/// Os dois computadores de uma recusa de S-7, como a tela os chama: o nome no
/// dispositivo, ou o numero da placa quando o dispositivo nao lhe conhece nome.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OsDoisComputadores {
    /// Onde a receita deu boot, lido do `arca-placa.txt` que ela gravou.
    /// `None` quando o arquivo falta, nao traz numero de placa nenhum, ou nao
    /// se deixou lê — e neste ultimo caso o motivo esta em
    /// [`OsDoisComputadores::nao_se_leu`].
    pub onde_bootou: Option<String>,

    /// Quem armou o job, pelo `estado.json`.
    ///
    /// Sempre ha: o numero da placa esta no `estado.json`, e sem o nome sai
    /// ele. Ate 10/12/2026 era `Option`, porque o julgamento o deixava vazio
    /// para a nomeacao preencher, e a tela guardava um "noutro computador" que
    /// nenhum caminho de verdade alcancava.
    pub quem_armou: String,

    /// O que nao se deixou lê ao nomea-los, com o motivo de cada um.
    ///
    /// Vazio quando tudo se leu. A revisao da WPC-675 pegou a primeira versao
    /// transformando um `arca-placa.txt` ilegivel em "o arquivo nao diz", e o
    /// motivo sumia: "nao consegui olhar" virando "nao ha nada la", que e o
    /// que o ADR-0005 proibe.
    pub nao_se_leu: Vec<String>,
}

/// Julga o que se encontrou contra o selo do job pendente (C-11, R-6).
///
/// A ordem e "toda forma de nao ter dado certo antes de toda forma de ter
/// dado", e dentro dela "toda forma de nao ser deste job antes de qualquer
/// leitura do que ele diz". Julgar o conteudo antes da procedencia leria o
/// desfecho de outro job como se fosse deste.
pub fn julgar(arquivo: &Arquivo, esperado: &Selo) -> Julgamento<()> {
    // 1. De quem e este arquivo. Antes de tudo, porque o resto so faz sentido
    //    depois de ele ser deste job.
    if arquivo.linhas_de_selo > 1 {
        return Julgamento::NaoPertenceAoArca(NaoEDesfecho::SeloRepetido);
    }

    let Some(encontrado) = &arquivo.selo else {
        // E aqui que a linha nova ganha a vez. O ramo natural seria comparar
        // com o esperado e dizer "o selo nao bate" — e seria mentira: nao ha
        // selo a bater.
        return Julgamento::NaoPertenceAoArca(NaoEDesfecho::SemLinhaDeSelo);
    };

    if encontrado != esperado {
        return Julgamento::JobFantasma {
            encontrado: encontrado.clone(),
        };
    }

    // 2. O arquivo esta inteiro? Sem `ARCA_FIM` nao ha o que acreditar do que
    //    esta escrito nele: o desligamento pode ter cortado depois do `OK` que
    //    a conferencia nativa ainda iria desmentir.
    if !arquivo.fim {
        return Julgamento::Truncado;
    }

    // 3. So agora o que ele diz — e a falha antes do exito. A recusa de S-7
    //    vem primeiro: com ela a operacao nem comecou, e nada do que estiver
    //    escrito depois fala de uma execucao (WPC-675).
    if arquivo.outro_computador {
        return Julgamento::OutroComputador(());
    }
    if arquivo.falhou {
        return Julgamento::Falhou;
    }
    if arquivo.deu_certo {
        return Julgamento::Concluida;
    }

    Julgamento::NaoPertenceAoArca(NaoEDesfecho::SemMarcadorDeDesfecho)
}

impl Julgamento<()> {
    /// O mesmo julgamento, com os dois computadores da recusa nomeados.
    ///
    /// `nomear` so roda na recusa: e a unica linha da tela que fala dos dois
    /// computadores, e acha-los custa lê o nome de todos os apresentados.
    fn com_os_nomes(self, nomear: impl FnOnce() -> OsDoisComputadores) -> Julgamento {
        match self {
            Julgamento::Concluida => Julgamento::Concluida,
            Julgamento::Falhou => Julgamento::Falhou,
            Julgamento::Truncado => Julgamento::Truncado,
            Julgamento::JobFantasma { encontrado } => Julgamento::JobFantasma { encontrado },
            Julgamento::NaoPertenceAoArca(motivo) => Julgamento::NaoPertenceAoArca(motivo),
            Julgamento::OutroComputador(()) => Julgamento::OutroComputador(nomear()),
        }
    }
}

/// O que se encontrou no lugar do desfecho, incluindo nao haver nada.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Encontrado {
    /// Ha job pendente e ha arquivo: o julgamento vale.
    Arquivo(Julgamento),

    /// Ha job pendente e nao ha `arca-fim.txt`. **Nunca e silencio** (C-12):
    /// o Clonezilla nao rodou. A linha so resume; o que fazer fica no
    /// conselho do `arca resultado`, porque esta linha sai tambem no
    /// `arca status`, onde nao ha nada abaixo dela (WPC-661, 06/12/2026).
    SemArquivo,

    /// O arquivo esta la e nao se deixou lê.
    ///
    /// Distinta de [`Encontrado::SemArquivo`], e a distincao e o ponto: sem
    /// ela, um `arca-fim.txt` ilegivel sairia como "o boot nao aconteceu", e
    /// quem lesse concluiria que o backup nunca rodou — quando ele pode ter
    /// terminado bem. E o mesmo padrao que o ADR-0005 nomeou no firmware:
    /// **"nao consegui olhar" nunca vira "nao ha nada la"**.
    NaoDeuParaLer { motivo: String },
}

/// A linha `Desfecho` do `arca resultado` e do `arca status`.
///
/// WPC-670, 08/12/2026: a tela diz so o que aconteceu, e o que fazer fica no
/// conselho do `arca resultado`. Como o ARCA chegou a cada caso — o selo que
/// bate, o `ARCA_FIM` que falta, o `>` que trunca — mora nas variantes de
/// [`Julgamento`] e no cabecalho deste modulo. O job fantasma perdeu o selo
/// achado na mesma revisao: ele diz de que job o arquivo veio, e isso nao muda
/// o que a pessoa faz, que e rodar de novo.
impl fmt::Display for Encontrado {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Encontrado::Arquivo(Julgamento::Concluida) => write!(f, "concluida"),
            Encontrado::Arquivo(Julgamento::Falhou) => write!(f, "falhou"),
            Encontrado::Arquivo(Julgamento::Truncado) => write!(f, "interrompida no meio"),
            Encontrado::Arquivo(Julgamento::JobFantasma { .. }) => {
                write!(f, "o resultado achado e de outro job")
            }
            Encontrado::Arquivo(Julgamento::NaoPertenceAoArca(motivo)) => {
                write!(f, "o resultado achado nao e do ARCA ({motivo})")
            }
            Encontrado::Arquivo(Julgamento::OutroComputador(os_dois)) => {
                write!(f, "recusada · {os_dois}")
            }
            Encontrado::SemArquivo => write!(f, "o Clonezilla nao rodou"),
            Encontrado::NaoDeuParaLer { motivo } => {
                write!(f, "nao deu para ler o resultado ({motivo})")
            }
        }
    }
}

/// A primeira linha do desfecho recusado, depois do `recusada · `.
///
/// Sem o computador em que deu boot, a frase nao diz "outro computador" como
/// se soubesse qual. E o caso de um `dmidecode` que falhou, e ai pode ate ter
/// sido o mesmo computador — a trava recusa na duvida, e a tela nao a
/// desmente. Ate a WPC-670 a frase nomeava o `arca-placa.txt` de onde o nome
/// viria; desde 08/12/2026 diz so que nao se sabe.
impl fmt::Display for OsDoisComputadores {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let armou = format!("este job foi armado em {}", self.quem_armou);
        match &self.onde_bootou {
            Some(onde) => write!(f, "o dispositivo deu boot em {onde}, e {armou}")?,
            None => write!(
                f,
                "nao se sabe em que computador o dispositivo deu boot, e {armou}"
            )?,
        }
        if !self.nao_se_leu.is_empty() {
            write!(f, " · nao deu para ler {}", self.nao_se_leu.join("; "))?;
        }
        Ok(())
    }
}

/// O que ha no lugar do desfecho do job: lido, julgado pelo selo e, na recusa
/// de S-7, com os dois computadores nomeados (C-11, C-12, WPC-675).
///
/// E a leitura do `arca status`, do `arca resultado` e da colheita de antes do
/// comando, e o unico caminho de um `arca-fim.txt` ate a tela.
///
/// Recebe o selo, a pasta do log e quem armou, e nao o `Estado` inteiro: o
/// `armado_em` mora nele, e este modulo nao alcanca data nenhuma (S-6).
///
/// # Uma leitura so, e nao mais duas copias
///
/// Desde a E8 o `arca status` e o `arca resultado` tinham cada um a sua copia
/// desta leitura, de proposito: la e diagnostico, aqui e colheita, e o que se
/// compartilhava era o que decide, [`julgar`]. A WPC-675 pôs os nomes da
/// recusa no que a tela diz, e as duas copias passaram a ter de lembrar de
/// nomea-los; a terceira leitura, a da colheita de antes do comando
/// (WPC-668), ja usava a do `arca resultado`. As perguntas continuam
/// diferentes, e a diferenca mora em quem chama: o `arca status` nao olha job
/// colhido, e so quem colhe desarma e encerra o job. O que se lê no lugar do
/// desfecho e o mesmo nos tres, e desde 10/12/2026 sai daqui (WPC-656).
pub fn encontrar(
    arquivos: &dyn Arquivos,
    raiz_do_vault: &Path,
    pasta_do_log: &str,
    selo: &Selo,
    quem_armou: &NumeroDaPlaca,
) -> Encontrado {
    let onde = crate::estado::caminho_do_desfecho(raiz_do_vault, pasta_do_log);

    // "Nao ha desfecho" quer dizer que o boot nao aconteceu (C-12), e "nao
    // consegui lê" nao diz nada sobre o boot. Confundi-las faria um backup
    // bem-sucedido com o arquivo ilegivel sair como boot que nunca ocorreu — o
    // padrao que o ADR-0005 nomeou no firmware.
    //
    // `ler_texto_alheio` porque quem escreveu foi o `echo` de um bash do outro
    // lado do reinicio, e nao o ARCA: um byte solto nao pode fazer o desfecho
    // inteiro sumir.
    match arquivos.ler_texto_alheio(&onde) {
        Ok(texto) => {
            Encontrado::Arquivo(julgar(&ler(&texto), selo).com_os_nomes(|| {
                os_dois_da_recusa(arquivos, raiz_do_vault, pasta_do_log, quem_armou)
            }))
        }
        Err(erro) if erro.e_arquivo_ausente() => Encontrado::SemArquivo,
        Err(erro) => Encontrado::NaoDeuParaLer {
            motivo: erro.to_string(),
        },
    }
}

/// Nomeia os dois computadores de uma recusa de S-7 (WPC-675): onde a receita
/// deu boot, pelo [`crate::receita::ARCA_PLACA`] que ela gravou na pasta do
/// log, e quem armou, pelo `estado.json`.
///
/// Mora aqui, e nao em [`crate::computador`], desde 10/12/2026 (WPC-656): o
/// que ela produz e parte do desfecho, e o arquivo que ela lê fica na pasta do
/// log, ao lado do `arca-fim.txt`.
///
/// # O que nao se lê vai para a tela com o motivo, e nao para o vazio
///
/// Isto roda em toda leitura do desfecho, e uma colheita nao pode parar porque
/// um nome nao se deixou lê: o desfecho e o que importa, e ele ja esta
/// julgado. Mas o motivo tambem nao some (ADR-0005): ele vai para
/// [`OsDoisComputadores::nao_se_leu`], e a frase o diz.
///
/// - Um `computador.txt` ilegivel deixa os dois sem nome, e a tela sai com o
///   numero da placa, que e feio e e a identidade de verdade do computador.
/// - Um `arca-placa.txt` ilegivel deixa sem saber onde foi o boot. O que falta
///   ou nao traz numero sai sem motivo: e o que a receita deixou, e a frase
///   diz que nao se sabe.
fn os_dois_da_recusa(
    arquivos: &dyn Arquivos,
    raiz_do_vault: &Path,
    pasta_do_log: &str,
    quem_armou: &NumeroDaPlaca,
) -> OsDoisComputadores {
    let mut nao_se_leu = Vec::new();
    let apresentados = match computador::apresentados(arquivos, raiz_do_vault) {
        Ok(apresentados) => apresentados,
        Err(erro) => {
            nao_se_leu.push(format!("os nomes dos computadores ({erro})"));
            Vec::new()
        }
    };

    let arquivo = crate::estado::caminho_da_placa(raiz_do_vault, pasta_do_log);
    let lido = match arquivos.ler_texto_alheio(&arquivo) {
        Ok(texto) => Some(texto),
        Err(erro) if erro.e_arquivo_ausente() => None,
        Err(erro) => {
            // WPC-670: a tela diz o que faltou saber, e nao o nome do arquivo.
            nao_se_leu.push(format!("onde foi o boot ({erro})"));
            None
        }
    };
    let onde_bootou = lido
        .as_deref()
        .and_then(|texto| {
            texto
                .lines()
                .map(str::trim)
                .find(|linha| !linha.is_empty())
                .and_then(|linha| NumeroDaPlaca::novo(linha).ok())
        })
        .map(|placa| computador::como_se_chama(&apresentados, &placa));

    OsDoisComputadores {
        onde_bootou,
        quem_armou: computador::como_se_chama(&apresentados, quem_armou),
        nao_se_leu,
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::receita::{ARCA_FIM, Operacao};

    const DO_JOB: &str = "a3f1c9e07b2d4856";
    const DE_OUTRO: &str = "7e02b4d1af963c85";

    /// O `arca-fim.txt` que a receita de backup produz num exito.
    const CONCLUIDO: &str = "ARCA_SELO=a3f1c9e07b2d4856\nARCA_BACKUP=OK\nARCA_FIM\n";

    /// O unico `arca-fim.txt` que existe neste dispositivo, copiado dele em
    /// 22/08/2026. Vinte e cinco bytes, duas linhas, **nenhum selo** — veio do
    /// trabalho manual de validacao, e nao de receita nenhuma (P-16).
    const O_DO_DISPOSITIVO: &str = "ARCA_RESTORE=OK\nARCA_FIM\n";

    fn selo(bruto: &str) -> Selo {
        Selo::novo(bruto).expect("selo de teste valido")
    }

    fn julgar_texto(texto: &str) -> Julgamento<()> {
        julgar(&ler(texto), &selo(DO_JOB))
    }

    /// A linha `Desfecho` de um julgamento, com os nomes que a recusa levaria.
    fn na_tela(julgamento: Julgamento<()>) -> String {
        Encontrado::Arquivo(julgamento.com_os_nomes(|| OsDoisComputadores {
            onde_bootou: Some("CARR".to_string()),
            quem_armou: "WPC".to_string(),
            nao_se_leu: Vec::new(),
        }))
        .to_string()
    }

    #[test]
    fn o_desfecho_do_proprio_job_e_concluido() {
        assert_eq!(julgar_texto(CONCLUIDO), Julgamento::Concluida);
    }

    #[test]
    fn a_restauracao_bem_sucedida_tambem() {
        let texto = format!("ARCA_SELO={DO_JOB}\nARCA_RESTORE=OK\nARCA_FIM\n");
        assert_eq!(julgar_texto(&texto), Julgamento::Concluida);
    }

    #[test]
    fn o_desfecho_falho_e_falha() {
        let texto = format!("ARCA_SELO={DO_JOB}\nARCA_BACKUP=FALHOU\nARCA_FIM\n");
        assert_eq!(julgar_texto(&texto), Julgamento::Falhou);
    }

    #[test]
    fn sem_arca_fim_o_desfecho_e_truncado() {
        let texto = format!("ARCA_SELO={DO_JOB}\nARCA_BACKUP=OK\n");
        assert_eq!(julgar_texto(&texto), Julgamento::Truncado);
    }

    // ───────────────────── o criterio de aceite da E5 ─────────────────────

    #[test]
    fn selo_divergente_e_job_fantasma_com_mensagem_propria() {
        // O "pronto quando" da etapa, na letra. A mensagem tem de nomear o
        // selo encontrado: sem ele, quem lê nao tem como saber de que job
        // aquele arquivo veio.
        let texto = format!("ARCA_SELO={DE_OUTRO}\nARCA_BACKUP=OK\nARCA_FIM\n");

        let julgamento = julgar_texto(&texto);
        assert_eq!(
            julgamento,
            Julgamento::JobFantasma {
                encontrado: selo(DE_OUTRO)
            }
        );

        let mensagem = na_tela(julgamento);
        assert!(mensagem.contains("de outro job"), "{mensagem}");
        assert!(!mensagem.contains(DE_OUTRO), "o selo e detalhe: {mensagem}");
        assert!(
            !mensagem.contains(DO_JOB),
            "o selo do job vazou: {mensagem}"
        );
    }

    #[test]
    fn o_job_fantasma_e_julgado_antes_de_o_conteudo_ser_lido() {
        // Um desfecho de outro job que dissesse `OK` nao pode virar operacao
        // concluida, e um que dissesse `FALHOU` nao pode virar falha desta.
        // O selo decide antes de qualquer leitura do que esta escrito.
        for corpo in ["ARCA_BACKUP=OK", "ARCA_BACKUP=FALHOU"] {
            let texto = format!("ARCA_SELO={DE_OUTRO}\n{corpo}\nARCA_FIM\n");
            assert!(
                matches!(julgar_texto(&texto), Julgamento::JobFantasma { .. }),
                "`{corpo}` de outro job foi lido como desfecho deste"
            );
        }
    }

    // ─────────────────── a linha nova do §5.5 ───────────────────

    #[test]
    fn o_arca_fim_do_dispositivo_nao_e_desfecho_e_nao_diz_que_o_selo_nao_bate() {
        // O achado que abriu a linha. Este arquivo **existe**, tem `ARCA_FIM`
        // e um desfecho `OK`, e nao pertence a job nenhum: nao ha selo nele.
        // A mensagem nao pode falar em selo que nao bate — nao ha selo a bater.
        let julgamento = julgar_texto(O_DO_DISPOSITIVO);
        assert_eq!(
            julgamento,
            Julgamento::NaoPertenceAoArca(NaoEDesfecho::SemLinhaDeSelo)
        );

        let mensagem = na_tela(julgamento);
        assert!(
            !mensagem.contains("nao bate") && !mensagem.contains("fantasma"),
            "a mensagem mente sobre haver selo: {mensagem}"
        );
        assert!(mensagem.contains("sem selo"), "{mensagem}");
        // WPC-670: o marcador interno saiu da tela.
        assert!(!mensagem.contains("ARCA_SELO="), "{mensagem}");
    }

    #[test]
    fn o_arquivo_cortado_entre_truncar_e_escrever_cai_na_linha_nova() {
        // Medido: `>` trunca ao abrir, antes de o `echo` rodar. Um
        // desligamento nessa janela deixa o arquivo em zero byte — e o passo
        // seguinte da receita ja nao aconteceria. E o caso que torna esta
        // linha alcancavel de verdade, e nao so historica.
        for cortado in ["", "\n", "ARCA_SEL", "ARCA_SELO=", "ARCA_SELO=a3f1c9e0"] {
            assert_eq!(
                julgar_texto(cortado),
                Julgamento::NaoPertenceAoArca(NaoEDesfecho::SemLinhaDeSelo),
                "`{cortado}` nao caiu na linha nova"
            );
        }
    }

    #[test]
    fn selo_fora_da_primeira_linha_nao_e_selo() {
        // A receita o escreve com `>`, que trunca: num arquivo que ela
        // produziu ele nao pode estar em outro lugar. Aceitar um selo achado
        // no meio faria o rastro de dois jobs passar pelo segundo deles.
        let texto = format!("lixo de outra coisa\nARCA_SELO={DO_JOB}\nARCA_BACKUP=OK\nARCA_FIM\n");
        assert_eq!(
            julgar_texto(&texto),
            Julgamento::NaoPertenceAoArca(NaoEDesfecho::SemLinhaDeSelo)
        );
    }

    #[test]
    fn duas_linhas_de_selo_sao_recusa_e_nao_escolha() {
        let texto = format!("ARCA_SELO={DO_JOB}\nARCA_BACKUP=OK\nARCA_SELO={DE_OUTRO}\nARCA_FIM\n");
        assert_eq!(
            julgar_texto(&texto),
            Julgamento::NaoPertenceAoArca(NaoEDesfecho::SeloRepetido)
        );
    }

    #[test]
    fn selo_certo_e_fim_sem_marcador_nao_e_silencio() {
        let texto = format!("ARCA_SELO={DO_JOB}\nARCA_FIM\n");
        assert_eq!(
            julgar_texto(&texto),
            Julgamento::NaoPertenceAoArca(NaoEDesfecho::SemMarcadorDeDesfecho)
        );
    }

    // ──────────── a recusa por outro computador, da WPC-675 ────────────

    /// O `arca-fim.txt` que a trava 2 de S-7 deixa no `CARR` quando a receita
    /// foi armada no `WPC`.
    const DE_OUTRO_COMPUTADOR: &str =
        "ARCA_SELO=a3f1c9e07b2d4856\nARCA_COMPUTADOR=OUTRO\nARCA_FIM\n";

    fn recusa(onde_bootou: Option<&str>, quem_armou: &str) -> Encontrado {
        Encontrado::Arquivo(Julgamento::OutroComputador(OsDoisComputadores {
            onde_bootou: onde_bootou.map(str::to_string),
            quem_armou: quem_armou.to_string(),
            nao_se_leu: Vec::new(),
        }))
    }

    #[test]
    fn o_selo_a_marca_de_outro_computador_e_o_fim_sao_recusa() {
        // O criterio da WPC-675, na letra. Os nomes ainda nao estao aqui: o
        // julgamento so lê o `arca-fim.txt`, e quem os acha e `encontrar`.
        assert_eq!(
            julgar_texto(DE_OUTRO_COMPUTADOR),
            Julgamento::OutroComputador(())
        );
    }

    #[test]
    fn a_marca_de_outro_computador_sem_fim_e_truncado() {
        // A ordem das notas do issue: a recusa e julgada depois da
        // conferencia do `ARCA_FIM`, como toda leitura do que o arquivo diz.
        let texto = "ARCA_SELO=a3f1c9e07b2d4856\nARCA_COMPUTADOR=OUTRO\n";
        assert_eq!(julgar_texto(texto), Julgamento::Truncado);
    }

    #[test]
    fn a_marca_de_outro_computador_noutro_job_e_job_fantasma() {
        // A procedencia vem antes de tudo, inclusive da recusa.
        let texto = format!("ARCA_SELO={DE_OUTRO}\nARCA_COMPUTADOR=OUTRO\nARCA_FIM\n");
        assert!(matches!(
            julgar_texto(&texto),
            Julgamento::JobFantasma { .. }
        ));
    }

    #[test]
    fn a_recusa_nomeia_os_dois_computadores() {
        // O texto do WPC-675, caso 1. A segunda linha encurtou na WPC-670.
        assert_eq!(
            recusa(Some("CARR"), "WPC").to_string(),
            "recusada · o dispositivo deu boot em CARR, e este job foi armado em WPC"
        );
        assert_eq!(NADA_FOI_FEITO, "Nada foi feito em disco nenhum.");
    }

    #[test]
    fn a_recusa_sem_nome_nao_inventa_computador() {
        // Sem o `arca-placa.txt` legivel nao se sabe onde a receita deu boot,
        // e a frase nao pode dizer "outro computador" como se soubesse qual.
        let sem_onde = recusa(None, "WPC").to_string();
        assert!(sem_onde.starts_with("recusada · "), "{sem_onde}");
        assert!(sem_onde.contains("armado em WPC"), "{sem_onde}");
        assert!(sem_onde.contains("nao se sabe"), "{sem_onde}");
        assert!(
            !sem_onde.contains(crate::receita::ARCA_PLACA),
            "o nome do arquivo voltou a tela: {sem_onde}"
        );
    }

    // ─────────────── a ordem entre falhar e ter dado certo ───────────────

    #[test]
    fn com_as_duas_marcas_no_mesmo_arquivo_a_falha_ganha() {
        // A receita **acrescenta** com `>>`. Um arquivo com as duas marcas nao
        // deveria existir, e e exatamente o caso em que ler a boa primeiro
        // transforma uma falha em exito — a licao que a revisao da E3 impos ao
        // leitor do `arca-check.log`.
        let texto = format!("ARCA_SELO={DO_JOB}\nARCA_BACKUP=OK\nARCA_BACKUP=FALHOU\nARCA_FIM\n");
        assert_eq!(julgar_texto(&texto), Julgamento::Falhou);

        // E na outra ordem tambem, que e a que a leitura ingenua acertaria por
        // acaso.
        let invertido =
            format!("ARCA_SELO={DO_JOB}\nARCA_BACKUP=FALHOU\nARCA_BACKUP=OK\nARCA_FIM\n");
        assert_eq!(julgar_texto(&invertido), Julgamento::Falhou);
    }

    #[test]
    fn o_truncado_ganha_do_ok_que_ficou_escrito() {
        // Um `OK` sem `ARCA_FIM` e um `OK` que o desligamento cortou antes de
        // a receita terminar. Acreditar nele seria dizer que a operacao
        // terminou porque a metade dela terminou (S-5).
        let texto = format!("ARCA_SELO={DO_JOB}\nARCA_BACKUP=OK\n");
        assert_eq!(julgar_texto(&texto), Julgamento::Truncado);
    }

    // ───────────────────────── a leitura crua ─────────────────────────

    #[test]
    fn a_leitura_aguenta_o_crlf_e_o_espaco_a_mais() {
        // O arquivo e escrito por um `echo` do bash e lido pelo Windows; nada
        // garante em que forma as linhas chegam.
        let texto = format!("ARCA_SELO={DO_JOB}\r\n  ARCA_BACKUP=OK  \r\nARCA_FIM\r\n");
        assert_eq!(julgar_texto(&texto), Julgamento::Concluida);
    }

    #[test]
    fn selo_com_forma_errada_na_primeira_linha_nao_e_selo() {
        for bruto in [
            "A3F1C9E07B2D4856",
            "a3f1c9e07b2d485",
            "a3f1c9e07b2d48567",
            "zzzzzzzzzzzzzzzz",
        ] {
            let texto = format!("ARCA_SELO={bruto}\nARCA_BACKUP=OK\nARCA_FIM\n");
            assert_eq!(
                julgar_texto(&texto),
                Julgamento::NaoPertenceAoArca(NaoEDesfecho::SemLinhaDeSelo),
                "`{bruto}` passou por selo"
            );
        }
    }

    #[test]
    fn sem_arquivo_nenhum_a_mensagem_diz_que_o_clonezilla_nao_rodou() {
        // C-12: ausencia de desfecho e falha, nunca silencio. O texto aprovado
        // na WPC-661 encurtou na WPC-670 (08/12/2026): o que fazer fica no
        // conselho do `arca resultado`.
        assert_eq!(Encontrado::SemArquivo.to_string(), "o Clonezilla nao rodou");
    }

    #[test]
    fn nao_conseguir_lê_nao_e_o_mesmo_que_nao_haver() {
        // O padrao que o ADR-0005 nomeou no firmware, aqui: um `arca-fim.txt`
        // ilegivel que saisse como "o boot nao aconteceu" faria alguem
        // concluir que o backup nunca rodou — e ele pode ter terminado bem.
        let ilegivel = Encontrado::NaoDeuParaLer {
            motivo: "acesso negado".to_string(),
        };

        assert_ne!(ilegivel, Encontrado::SemArquivo);

        let mensagem = ilegivel.to_string();
        assert!(mensagem.contains("acesso negado"), "{mensagem}");
        assert!(
            !mensagem.contains("boot nao aconteceu")
                || mensagem.contains("nao e o mesmo que o boot nao ter acontecido"),
            "a mensagem sugere que o boot falhou: {mensagem}"
        );
    }

    // ────────── os dois lados do reinicio concordam no conteudo ──────────

    /// O `arca-fim.txt` que a receita **de verdade** deixaria no caminho de
    /// exito da operacao, montado a partir da string que ela grava no
    /// `grub.cfg`.
    ///
    /// Sem isto, os dois lados do reinicio so estao amarrados pelo marcador:
    /// a constante `MARCA_DO_SELO` e compartilhada, e um teste de
    /// [`crate::receita`] prende o texto literal a §10.1. O que ficava de fora
    /// e a **forma** — se o leitor passasse a exigir o selo na segunda linha,
    /// nada reclamaria.
    ///
    /// # Um interpretador dos `if`, e nao mais um filtro de `else`
    ///
    /// Ate a WPC-675 bastava pular os ramos `else`, que eram todos de falha.
    /// As travas de S-7 puseram a operacao inteira **dentro** do `else` da
    /// trava 1, e o filtro antigo nao achava nada. Agora cada `if` e avaliado
    /// como no primeiro boot: a trava 1 nao acha o selo, a trava 2 acha a placa
    /// quando `no_computador_que_armou`, e a operacao da certo.
    ///
    /// O arquivo e reconhecido pelo nome, com ou sem caminho: o selo, a recusa
    /// e o `ARCA_FIM` o citam depois do `cd`, e o miolo pelo caminho inteiro.
    fn arca_fim_que_a_receita_produziria(receita: &str, no_computador_que_armou: bool) -> String {
        let condicao = |teste: &str| {
            if teste.starts_with("grep -qs ") {
                false
            } else if teste.starts_with("grep -qi ") {
                no_computador_que_armou
            } else {
                true
            }
        };
        let e_o_desfecho = |alvo: &str| alvo == ARCA_FIM || alvo.ends_with(&format!("/{ARCA_FIM}"));

        // Por `if` aberto: se o ramo de fora roda, e o valor da condicao.
        let mut pilha: Vec<(bool, bool)> = Vec::new();
        let mut roda = true;
        let mut encerrado = false;
        let mut linhas: Vec<String> = Vec::new();

        for passo in receita.split("; ") {
            let mut passo = passo.trim();
            loop {
                if let Some(resto) = passo.strip_prefix("then ") {
                    let (fora, valor) = *pilha.last().expect("`then` sem `if`");
                    roda = fora && valor;
                    passo = resto;
                } else if let Some(resto) = passo.strip_prefix("else ") {
                    let (fora, valor) = *pilha.last().expect("`else` sem `if`");
                    roda = fora && !valor;
                    passo = resto;
                } else {
                    break;
                }
            }

            if let Some(teste) = passo.strip_prefix("if ") {
                pilha.push((roda, condicao(teste)));
                continue;
            }
            if passo == "fi" {
                let (fora, _) = pilha.pop().expect("`fi` sem `if`");
                roda = fora;
                continue;
            }
            if encerrado || !roda {
                continue;
            }
            // O `exit` depois do `reboot` (WPC-671): dali em diante o bash nao
            // roda mais nada, e o `ARCA_FIM` comum das recusas nao se repete.
            // A leitura segue so para conferir que todo `if` fecha.
            if passo == "exit" {
                encerrado = true;
                continue;
            }

            let Some(resto) = passo.strip_prefix("echo ") else {
                continue;
            };
            if let Some((texto, alvo)) = resto.split_once(" >> ") {
                if e_o_desfecho(alvo.trim()) {
                    linhas.push(texto.to_string());
                }
            } else if let Some((texto, alvo)) = resto.split_once(" > ") {
                if e_o_desfecho(alvo.trim()) {
                    linhas = vec![texto.to_string()];
                }
            }
        }
        assert!(pilha.is_empty(), "um `if` ficou aberto:\n{receita}");

        // A guarda que torna este teste honesto: uma extracao que deixasse de
        // achar os passos passaria em silencio sobre um arquivo vazio, e um
        // arquivo vazio ja e recusado pelo leitor — o teste "passaria" pelo
        // motivo errado.
        assert_eq!(
            linhas.len(),
            3,
            "a extracao achou {} `echo` para o desfecho, e a receita escreve tres \
             (selo, marcador, fim). O formato da receita mudou:\n{receita}",
            linhas.len()
        );

        format!("{}\n", linhas.join("\n"))
    }

    #[test]
    fn o_leitor_entende_o_arca_fim_que_a_receita_escreve() {
        // O oraculo e a receita, e nao um arquivo que este teste inventou. Os
        // dois lados do reinicio tem de concordar em **tres** coisas: o
        // marcador, a ordem das linhas e o selo estar na primeira.
        use crate::receita::{Pedido, Receita};

        // As **quatro**: a `Verificacao` entrou na E11 e escreve
        // `ARCA_VERIFY=`, a `Sondagem` na E12 e escreve `ARCA_PROBE=`, e este
        // modulo lê os dois pelo **sufixo** — `=OK` ou `=FALHOU` — e nao pelo
        // marcador inteiro. O comentario de [`ler`] ja dizia que "um terceiro
        // amanha continuaria a ser lido"; este laco e o que cobra a promessa.
        // Desde a WPC-677 tambem a `Limpeza`, que escreve `ARCA_CLEAN=`.
        for operacao in Operacao::TODAS {
            let esperado = selo(DO_JOB);

            let receita = Receita::montar(&Pedido {
                computador: crate::duplos::placa_do_wpc(),
                operacao: crate::duplos::operacao_de_exemplo(operacao),
                selo: esperado.clone(),
            })
            .unwrap();

            let arquivo = arca_fim_que_a_receita_produziria(receita.comando(), true);
            assert_eq!(
                julgar(&ler(&arquivo), &esperado),
                Julgamento::Concluida,
                "o leitor nao entende o que a receita de {} escreve:\n{arquivo}",
                operacao.nome()
            );

            // E o mesmo arquivo, com o selo de outro job, tem de virar
            // fantasma — senao o teste acima estaria provando so que o leitor
            // aprova tudo.
            assert!(
                matches!(
                    julgar(&ler(&arquivo), &selo(DE_OUTRO)),
                    Julgamento::JobFantasma { .. }
                ),
                "o desfecho da receita de {} passou por um selo alheio",
                operacao.nome()
            );

            // S-7: a mesma receita, com o boot noutro computador, deixa a
            // recusa — e o leitor a entende como recusa, e nao como desfecho
            // sem marcador.
            let recusado = arca_fim_que_a_receita_produziria(receita.comando(), false);
            assert_eq!(
                julgar(&ler(&recusado), &esperado),
                Julgamento::OutroComputador(()),
                "a recusa da receita de {} nao foi entendida:\n{recusado}",
                operacao.nome()
            );
        }
    }

    #[test]
    fn a_tabela_do_paragrafo_5_5_nao_tem_caso_sem_mensagem() {
        // Nenhuma linha da tabela e silencio, e nenhuma se confunde com outra.
        // Este teste percorre todas em vez dos dois casos que ocorreriam a
        // quem o escreveu. Ate a WPC-670 ele cobrava mais de vinte
        // caracteres; desde que a tela encurtou, `concluida` e mensagem
        // inteira, e o que se cobra e que cada caso tenha a sua.
        let todos = [
            Encontrado::Arquivo(Julgamento::Concluida),
            Encontrado::Arquivo(Julgamento::Falhou),
            Encontrado::Arquivo(Julgamento::Truncado),
            Encontrado::Arquivo(Julgamento::JobFantasma {
                encontrado: selo(DE_OUTRO),
            }),
            Encontrado::Arquivo(Julgamento::NaoPertenceAoArca(NaoEDesfecho::SemLinhaDeSelo)),
            Encontrado::Arquivo(Julgamento::NaoPertenceAoArca(NaoEDesfecho::SeloRepetido)),
            Encontrado::Arquivo(Julgamento::NaoPertenceAoArca(
                NaoEDesfecho::SemMarcadorDeDesfecho,
            )),
            recusa(None, "WPC"),
            recusa(Some("CARR"), "WPC"),
            Encontrado::SemArquivo,
            Encontrado::NaoDeuParaLer {
                motivo: "acesso negado".to_string(),
            },
        ];

        let mut vistas = std::collections::HashSet::new();
        for caso in todos {
            let mensagem = caso.to_string();
            assert!(!mensagem.trim().is_empty(), "{caso:?} nao tem mensagem");
            assert!(
                vistas.insert(mensagem.clone()),
                "{caso:?} repete a mensagem de outro caso: {mensagem:?}"
            );
            assert!(
                !mensagem.contains("(C-") && !mensagem.contains("(S-"),
                "{caso:?} mostra identificador de regra: {mensagem:?}"
            );
        }
    }
}
