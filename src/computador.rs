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

impl fmt::Display for SemNumeroUnico {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SemNumeroUnico::Vazio => write!(
                f,
                "a placa-mae deste computador nao informa numero unico: o Windows responde o UUID vazio"
            ),
            SemNumeroUnico::ForaDaForma { tem } => write!(
                f,
                "a placa-mae deste computador responde `{tem}` como numero, e isso nao tem a forma de um UUID"
            ),
            SemNumeroUnico::Enchimento { tem } => write!(
                f,
                "a placa-mae deste computador responde `{tem}`, um numero que o fabricante grava igual em muitas placas"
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
                "o caractere `{caractere}` nao e aceito: valem letras e digitos sem acento, espaco, ponto, sublinhado e traco"
            ),
            RecusaDoNome::LongoDemais { tem, limite } => {
                write!(f, "nome com {tem} caracteres, e o limite e {limite}")
            }
            RecusaDoNome::JaEDeOutro { nome } => write!(
                f,
                "`{nome}` ja e o nome de outro computador neste dispositivo"
            ),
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
            enchimento.contains("igual em muitas placas"),
            "{enchimento}"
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
