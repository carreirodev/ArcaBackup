//! O computador: quem ele e, como se chama naquele dispositivo, e onde isso
//! fica gravado (WPC-663, ADR-0030).
//!
//! # Quem ele e vem da placa-mae, e o nome e so o que o usuario lhe deu
//!
//! O numero unico da placa-mae e o `UUID` do `Win32_ComputerSystemProduct`, e
//! o Clonezilla grava o mesmo numero no `Info-dmi.txt` de toda imagem, sem
//! diferenciar caixa — medido em 05/12/2026. Reinstalar o Windows ou
//! renomea-lo nao muda esse numero; trocar a placa muda. Por isso e ele que
//! acha o computador a cada sondagem, e nunca o nome.
//!
//! O nome e perguntado no `arca sondar`, com o do Windows como sugestao, e vale
//! **naquele dispositivo**: dois computadores nao levam o mesmo nome no mesmo
//! dispositivo, e o mesmo computador pode ter outro nome noutro.
//!
//! # Onde fica: na pasta da sondagem dele
//!
//! ```text
//! ARCAVAULT\ARCA-LOGS\sondagem-<NUMERO DA PLACA>\
//!   ├── computador.txt  ← o nome, gravado pelo ARCA antes de armar
//!   ├── arca-fim.txt    ← o desfecho, gravado pela receita
//!   └── blkdev.list     ← o que o `lsblk` viu
//! ```
//!
//! A pasta leva o **numero**, e nao o nome: o nome muda a cada `arca sondar`
//! que o usuario quiser, e a pasta nao pode mudar com ele. E o numero e
//! hexadecimal com hifens, que atravessa a receita sem regra nova de C-2 — o
//! nome, que o usuario digita, nunca entra nela.
//!
//! # Gravar um nome nao e o catalogo que L-1 proibe
//!
//! L-1 recusa um indice que afirme coisas sobre pastas de imagem que ninguem
//! olhou. O `computador.txt` diz como se chama um **computador**, e nao o que
//! ha numa pasta: de qual computador cada imagem e continua sendo lido de
//! dentro dela, a cada listagem (ADR-0030, "O que muda nas regras escritas").

use crate::erro::{Erro, Resultado};
use crate::imagens::Pasta;
use crate::portas::{Arquivos, DoWindows, Firmware, OQueHa};
use std::fmt;
use std::path::{Path, PathBuf};

/// O arquivo que guarda o nome, dentro da pasta da sondagem do computador.
pub const ARQUIVO_DO_NOME: &str = "computador.txt";

/// Ate onde o nome de um computador pode ir.
///
/// O nome so aparece em tela — nunca na receita nem em nome de pasta —, entao
/// quem manda aqui e a linha da tela, e nao a do kernel. O nome do Windows
/// tem no maximo 15 caracteres; 32 cabe o dobro disso com folga, e ainda cabe
/// numa frase como `Havia um job do <nome> sem colher` sem quebrar a linha.
pub const LIMITE_DO_NOME: usize = 32;

/// Numeros que a placa grava quando o fabricante nao gravou o dela.
///
/// Os dois primeiros sao o enchimento obvio, e o terceiro e o padrao de BIOS
/// AMI que sai igual em muitas placas — conhecimento publico de foruns, nao
/// medido nesta mesa. Aceitar qualquer um deles como numero faria dois
/// computadores diferentes virarem um so, e uma imagem de um restauraria no
/// outro: e o que a recusa definitiva do ADR-0030 existe para impedir.
const ENCHIMENTOS: [&str; 3] = [
    "00000000-0000-0000-0000-000000000000",
    "FFFFFFFF-FFFF-FFFF-FFFF-FFFFFFFFFFFF",
    "03000200-0400-0500-0006-000700080009",
];

/// O numero unico da placa-mae, ja julgado. So existe se serve para
/// reconhecer o computador.
///
/// Guardado em **maiuscula**: e como o Windows desta mesa o responde, e o
/// `Info-dmi.txt` pode trazer o mesmo numero em minuscula (ADR-0030). Com uma
/// forma so, comparar e igualdade, e a pasta da sondagem tem um nome so dos
/// dois lados do reinicio — o NTFS ignora caixa, e o Linux do Clonezilla nao.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct NumeroDaPlaca(String);

/// Por que a placa nao serve para reconhecer o computador.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SemNumeroUnico {
    /// O Windows nao respondeu numero nenhum.
    Vazio,

    /// Respondeu algo que nao e um `UUID` (`8-4-4-4-12`, hexadecimal).
    ForaDaForma { tem: String },

    /// Respondeu um numero que o fabricante grava em toda placa igual.
    Enchimento { tem: String },
}

/// WPC-670, 08/12/2026: a tela diz o que a placa respondeu, sem o UUID nem o
/// fabricante; a distincao entre os tres casos mora nas variantes.
impl fmt::Display for SemNumeroUnico {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SemNumeroUnico::Vazio => write!(f, "a placa-mae nao informa numero unico"),
            SemNumeroUnico::ForaDaForma { tem } => {
                write!(f, "a placa-mae informa `{tem}`, que nao e um numero unico")
            }
            SemNumeroUnico::Enchimento { tem } => write!(
                f,
                "a placa-mae informa `{tem}`, repetido em muitas placas: nao e numero unico"
            ),
        }
    }
}

impl NumeroDaPlaca {
    /// Julga o que o Windows respondeu.
    pub fn novo(bruto: &str) -> Result<NumeroDaPlaca, SemNumeroUnico> {
        let numero = bruto.trim().to_ascii_uppercase();
        if numero.is_empty() {
            return Err(SemNumeroUnico::Vazio);
        }

        let grupos: Vec<&str> = numero.split('-').collect();
        let na_forma = grupos.len() == 5
            && grupos.iter().zip([8, 4, 4, 4, 12]).all(|(grupo, tamanho)| {
                grupo.len() == tamanho && grupo.chars().all(|c| c.is_ascii_hexdigit())
            });
        if !na_forma {
            return Err(SemNumeroUnico::ForaDaForma {
                tem: bruto.trim().to_string(),
            });
        }

        if ENCHIMENTOS.contains(&numero.as_str()) {
            return Err(SemNumeroUnico::Enchimento { tem: numero });
        }

        Ok(NumeroDaPlaca(numero))
    }

    pub fn como_texto(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for NumeroDaPlaca {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// O nome de um computador naquele dispositivo, ja julgado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NomeDoComputador(String);

/// Por que um nome de computador foi recusado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecusaDoNome {
    Vazio,

    /// So letras e digitos ASCII, espaco, `-`, `_` e `.`.
    ///
    /// Sem acento, e o motivo e o console: o Windows entrega a digitacao na
    /// pagina de codigo dele, e um `ó` digitado chegaria ao `computador.txt`
    /// como outro caractere — um nome que a tela seguinte mostraria trocado.
    CaractereInvalido {
        caractere: char,
    },

    LongoDemais {
        tem: usize,
        limite: usize,
    },

    /// Outro computador ja leva este nome neste dispositivo.
    JaEDeOutro {
        nome: String,
    },
}

impl fmt::Display for RecusaDoNome {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RecusaDoNome::Vazio => write!(f, "nome vazio"),
            RecusaDoNome::CaractereInvalido { caractere } => write!(
                f,
                "`{caractere}` nao vale; use letras sem acento, digitos, espaco, `.`, `_` ou `-`"
            ),
            RecusaDoNome::LongoDemais { tem, limite } => {
                write!(f, "nome com {tem} caracteres, o maximo e {limite}")
            }
            RecusaDoNome::JaEDeOutro { nome } => {
                write!(f, "`{nome}` ja e o nome de outro computador")
            }
        }
    }
}

impl NomeDoComputador {
    /// Julga a forma do nome. Se outro computador ja o usa, quem diz e
    /// [`julgar_o_nome`].
    pub fn novo(bruto: &str) -> Result<NomeDoComputador, RecusaDoNome> {
        let nome = bruto.trim();
        if nome.is_empty() {
            return Err(RecusaDoNome::Vazio);
        }

        if let Some(caractere) = nome
            .chars()
            .find(|c| !(c.is_ascii_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.')))
        {
            return Err(RecusaDoNome::CaractereInvalido { caractere });
        }

        let tem = nome.chars().count();
        if tem > LIMITE_DO_NOME {
            return Err(RecusaDoNome::LongoDemais {
                tem,
                limite: LIMITE_DO_NOME,
            });
        }

        Ok(NomeDoComputador(nome.to_string()))
    }

    pub fn como_texto(&self) -> &str {
        &self.0
    }

    /// Se os dois nomes sao o mesmo para quem lê a tela.
    ///
    /// Sem diferenciar caixa: `wpc` e `WPC` numa lista de computadores seriam
    /// dois computadores que ninguem distingue de relance.
    pub fn mesmo_que(&self, outro: &NomeDoComputador) -> bool {
        self.0.eq_ignore_ascii_case(&outro.0)
    }
}

impl fmt::Display for NomeDoComputador {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Um computador apresentado a um dispositivo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Computador {
    pub placa: NumeroDaPlaca,
    pub nome: NomeDoComputador,
}

/// Julga o nome que o computador `placa` quer levar neste dispositivo.
///
/// O proprio computador nao conta: rodar `arca sondar` de novo e manter o
/// nome que ja era dele e o caso de todo dia, e nao um nome repetido.
pub fn julgar_o_nome(
    bruto: &str,
    placa: &NumeroDaPlaca,
    apresentados: &[Computador],
) -> Result<NomeDoComputador, RecusaDoNome> {
    let nome = NomeDoComputador::novo(bruto)?;

    match apresentados
        .iter()
        .find(|outro| outro.placa != *placa && outro.nome.mesmo_que(&nome))
    {
        Some(outro) => Err(RecusaDoNome::JaEDeOutro {
            nome: outro.nome.to_string(),
        }),
        None => Ok(nome),
    }
}

/// Os computadores apresentados a este dispositivo, um por pasta de sondagem
/// que tenha nome gravado.
///
/// Uma pasta `sondagem-<numero>` sem `computador.txt` nao e de computador
/// nenhum, e fica de fora. A pasta `sondagem` sem numero, de antes da
/// WPC-657, tambem: nada antigo e migrado (ADR-0030).
///
/// # Um `computador.txt` que nao se lê e erro, e nao ausencia
///
/// Ler o nome serve para recusar nome repetido. Pular um arquivo ilegivel
/// deixaria o nome dele livre, e dois computadores sairiam com o mesmo nome no
/// mesmo dispositivo — "nao consegui olhar" virando "nao ha nada la", que e o
/// que o ADR-0005 proibe.
pub fn apresentados(arquivos: &dyn Arquivos, raiz_do_vault: &Path) -> Resultado<Vec<Computador>> {
    let logs = raiz_do_vault.join(crate::dispositivo::ARCA_LOGS);
    if arquivos.o_que_ha(&logs)? == OQueHa::Nada {
        return Ok(Vec::new());
    }

    let mut computadores = Vec::new();
    for entrada in arquivos.listar(&logs)? {
        if !entrada.diretorio {
            continue;
        }
        let Some(placa) = placa_da_pasta(&entrada.nome()) else {
            continue;
        };

        let arquivo = entrada.caminho.join(ARQUIVO_DO_NOME);
        if arquivos.o_que_ha(&arquivo)? == OQueHa::Nada {
            continue;
        }

        let texto = arquivos.ler_texto(&arquivo)?;
        let nome = NomeDoComputador::novo(&texto).map_err(|recusa| Erro::ComputadorIlegivel {
            caminho: arquivo.clone(),
            motivo: recusa.to_string(),
        })?;

        computadores.push(Computador { placa, nome });
    }

    computadores.sort_by(|a, b| a.placa.cmp(&b.placa));
    Ok(computadores)
}

/// Exige que este computador esteja apresentado ao dispositivo, e devolve o
/// numero da placa dele: o pre-voo de todo comando que arma, menos o `arca
/// sondar`, que e quem apresenta (WPC-665, ADR-0030).
///
/// O julgamento e [`crate::prevoo::julgar_a_apresentacao`]; aqui so se colhe o
/// que ele julga. A placa sem numero unico e recusada primeiro, com a mesma
/// recusa do `arca sondar`: ela nunca pode ser apresentada, e mandar rodar o
/// `sondar` seria mandar para outra recusa.
///
/// # O `do_windows` chega pronto
///
/// Quem arma pergunta ao WMI **antes** do desarme de C-1, porque uma falha
/// depois dele cortaria a linha que conta que ele aconteceu. Isto roda depois
/// do cabecalho, e por isso so lê arquivo e firmware.
///
/// # Um firmware que nao se leu nao e um firmware sem entrada
///
/// Sem o gerenciador na listagem, nao ha prova de que a entrada falta — e
/// mandar rodar o `sondar` sobre "nao consegui olhar" seria o que o ADR-0005
/// proibe. A recusa e a mesma do `sondar` e do `prepare`.
pub fn exigir_que_esteja_apresentado(
    do_windows: &DoWindows,
    arquivos: &dyn Arquivos,
    ferramenta: &dyn Firmware,
    raiz_do_vault: &Path,
) -> Resultado<NumeroDaPlaca> {
    let placa =
        NumeroDaPlaca::novo(&do_windows.numero_da_placa).map_err(Erro::PlacaSemNumeroUnico)?;
    let apresentados = apresentados(arquivos, raiz_do_vault)?;

    let leitura = crate::firmware::enumerar(ferramenta, FIRMWARE)?;
    if !leitura.viu_o_gerenciador {
        return Err(Erro::FirmwareIlegivel { alvo: FIRMWARE });
    }

    crate::prevoo::julgar_a_apresentacao(&placa, &do_windows.nome, &apresentados, &leitura)
        .map_err(Erro::PreVooRecusou)?;
    Ok(placa)
}

/// O alvo do `bcdedit /enum` que traz o gerenciador e as entradas juntos.
const FIRMWARE: &str = "firmware";

/// Grava o nome do computador na pasta da sondagem dele.
///
/// Por cima do anterior, se havia: e assim que o `arca sondar` troca o nome.
pub fn gravar(
    arquivos: &dyn Arquivos,
    raiz_do_vault: &Path,
    computador: &Computador,
) -> Resultado<PathBuf> {
    let pasta = crate::sondagem::pasta(raiz_do_vault, &computador.placa);
    arquivos.criar_diretorio(&pasta)?;

    let arquivo = pasta.join(ARQUIVO_DO_NOME);
    arquivos.escrever_atomico(&arquivo, &format!("{}\n", computador.nome))?;
    Ok(arquivo)
}

/// De quem e uma imagem, para quem esta olhando deste computador (WPC-666).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Dono {
    /// Este computador, apresentado ao dispositivo com este nome.
    Este(NomeDoComputador),

    /// Outro computador apresentado ao dispositivo.
    Outro(NomeDoComputador),

    /// A imagem nao diz de qual computador saiu, ou diz um que o dispositivo
    /// nao conhece. As duas coisas ficam juntas porque, para quem lê a
    /// listagem, dao no mesmo: nao ha nome a mostrar.
    Desconhecido,
}

/// As pastas de um computador, na ordem em que a enumeracao as deu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grupo {
    pub dono: Dono,
    pub pastas: Vec<Pasta>,
}

/// Quem e quem num dispositivo, visto deste computador: o que separa as
/// imagens em grupos (WPC-666, ADR-0030).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Donos {
    este: Option<NumeroDaPlaca>,
    apresentados: Vec<Computador>,
}

impl Donos {
    pub fn novo(este: Option<NumeroDaPlaca>, apresentados: Vec<Computador>) -> Donos {
        Donos { este, apresentados }
    }

    /// Os computadores apresentados ao dispositivo, e qual deles e este.
    ///
    /// # A placa sem numero unico nao e erro aqui
    ///
    /// Quem arma recusa essa placa ([`exigir_que_esteja_apresentado`]), e
    /// quem so lista nao tem o que recusar: um computador que nunca pode ser
    /// apresentado so nao tem grupo `(este computador)`, e as imagens dos
    /// outros continuam aparecendo com o nome deles. A falha do WMI, essa sim,
    /// chega aqui como erro, antes, em quem perguntou.
    pub fn ler(
        arquivos: &dyn Arquivos,
        raiz_do_vault: &Path,
        do_windows: &DoWindows,
    ) -> Resultado<Donos> {
        Ok(Donos::novo(
            NumeroDaPlaca::novo(&do_windows.numero_da_placa).ok(),
            apresentados(arquivos, raiz_do_vault)?,
        ))
    }

    /// O nome deste computador no dispositivo, quando ele foi apresentado.
    ///
    /// E o titulo da lista do `arca restore`, que so numera as imagens dele
    /// (WPC-667).
    pub fn nome_deste(&self) -> Option<&NomeDoComputador> {
        let este = self.este.as_ref()?;
        self.apresentados
            .iter()
            .find(|computador| computador.placa == *este)
            .map(|computador| &computador.nome)
    }

    /// De quem e a imagem que saiu da placa `placa`.
    ///
    /// Pela placa, e nunca pelo nome: o nome muda a cada `arca sondar` que o
    /// usuario quiser, e uma imagem gravada antes da troca continua sendo do
    /// mesmo computador.
    pub fn de(&self, placa: Option<&NumeroDaPlaca>) -> Dono {
        let Some(placa) = placa else {
            return Dono::Desconhecido;
        };
        match self
            .apresentados
            .iter()
            .find(|computador| computador.placa == *placa)
        {
            Some(computador) if self.este.as_ref() == Some(placa) => {
                Dono::Este(computador.nome.clone())
            }
            Some(computador) => Dono::Outro(computador.nome.clone()),
            None => Dono::Desconhecido,
        }
    }

    /// As pastas separadas por computador: este primeiro, os outros em ordem
    /// de nome, e o grupo sem dono conhecido por ultimo. So sai grupo que
    /// tenha pasta.
    ///
    /// Este primeiro porque e dele que quem lista quase sempre quer saber; o
    /// grupo sem dono por ultimo porque e o unico sem nome para ordenar, e e
    /// o que menos se procura. Ele nunca some: uma imagem escondida da
    /// listagem continuaria ocupando o espaco que a ultima linha mostra.
    pub fn agrupar(&self, pastas: Vec<Pasta>) -> Vec<Grupo> {
        let mut grupos: Vec<Grupo> = Vec::new();
        for pasta in pastas {
            let dono = self.de(pasta.placa.as_ref());
            match grupos.iter_mut().find(|grupo| grupo.dono == dono) {
                Some(grupo) => grupo.pastas.push(pasta),
                None => grupos.push(Grupo {
                    dono,
                    pastas: vec![pasta],
                }),
            }
        }

        grupos.sort_by_key(|grupo| match &grupo.dono {
            Dono::Este(_) => (0, String::new()),
            Dono::Outro(nome) => (1, nome.como_texto().to_ascii_lowercase()),
            Dono::Desconhecido => (2, String::new()),
        });
        grupos
    }
}

/// O arquivo que o Clonezilla grava em toda imagem, com a saida do
/// `dmidecode`, sem que a receita peca (ADR-0030).
pub const INFO_DMI: &str = "Info-dmi.txt";

/// O computador de onde a imagem saiu, lido do [`INFO_DMI`] dela (WPC-666).
///
/// E a linha `UUID` do bloco `System Information`, e so dela: o mesmo numero
/// que o `Win32_ComputerSystemProduct` responde, medido em 05/12/2026 e de
/// novo em 07/12/2026, contra a captura que os testes abaixo leem. O
/// arquivo medido tinha uma linha `UUID` so, e mesmo assim a leitura fica
/// presa ao bloco — o `dmidecode` lista outros blocos com numero de serie, e
/// um numero de outro bloco faria a imagem de um computador virar de outro.
///
/// `None` quando o bloco ou a linha faltam, ou quando o numero nao serve para
/// reconhecer computador nenhum (o enchimento de [`NumeroDaPlaca::novo`]):
/// nos tres casos a imagem nao diz de quem e, e a listagem a mostra assim, sem
/// esconde-la.
///
/// # Lido a cada listagem, e nunca guardado
///
/// Guardar a qual computador cada imagem pertence seria o catalogo que L-1
/// proibe. O arquivo anda dentro da pasta da imagem, como o `arca-check.log`.
pub fn placa_do_info_dmi(texto: &str) -> Option<NumeroDaPlaca> {
    // O `dmidecode` escreve o titulo do bloco na coluna zero e os campos
    // recuados por tabulacao; uma linha em branco separa um bloco do outro.
    let mut no_bloco = false;
    for linha in texto.lines() {
        let aparada = linha.trim();
        if aparada.is_empty() {
            no_bloco = false;
            continue;
        }
        if !linha.starts_with([' ', '\t']) {
            no_bloco = aparada.eq_ignore_ascii_case("System Information");
            continue;
        }
        if !no_bloco {
            continue;
        }
        if let Some((campo, valor)) = aparada.split_once(':') {
            if campo.trim().eq_ignore_ascii_case("UUID") {
                return NumeroDaPlaca::novo(valor).ok();
            }
        }
    }
    None
}

/// Como a tela chama o computador da placa `placa`: o nome dele no
/// dispositivo, ou o numero quando o dispositivo nao lhe conhece nome.
///
/// Pela placa, e nunca pelo nome: o nome muda a cada `arca sondar` que o
/// usuario quiser. O numero e feio e e verdade.
pub fn como_se_chama(apresentados: &[Computador], placa: &NumeroDaPlaca) -> String {
    apresentados
        .iter()
        .find(|computador| computador.placa == *placa)
        .map_or_else(
            || placa.to_string(),
            |computador| computador.nome.to_string(),
        )
}

/// Nomeia os dois computadores de uma recusa de S-7 (WPC-675): onde a receita
/// deu boot, pelo [`crate::receita::ARCA_PLACA`] que ela gravou na pasta do
/// log, e quem armou, pelo `estado.json`. Os outros desfechos passam como
/// vieram.
///
/// # O que nao se lê vai para a tela com o motivo, e nao para o vazio
///
/// Isto roda na colheita, e uma colheita nao pode parar porque um nome nao se
/// deixou lê: o desfecho e o que importa, e ele ja esta julgado. Mas o motivo
/// tambem nao some (ADR-0005): ele vai para
/// [`crate::desfecho::OsDoisComputadores::nao_se_leu`], e a frase o diz.
///
/// - Um `computador.txt` ilegivel deixa os dois sem nome, e a tela sai com o
///   numero da placa, que e feio e e a identidade de verdade do computador.
/// - Um `arca-placa.txt` ilegivel deixa sem saber onde foi o boot. O que falta
///   ou nao traz numero sai sem motivo: e o que a receita deixou, e a frase
///   diz que nao se sabe.
pub fn os_dois_da_recusa(
    desfecho: crate::desfecho::Encontrado,
    arquivos: &dyn Arquivos,
    raiz_do_vault: &Path,
    pasta_do_log: &str,
    quem_armou: &NumeroDaPlaca,
) -> crate::desfecho::Encontrado {
    use crate::desfecho::{Encontrado, Julgamento, OsDoisComputadores};

    let Encontrado::Arquivo(Julgamento::OutroComputador(_)) = desfecho else {
        return desfecho;
    };

    let mut nao_se_leu = Vec::new();
    let apresentados = match apresentados(arquivos, raiz_do_vault) {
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
        .map(|placa| como_se_chama(&apresentados, &placa));

    Encontrado::Arquivo(Julgamento::OutroComputador(OsDoisComputadores {
        onde_bootou,
        quem_armou: Some(como_se_chama(&apresentados, quem_armou)),
        nao_se_leu,
    }))
}

/// O numero da placa de uma pasta `sondagem-<numero>`, quando ela e uma.
fn placa_da_pasta(nome_da_pasta: &str) -> Option<NumeroDaPlaca> {
    let prefixo = format!("{}-", crate::receita::Operacao::Sondagem.nome());
    let numero = nome_da_pasta.strip_prefix(&prefixo)?;
    NumeroDaPlaca::novo(numero).ok()
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::duplos::{ArquivosEmMemoria, PLACA_DO_NOTE, PLACA_DO_WPC};

    const VAULT: &str = r"E:\";

    fn placa(bruto: &str) -> NumeroDaPlaca {
        NumeroDaPlaca::novo(bruto).unwrap()
    }

    fn computador(numero: &str, nome: &str) -> Computador {
        Computador {
            placa: placa(numero),
            nome: NomeDoComputador::novo(nome).unwrap(),
        }
    }

    // ───────────────────────────── a placa ─────────────────────────────

    #[test]
    fn o_numero_da_placa_e_guardado_em_maiuscula() {
        // O `Info-dmi.txt` pode trazer o numero em minuscula, e o Windows
        // desta mesa responde em maiuscula: os dois sao o mesmo computador.
        assert_eq!(
            placa("4c4c4544-0042-3510-8052-b4c04f4d3732"),
            placa("4C4C4544-0042-3510-8052-B4C04F4D3732")
        );
        assert_eq!(
            placa(" 4c4c4544-0042-3510-8052-b4c04f4d3732\r\n").como_texto(),
            "4C4C4544-0042-3510-8052-B4C04F4D3732"
        );
    }

    #[test]
    fn a_placa_que_nao_responde_numero_e_recusada() {
        assert_eq!(NumeroDaPlaca::novo(""), Err(SemNumeroUnico::Vazio));
        assert_eq!(NumeroDaPlaca::novo("  \r\n"), Err(SemNumeroUnico::Vazio));
    }

    #[test]
    fn os_enchimentos_de_fabricante_nao_sao_numero_unico() {
        for enchimento in [
            "00000000-0000-0000-0000-000000000000",
            "ffffffff-ffff-ffff-ffff-ffffffffffff",
            "03000200-0400-0500-0006-000700080009",
        ] {
            assert!(
                matches!(
                    NumeroDaPlaca::novo(enchimento),
                    Err(SemNumeroUnico::Enchimento { .. })
                ),
                "{enchimento} passou como numero unico"
            );
        }
    }

    #[test]
    fn o_que_nao_tem_a_forma_de_uuid_e_recusado() {
        // O texto que alguns fabricantes gravam no lugar do numero, e um
        // numero com um grupo a menos.
        for fora in [
            "To be filled by O.E.M.",
            "4C4C4544-0042-3510-8052",
            "4C4C4544-0042-3510-8052-B4C04F4D373Z",
            "4C4C4544004235108052B4C04F4D3732",
        ] {
            assert!(
                matches!(
                    NumeroDaPlaca::novo(fora),
                    Err(SemNumeroUnico::ForaDaForma { .. })
                ),
                "{fora} passou como numero"
            );
        }
    }

    #[test]
    fn a_recusa_da_placa_diz_o_motivo() {
        let vazio = SemNumeroUnico::Vazio.to_string();
        assert!(vazio.contains("nao informa numero unico"), "{vazio}");

        let enchimento = NumeroDaPlaca::novo("00000000-0000-0000-0000-000000000000")
            .unwrap_err()
            .to_string();
        assert!(
            enchimento.contains("repetido em muitas placas"),
            "{enchimento}"
        );
        assert!(enchimento.contains("numero unico"), "{enchimento}");
    }

    // ──────────────────────── o `Info-dmi.txt` ────────────────────────

    /// O `Info-dmi.txt` do backup inteiro desta mesa de 06/12/2026, copiado do
    /// dispositivo e **anonimizado**: o `UUID` e os numeros de serie trocados
    /// por outros do mesmo tamanho, e o resto byte a byte — ver
    /// `recursos/capturas/PROVENIENCIA.md`. O repositorio e publico, e nada que
    /// identifique o hardware desta mesa vai para ele (07/12/2026).
    ///
    /// Ate a WPC-667 este teste lia um texto montado no formato do
    /// `dmidecode`, porque o dispositivo tinha sido preparado de novo e nao
    /// havia imagem de onde copiar um. O arquivo real tem tres coisas que o
    /// montado nao tinha: uma primeira linha do Clonezilla na coluna zero, o
    /// bloco do BIOS chamado `Platform Firmware Information` (`dmidecode
    /// 3.7`), e um numero de serie por pente de memoria.
    const INFO_DMI_DESTA_MESA: &str =
        include_str!("../recursos/capturas/info-dmi-05_2026-12-06__TOTAL-anonimizado.txt");

    /// O numero que a copia anonimizada traz no lugar do desta mesa. Inventado,
    /// como o [`PLACA_DO_WPC`] dos duplos. Que a leitura devolve o numero que
    /// o Windows responde e conferido no hardware, sem gravar o numero em
    /// lugar nenhum: `tests/e1_dispositivo_conectado.rs`.
    const PLACA_DA_COPIA: &str = "5E1C0A2B-7D39-4F60-9A8E-3B2C1D0E4F57";

    /// A linha `UUID` como o `dmidecode` a escreve, em minuscula.
    const UUID_NO_ARQUIVO: &str = "\tUUID: 5e1c0a2b-7d39-4f60-9a8e-3b2c1d0e4f57\n";

    #[test]
    fn a_placa_da_imagem_e_o_uuid_do_system_information() {
        // A leitura de que a restauracao depende (WPC-667): errar aqui faria
        // a imagem ser recusada no proprio computador de onde saiu. Em
        // minuscula no arquivo, e o mesmo numero que o Windows responde em
        // maiuscula (ADR-0030). O arquivo tem outros numeros de serie, e a
        // leitura tem de passar por eles.
        assert!(INFO_DMI_DESTA_MESA.contains(UUID_NO_ARQUIVO));
        assert!(INFO_DMI_DESTA_MESA.contains("\tSerial Number: SERIAL-REMOVIDO\n"));
        assert_eq!(
            placa_do_info_dmi(INFO_DMI_DESTA_MESA),
            Some(placa(PLACA_DA_COPIA))
        );
    }

    #[test]
    fn o_uuid_de_outro_bloco_nao_e_o_da_placa() {
        // So o `System Information` diz quem o computador e. Um `UUID` que
        // aparecesse noutro bloco antes dele nao pode ganhar a vez.
        let texto = INFO_DMI_DESTA_MESA.replacen(
            "Platform Firmware Information\n",
            &format!("Platform Firmware Information\n\tUUID: {PLACA_DO_NOTE}\n"),
            1,
        );
        assert!(texto.contains(PLACA_DO_NOTE));
        assert_eq!(placa_do_info_dmi(&texto), Some(placa(PLACA_DA_COPIA)));
    }

    #[test]
    fn o_info_dmi_com_crlf_e_lido_do_mesmo_jeito() {
        let texto = INFO_DMI_DESTA_MESA.replace('\n', "\r\n");
        assert_eq!(placa_do_info_dmi(&texto), Some(placa(PLACA_DA_COPIA)));
    }

    #[test]
    fn sem_o_bloco_ou_sem_o_uuid_a_imagem_nao_diz_de_quem_e() {
        assert_eq!(placa_do_info_dmi(""), None);
        assert_eq!(
            placa_do_info_dmi(
                &INFO_DMI_DESTA_MESA.replace("\nSystem Information\n", "\nOther Information\n")
            ),
            None
        );
        assert_eq!(
            placa_do_info_dmi(&INFO_DMI_DESTA_MESA.replace(UUID_NO_ARQUIVO, "")),
            None
        );
    }

    #[test]
    fn o_uuid_de_enchimento_nao_diz_de_quem_e_a_imagem() {
        // Uma placa que responde o enchimento nunca foi apresentada (o `arca
        // sondar` a recusa), e nao pode virar dona de imagem nenhuma.
        let texto = INFO_DMI_DESTA_MESA.replace(
            "5e1c0a2b-7d39-4f60-9a8e-3b2c1d0e4f57",
            "03000200-0400-0500-0006-000700080009",
        );
        assert_eq!(placa_do_info_dmi(&texto), None);
    }

    // ──────────────────────── de quem e cada imagem ────────────────────────

    fn pasta(nome: &str, numero: Option<&str>) -> Pasta {
        Pasta {
            nome: nome.to_string(),
            tamanho_bytes: 1024,
            modificado_em: None,
            especie: crate::imagens::Especie::Imagem { veredito: None },
            descricao: None,
            placa: numero.map(placa),
        }
    }

    /// O `WPC` e o `NOTE-TRABALHO`, os dois do exemplo da WPC-657, vistos do
    /// `WPC`.
    fn donos_vistos_do_wpc() -> Donos {
        Donos::novo(
            Some(placa(PLACA_DO_WPC)),
            vec![
                computador(PLACA_DO_NOTE, "NOTE-TRABALHO"),
                computador(PLACA_DO_WPC, "WPC"),
            ],
        )
    }

    /// Uma placa que nenhum computador apresentado tem.
    const PLACA_DE_FORA: &str = "9A8B7C6D-1111-2222-3333-444455556666";

    fn nomes(grupo: &Grupo) -> Vec<&str> {
        grupo
            .pastas
            .iter()
            .map(|pasta| pasta.nome.as_str())
            .collect()
    }

    #[test]
    fn o_dono_e_este_computador_outro_ou_desconhecido() {
        let donos = donos_vistos_do_wpc();

        assert_eq!(
            donos.de(Some(&placa(PLACA_DO_WPC))),
            Dono::Este(NomeDoComputador::novo("WPC").unwrap())
        );
        assert_eq!(
            donos.de(Some(&placa(PLACA_DO_NOTE))),
            Dono::Outro(NomeDoComputador::novo("NOTE-TRABALHO").unwrap())
        );
        assert_eq!(donos.de(Some(&placa(PLACA_DE_FORA))), Dono::Desconhecido);
        assert_eq!(donos.de(None), Dono::Desconhecido);
    }

    #[test]
    fn as_imagens_saem_agrupadas_com_este_computador_primeiro() {
        // Duas de cada computador, uma sem `Info-dmi.txt` e uma de um
        // computador que o dispositivo nao conhece, em ordem de nome, como a
        // enumeracao as entrega.
        let pastas = vec![
            pasta("2026-08-21_WindowsCompleto", Some(PLACA_DO_WPC)),
            pasta("2026-08-22_Apps", Some(PLACA_DO_WPC)),
            pasta("2026-08-30_Antiga", None),
            pasta("2026-09-03_Trabalho", Some(PLACA_DO_NOTE)),
            pasta("2026-09-10_Emprestado", Some(PLACA_DE_FORA)),
            pasta("2026-09-17_Trabalho", Some(PLACA_DO_NOTE)),
        ];

        let grupos = donos_vistos_do_wpc().agrupar(pastas);

        assert_eq!(grupos.len(), 3, "{grupos:?}");
        assert_eq!(
            grupos[0].dono,
            Dono::Este(NomeDoComputador::novo("WPC").unwrap())
        );
        assert_eq!(
            nomes(&grupos[0]),
            vec!["2026-08-21_WindowsCompleto", "2026-08-22_Apps"]
        );
        assert_eq!(
            grupos[1].dono,
            Dono::Outro(NomeDoComputador::novo("NOTE-TRABALHO").unwrap())
        );
        assert_eq!(
            nomes(&grupos[1]),
            vec!["2026-09-03_Trabalho", "2026-09-17_Trabalho"]
        );
        assert_eq!(grupos[2].dono, Dono::Desconhecido);
        assert_eq!(
            nomes(&grupos[2]),
            vec!["2026-08-30_Antiga", "2026-09-10_Emprestado"]
        );
    }

    #[test]
    fn os_outros_computadores_saem_em_ordem_de_nome() {
        // Vistos do `NOTE-TRABALHO`, que vem primeiro; depois deles, os
        // outros em ordem alfabetica, sem diferenciar caixa.
        let donos = Donos::novo(
            Some(placa(PLACA_DO_NOTE)),
            vec![
                computador(PLACA_DO_WPC, "WPC"),
                computador(PLACA_DE_FORA, "casa"),
                computador(PLACA_DO_NOTE, "NOTE-TRABALHO"),
            ],
        );
        let grupos = donos.agrupar(vec![
            pasta("a", Some(PLACA_DO_WPC)),
            pasta("b", Some(PLACA_DE_FORA)),
            pasta("c", Some(PLACA_DO_NOTE)),
        ]);

        let ordem: Vec<Dono> = grupos.into_iter().map(|grupo| grupo.dono).collect();
        let nome = |texto: &str| NomeDoComputador::novo(texto).unwrap();
        assert_eq!(
            ordem,
            vec![
                Dono::Este(nome("NOTE-TRABALHO")),
                Dono::Outro(nome("casa")),
                Dono::Outro(nome("WPC")),
            ]
        );
    }

    #[test]
    fn este_computador_nao_apresentado_nao_tem_grupo_proprio() {
        // A placa deste computador sem nome no dispositivo: as imagens dela,
        // se houver, sao de um computador que o dispositivo nao conhece.
        let donos = Donos::novo(
            Some(placa(PLACA_DO_WPC)),
            vec![computador(PLACA_DO_NOTE, "NOTE-TRABALHO")],
        );
        let grupos = donos.agrupar(vec![pasta("a", Some(PLACA_DO_WPC))]);

        assert_eq!(grupos.len(), 1);
        assert_eq!(grupos[0].dono, Dono::Desconhecido);
    }

    #[test]
    fn sem_imagem_nao_ha_grupo() {
        assert!(donos_vistos_do_wpc().agrupar(Vec::new()).is_empty());
    }

    #[test]
    fn os_donos_lidos_do_dispositivo_reconhecem_este_computador() {
        let arquivos = ArquivosEmMemoria::novo();
        gravar(
            &arquivos,
            Path::new(VAULT),
            &computador(PLACA_DO_WPC, "WPC"),
        )
        .unwrap();
        let do_windows = DoWindows {
            numero_da_placa: PLACA_DO_WPC.to_lowercase(),
            nome: "DESKTOP-WPC".to_string(),
        };

        let donos = Donos::ler(&arquivos, Path::new(VAULT), &do_windows).unwrap();
        assert_eq!(
            donos.de(Some(&placa(PLACA_DO_WPC))),
            Dono::Este(NomeDoComputador::novo("WPC").unwrap())
        );
    }

    #[test]
    fn a_placa_sem_numero_unico_so_deixa_de_marcar_este_computador() {
        // Listar nao recusa computador nenhum: uma placa que o `arca sondar`
        // recusaria so faz a listagem nao ter o grupo `(este computador)`.
        let arquivos = ArquivosEmMemoria::novo();
        gravar(
            &arquivos,
            Path::new(VAULT),
            &computador(PLACA_DO_WPC, "WPC"),
        )
        .unwrap();
        let do_windows = DoWindows {
            numero_da_placa: String::new(),
            nome: "DESKTOP-X".to_string(),
        };

        let donos = Donos::ler(&arquivos, Path::new(VAULT), &do_windows).unwrap();
        assert_eq!(
            donos.de(Some(&placa(PLACA_DO_WPC))),
            Dono::Outro(NomeDoComputador::novo("WPC").unwrap())
        );
    }

    // ───────────────────────────── o nome ─────────────────────────────

    #[test]
    fn os_nomes_do_exemplo_servem() {
        for nome in ["WPC", "NOTE-TRABALHO", "Notebook do trabalho", "pc_sala.2"] {
            assert_eq!(NomeDoComputador::novo(nome).unwrap().como_texto(), nome);
        }
    }

    #[test]
    fn o_nome_perde_os_espacos_das_pontas() {
        assert_eq!(
            NomeDoComputador::novo("  WPC \r\n").unwrap().como_texto(),
            "WPC"
        );
    }

    #[test]
    fn nome_vazio_com_acento_ou_longo_demais_e_recusado() {
        assert_eq!(NomeDoComputador::novo(" "), Err(RecusaDoNome::Vazio));
        assert_eq!(
            NomeDoComputador::novo("Escritório"),
            Err(RecusaDoNome::CaractereInvalido { caractere: 'ó' })
        );
        assert_eq!(
            NomeDoComputador::novo("PC/SALA"),
            Err(RecusaDoNome::CaractereInvalido { caractere: '/' })
        );
        assert_eq!(
            NomeDoComputador::novo(&"A".repeat(33)),
            Err(RecusaDoNome::LongoDemais {
                tem: 33,
                limite: 32
            })
        );
        assert!(NomeDoComputador::novo(&"A".repeat(32)).is_ok());
    }

    #[test]
    fn o_nome_de_outro_computador_e_recusado_mesmo_com_outra_caixa() {
        let apresentados = [computador(PLACA_DO_WPC, "WPC")];

        assert_eq!(
            julgar_o_nome("wpc", &placa(PLACA_DO_NOTE), &apresentados),
            Err(RecusaDoNome::JaEDeOutro {
                nome: "WPC".to_string()
            })
        );
    }

    #[test]
    fn o_proprio_nome_nao_e_nome_repetido() {
        // Rodar `arca sondar` de novo no `WPC` e manter o nome e o caso de
        // todo dia.
        let apresentados = [computador(PLACA_DO_WPC, "WPC")];

        assert_eq!(
            julgar_o_nome("WPC", &placa(PLACA_DO_WPC), &apresentados)
                .unwrap()
                .como_texto(),
            "WPC"
        );
    }

    // ───────────────────────── no dispositivo ─────────────────────────

    #[test]
    fn um_dispositivo_sem_arca_logs_nao_tem_computador_nenhum() {
        let arquivos = ArquivosEmMemoria::novo();
        assert_eq!(apresentados(&arquivos, Path::new(VAULT)).unwrap(), vec![]);
    }

    #[test]
    fn o_nome_gravado_volta_achado_pelo_numero_da_placa() {
        let arquivos = ArquivosEmMemoria::novo();
        let wpc = computador(PLACA_DO_WPC, "WPC");
        let note = computador(PLACA_DO_NOTE, "NOTE-TRABALHO");

        let onde = gravar(&arquivos, Path::new(VAULT), &note).unwrap();
        gravar(&arquivos, Path::new(VAULT), &wpc).unwrap();

        assert_eq!(
            onde,
            PathBuf::from(format!(
                r"E:\ARCA-LOGS\sondagem-{PLACA_DO_NOTE}\computador.txt"
            ))
        );
        assert_eq!(
            apresentados(&arquivos, Path::new(VAULT)).unwrap(),
            vec![wpc, note]
        );
    }

    #[test]
    fn gravar_de_novo_troca_o_nome_e_nao_cria_outro_computador() {
        let arquivos = ArquivosEmMemoria::novo();
        gravar(
            &arquivos,
            Path::new(VAULT),
            &computador(PLACA_DO_WPC, "WPC"),
        )
        .unwrap();
        gravar(
            &arquivos,
            Path::new(VAULT),
            &computador(PLACA_DO_WPC, "CASA"),
        )
        .unwrap();

        assert_eq!(
            apresentados(&arquivos, Path::new(VAULT)).unwrap(),
            vec![computador(PLACA_DO_WPC, "CASA")]
        );
    }

    #[test]
    fn a_sondagem_sem_dono_e_a_pasta_sem_nome_ficam_de_fora() {
        // A pasta fixa de antes da WPC-657 nao e migrada, e uma pasta de
        // sondagem sem `computador.txt` nao diz de quem e.
        let arquivos = ArquivosEmMemoria::novo()
            .com(r"E:\ARCA-LOGS\sondagem\blkdev.list", "x")
            .com(
                format!(r"E:\ARCA-LOGS\sondagem-{PLACA_DO_NOTE}\blkdev.list"),
                "x",
            )
            .com(r"E:\ARCA-LOGS\backup-WPC\arca-fim.txt", "x");

        assert_eq!(apresentados(&arquivos, Path::new(VAULT)).unwrap(), vec![]);
    }

    #[test]
    fn um_nome_gravado_que_nao_se_lê_e_erro_e_nao_nome_livre() {
        let arquivos = ArquivosEmMemoria::novo().com(
            format!(r"E:\ARCA-LOGS\sondagem-{PLACA_DO_WPC}\computador.txt"),
            "Escritório\n",
        );

        let erro = apresentados(&arquivos, Path::new(VAULT)).unwrap_err();
        assert!(
            matches!(erro, Erro::ComputadorIlegivel { .. }),
            "veio {erro}"
        );
    }
}
