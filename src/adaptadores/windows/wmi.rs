//! A enumeracao de discos fisicos, pelo WMI.
//!
//! # O que o WMI resolve, e que tres coisas separadas dependiam dele
//!
//! Medido em 22/08/2026, neste computador, **sem elevacao e sem abrir handle
//! nenhum**:
//!
//! ```text
//! Index Model                          MediaType
//! 0     KINGSTON SNV3S500G             Fixed hard disk media
//! 1     KGSSE100 256 SCSI Disk Device  External hard disk media
//!
//! Disco #1 -> E: [ARCAVAULT]  e  R: [ARCABOOT]
//! ```
//!
//! - **Fecha a pendencia de [`crate::dispositivo::Dispositivo::boot`]**: os
//!   dois rotulos estao no mesmo disco fisico, e agora da para provar.
//! - **Trazia `External hard disk media`**, as palavras da §3.1 do PRD que o
//!   `bcdedit` nao produz (D10) e que o `GetDriveType` nao distingue. Esta
//!   consulta deixou de pedir o `MediaType` em 10/12/2026 (WPC-656): desde
//!   09/12/2026 (WPC-693) nenhuma decisao lia o campo do `DiscoFisico`, e o
//!   `arca prepare` pergunta a etiqueta na consulta propria do particionador.
//! - **Traz o tamanho e as letras por disco**, que e o que B-4 precisa.
//!
//! # Por que processo filho, e nao COM
//!
//! O `Cargo.toml` tem `Win32_System_Com` desde a E0 e ninguem usou. COM direto
//! seria o caminho nativo, sem processo filho e sem parsing — e sao centenas de
//! linhas de `unsafe` sobre vtables cruas (o `windows-sys` nao tem os
//! auxiliares de COM que o `windows` tem) para **uma** consulta. O preco nao
//! paga.
//!
//! O caminho fechado e o terceiro: pedir os extents de volume ao driver exige
//! a chamada de controle de dispositivo que `tests/s1_nenhum_acesso_raw.rs`
//! proibe a cada build. Ampliar as portas e permitido; passar por cima do
//! teste, nao.
//!
//! O nome dessa chamada nao aparece escrito aqui de proposito, e o motivo vale
//! ser dito: a varredura de S-1 e de **texto**, e nao distingue uma mencao de
//! um uso. Ela pegou a primeira versao deste comentario, que a soletrava. Isso
//! e um acerto do teste, e nao um defeito — o que torna essas varreduras
//! confiaveis e serem burras demais para serem enganadas. Quem quiser o nome
//! exato o encontra no proprio `tests/s1_nenhum_acesso_raw.rs`, que e onde ele
//! deve morar.
//!
//! # Tres armadilhas medidas nesta etapa
//!
//! **1. O CLIXML vai para o stderr.** Com `-EncodedCommand`, o PowerShell
//! despeja registros de progresso em CLIXML no **stderr** — 628 bytes de
//! `#< CLIXML ... Preparando modulos para primeiro uso` neste computador. O
//! stdout sai limpo. Isto importa porque
//! [`crate::adaptadores::windows::firmware::Bcdedit`] **concatena stdout e
//! stderr**, e copiar aquele padrao para ca colaria XML antes do JSON. Aqui
//! se lê stdout, e so.
//!
//! **2. `$ProgressPreference='SilentlyContinue'` zera esse stderr.** Medido:
//! com ele, o stderr sai com zero byte. Nao e redundante com o item 1 — e o
//! que torna um stderr **nao vazio** uma informacao de verdade.
//!
//! **3. O `ConvertTo-Json` do PowerShell 5.1 nao escapa nao-ASCII.** Medido:
//! um valor acentuado sai com bytes crus na pagina de codigo do console. A
//! esperanca de que o JSON fosse ASCII por construcao estava errada, e
//! `de_pagina_de_codigo` continua obrigatorio — o `Model` de um disco e texto
//! livre do fabricante.
//!
//! # O `DeviceID` e descartado de proposito
//!
//! O `Win32_DiskDrive` devolve `DeviceID` como, literalmente, o caminho de
//! dispositivo bruto do disco. **Receber essa string como dado nao seria abrir
//! o dispositivo**, e o teste de S-1 varre o codigo-fonte e nao os valores de
//! runtime. Mas escreve-la no fonte para casar com ela faria o teste falhar —
//! e falhar com razao, porque ai ela deixa de ser dado e vira caminho.
//!
//! O ARCA nao pede esse campo. O `Index` e a chave estavel e util, e nao ha
//! nada que o `DeviceID` responda e o `Index` nao responda. Descartar e mais
//! barato do que carregar um caminho de dispositivo pela memoria do processo
//! esperando que ninguem o use.

use crate::erro::{Erro, Resultado};
use crate::portas::{DiscoFisico, DoWindows, Medida, TipoDeMidia};
use std::process::Command;

use super::texto::{de_clixml, de_pagina_de_codigo, pagina_do_console};

/// A consulta, exatamente como ela roda.
///
/// Pede **so** o que o ARCA usa. `Select-Object` explicito e nao `*`: o que
/// nao se pede nao chega, e o `DeviceID` e justamente o que nao se quer ver.
const CONSULTA: &str = r#"$ProgressPreference='SilentlyContinue'
$msft = @{}
try {
  foreach ($m in (Get-CimInstance -Namespace root/Microsoft/Windows/Storage -ClassName MSFT_Disk -ErrorAction Stop)) {
    $msft[[int]$m.Number] = @{ Bytes=$m.Size; Setor=$m.LogicalSectorSize }
  }
} catch { }
$discos = Get-CimInstance Win32_DiskDrive | ForEach-Object {
  $d = $_
  $letras = @(Get-CimAssociatedInstance -InputObject $d -ResultClassName Win32_DiskPartition | ForEach-Object {
    Get-CimAssociatedInstance -InputObject $_ -ResultClassName Win32_LogicalDisk | ForEach-Object { $_.DeviceID }
  })
  $livre = 0
  foreach ($l in $letras) {
    $ld = Get-CimInstance Win32_LogicalDisk -Filter "DeviceID='$l'"
    if ($ld) { $livre += $ld.FreeSpace }
  }
  $medido = $msft[[int]$d.Index]
  [pscustomobject]@{ Index=$d.Index; Model=$d.Model; Size=$d.Size; Letras=$letras; Livre=$livre; MedidaBytes=$medido.Bytes; MedidaSetor=$medido.Setor }
}
ConvertTo-Json -InputObject @($discos) -Compress -Depth 4"#;

/// A pergunta pelo computador, exatamente como ela roda (WPC-663).
///
/// Duas linhas com chave, e nao JSON: sao dois valores, e o `ConvertTo-Json`
/// do PowerShell 5.1 nao escapa nao-ASCII (armadilha 3 acima) — o nome do
/// Windows e texto livre. O `"$(...)"` faz um `UUID` nulo sair como linha
/// vazia em vez de sumir, e e o leitor quem diz o que o vazio quer dizer.
const DO_COMPUTADOR: &str = r#"$ProgressPreference='SilentlyContinue'
$produto = Get-CimInstance Win32_ComputerSystemProduct -ErrorAction Stop
"UUID=$($produto.UUID)"
"NOME=$($env:COMPUTERNAME)""#;

/// Roda a consulta dos discos e devolve o JSON que ela imprimiu.
pub fn consultar() -> Resultado<String> {
    rodar(CONSULTA)
}

/// Roda a pergunta pelo computador e devolve as duas linhas que ela imprimiu.
pub fn consultar_o_computador() -> Resultado<String> {
    rodar(DO_COMPUTADOR)
}

/// O numero da placa e o nome do Windows, a partir das duas linhas de
/// `DO_COMPUTADOR`.
///
/// As duas chaves sao exigidas, e o valor pode ser vazio. Uma linha faltando
/// quer dizer que a resposta nao e a que este leitor conhece, e recusar alto
/// e melhor do que entregar uma placa vazia que viraria "este computador nao
/// tem numero unico" — uma afirmacao sobre o hardware que ninguem mediu.
pub fn ler_o_computador(texto: &str) -> Resultado<DoWindows> {
    let valor = |chave: &str| {
        texto
            .lines()
            .find_map(|linha| linha.trim().strip_prefix(chave))
            .map(|resto| resto.trim().to_string())
            .ok_or_else(|| Erro::RespostaNaoEntendida {
                ferramenta: "powershell",
                motivo: format!(
                    "a pergunta ao WMI pelo computador respondeu algo que o ARCA nao entende \
                     (falta a linha `{chave}`): {}",
                    texto.trim()
                ),
            })
    };

    Ok(DoWindows {
        numero_da_placa: valor("UUID=")?,
        nome: valor("NOME=")?,
    })
}

/// Roda um script do PowerShell e devolve o que ele imprimiu no stdout.
///
/// E o mesmo para as consultas daqui e para o particionamento: ate 10/12/2026
/// o [`super::particionador`] tinha uma copia deste corpo, e o motivo da
/// recusa tinha de ser consertado nas duas (WPC-705).
pub(super) fn rodar(script: &str) -> Resultado<String> {
    // `-EncodedCommand` com UTF-16LE em base64: nao ha aspa a escapar, nao ha
    // linha a repartir, e a C-8 — que e sobre quem reparte a linha do Windows
    // — deixa de ter o que morder. Passar um script de varias linhas por
    // `-Command` seria pedir para descobrir uma regra de citacao nova.
    let codificada = base64_de_utf16(script);

    let saida = Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-EncodedCommand",
            &codificada,
        ])
        .output()
        .map_err(|origem| Erro::Ferramenta {
            ferramenta: "powershell",
            origem,
        })?;

    let pagina = pagina_do_console();

    // **Somente stdout.** O `Bcdedit` concatena os dois porque o `bcdedit`
    // escreve a recusa no stderr; aqui o stderr carrega CLIXML — o de
    // progresso, sem o `$ProgressPreference`, e o do erro, com ele (WPC-705) —
    // e concatenar colaria XML antes do JSON.
    let texto = de_pagina_de_codigo(&saida.stdout, pagina);

    if !saida.status.success() {
        return Err(Erro::FerramentaRecusou {
            ferramenta: "powershell",
            codigo: saida.status.code().unwrap_or(-1),
            // Aqui sim o stderr interessa: e onde a recusa aparece. Com o
            // progresso silenciado, um stderr nao vazio quer dizer alguma
            // coisa — escrita em CLIXML, que o `de_clixml` desfaz.
            saida: de_clixml(&de_pagina_de_codigo(&saida.stderr, pagina))
                .trim()
                .to_string(),
        });
    }

    Ok(texto)
}

/// UTF-16LE em base64, que e o que `-EncodedCommand` espera.
///
/// Escrito a mao pelo mesmo motivo do `estado.json` (ADR-0006): sao dezoito
/// linhas e nenhuma arvore de dependencias.
fn base64_de_utf16(texto: &str) -> String {
    const ALFABETO: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

    let bytes: Vec<u8> = texto
        .encode_utf16()
        .flat_map(|unidade| unidade.to_le_bytes())
        .collect();

    let mut saida = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for trio in bytes.chunks(3) {
        let a = trio[0] as u32;
        let b = *trio.get(1).unwrap_or(&0) as u32;
        let c = *trio.get(2).unwrap_or(&0) as u32;
        let junto = (a << 16) | (b << 8) | c;

        saida.push(ALFABETO[(junto >> 18) as usize & 63] as char);
        saida.push(ALFABETO[(junto >> 12) as usize & 63] as char);
        saida.push(if trio.len() > 1 {
            ALFABETO[(junto >> 6) as usize & 63] as char
        } else {
            '='
        });
        saida.push(if trio.len() > 2 {
            ALFABETO[junto as usize & 63] as char
        } else {
            '='
        });
    }
    saida
}

/// Os discos, a partir do JSON que a consulta imprimiu.
///
/// O leitor e o mesmo de [`crate::estado`] em espirito: recusa o que nao
/// entende em vez de adivinhar. Um disco que nao se deixe lê inteiro nao vira
/// um disco com campos zerados — zero em `tamanho_bytes` faria a regra de B-4
/// aprovar qualquer coisa.
pub fn ler(json: &str) -> Resultado<Vec<DiscoFisico>> {
    let recusar = |porque: &str| Erro::RespostaNaoEntendida {
        ferramenta: "powershell",
        motivo: format!(
            "a consulta ao WMI respondeu algo que o ARCA nao entende ({porque}). Sem a \
             enumeracao de discos nao da para provar que o ARCAVAULT e o ARCABOOT sao do mesmo \
             dispositivo, nem para conferir o espaco de B-4"
        ),
    };

    let mut discos = Vec::new();
    for objeto in objetos(json) {
        // Os quatro sao exigidos, e nao tres com dois adivinhados. A consulta
        // sempre os emite; faltar algum quer dizer que a resposta nao e a que
        // este leitor conhece, e ai o certo e recusar alto. Um `Model` vazio
        // viajaria ate a linha `Disco de origem` do pre-voo e ate a mensagem "nenhum
        // disco ... tem o modelo ``", e um `Livre` suposto zero faria o disco
        // parecer cheio sem que nada dissesse por que.
        let indice = numero(&objeto, "Index").ok_or_else(|| recusar("falta o Index"))?;
        let tamanho_bytes = numero(&objeto, "Size").ok_or_else(|| recusar("falta o Size"))?;
        let livre = numero(&objeto, "Livre").ok_or_else(|| recusar("falta o Livre"))?;
        let modelo = cadeia(&objeto, "Model").ok_or_else(|| recusar("falta o Model"))?;

        // A medida de R-7 e **opcional**, e e a unica coisa desta lista que e.
        // As outras vem do `Win32_DiskDrive`, que sempre responde; esta vem do
        // `MSFT_Disk`, que depende do servico de armazenamento estar de pe. Um
        // disco sem ela nao vira um disco com tamanho zero nem cai de volta no
        // `Size` do `Win32_DiskDrive`: fica `None`, e quem precisar da medida
        // recusa nomeando isso. Ver [`crate::portas::Medida`].
        let medida = match (
            numero(&objeto, "MedidaBytes"),
            numero(&objeto, "MedidaSetor"),
        ) {
            (Some(bytes), Some(bytes_por_setor)) if bytes > 0 && bytes_por_setor > 0 => {
                Some(Medida {
                    bytes,
                    bytes_por_setor,
                })
            }
            _ => None,
        };

        discos.push(DiscoFisico {
            indice: indice as u32,
            modelo,
            tamanho_bytes,
            medida,
            // Tudo que nao esta livre num volume com letra conta como em uso.
            // Superestima, e superestimar e o lado seguro de "cabe uma
            // imagem?" — ver o campo em [`DiscoFisico`].
            em_uso_bytes: tamanho_bytes.saturating_sub(livre),
            letras: letras(&objeto),
        });
    }

    Ok(discos)
}

/// O `MediaType` do WMI, que e onde as palavras da §3.1 do PRD moram.
///
/// Casado por **prefixo em minusculas**, e nao por igualdade: a cadeia vem
/// traduzida em algumas instalacoes e o WMI acrescenta sufixos. O que nao se
/// reconhece vira [`TipoDeMidia::Desconhecido`], e nunca `DiscoFixo` por
/// padrao: dizer "interno" de um disco que o WMI nao classificou seria o ARCA
/// afirmando o que nao leu. Quem decide com isto e a trava de PR-5, no
/// `arca prepare`, que recusa os dois e da a cada um a sua frase.
pub(super) fn tipo_de_midia(bruto: Option<&str>) -> TipoDeMidia {
    let Some(bruto) = bruto else {
        return TipoDeMidia::Desconhecido;
    };
    let minusculo = bruto.to_lowercase();

    if minusculo.starts_with("external") {
        TipoDeMidia::DiscoExterno
    } else if minusculo.starts_with("removable") {
        TipoDeMidia::Removivel
    } else if minusculo.starts_with("fixed") {
        TipoDeMidia::DiscoFixo
    } else {
        TipoDeMidia::Desconhecido
    }
}

// ─────────────────── o leitor de JSON, do subconjunto que chega ───────────────────

/// Os objetos de nivel superior do vetor, como fatias de texto.
///
/// Nao e um parser de JSON — e o leitor do que a consulta acima produz. Ela
/// devolve sempre um vetor de objetos planos, sem objeto aninhado: o unico
/// vetor interno e `Letras`, de cadeias.
///
/// # A barra invertida importa, e a primeira versao disto a ignorava
///
/// `Model` e texto livre do fabricante, e `SAMSUNG 2.5" SSD` e um modelo
/// plausivel. O `ConvertTo-Json` escapa essa aspa como `\"`, e uma aspa
/// escapada e um numero **impar** de `"` na cadeia: ignorar a barra inverte a
/// paridade do resto do arquivo. Dai em diante o `}` de cada objeto passa a
/// ser visto como estando dentro de texto, e **dois discos se fundem num so
/// em silencio**.
///
/// O silencio e a parte grave. Se o disco que sumisse fosse o do dispositivo
/// ARCA, a recusa que depende de saber em que disco cada letra mora — C-10,
/// em [`crate::prevoo::julgar`] — passaria sem dizer nada. Achado pela revisao
/// da etapa E6, quando havia ali uma segunda recusa, a da midia removivel, que
/// saiu em 09/12/2026 (WPC-693).
pub(super) fn objetos(json: &str) -> Vec<String> {
    let mut saida = Vec::new();
    let mut profundidade = 0usize;
    let mut inicio = 0usize;
    let mut dentro_de_texto = false;
    let mut escapado = false;

    for (posicao, caractere) in json.char_indices() {
        if dentro_de_texto {
            if escapado {
                escapado = false;
            } else if caractere == '\\' {
                escapado = true;
            } else if caractere == '"' {
                dentro_de_texto = false;
            }
            continue;
        }
        match caractere {
            '"' => dentro_de_texto = true,
            '{' => {
                if profundidade == 0 {
                    inicio = posicao;
                }
                profundidade += 1;
            }
            '}' => {
                profundidade = profundidade.saturating_sub(1);
                if profundidade == 0 {
                    saida.push(json[inicio..=posicao].to_string());
                }
            }
            _ => {}
        }
    }
    saida
}

/// O texto entre aspas depois de `"chave":`, com os escapes desfeitos.
///
/// Desfaz o que o `ConvertTo-Json` escreve e nada mais: `\"`, `\\`, `\/` e as
/// quebras. Uma sequencia que este leitor nao conheca fica como veio, com a
/// barra — perder um caractere de um modelo e melhor do que recusar a
/// enumeracao inteira, e o modelo so serve para casar com o `blkdev.list`, que
/// compara sem pontuacao de qualquer forma.
pub(super) fn cadeia(objeto: &str, chave: &str) -> Option<String> {
    let resto = depois_da_chave(objeto, chave)?;
    let mut caracteres = resto.strip_prefix('"')?.chars();

    let mut saida = String::new();
    loop {
        match caracteres.next()? {
            '"' => return Some(saida),
            '\\' => match caracteres.next()? {
                '"' => saida.push('"'),
                '\\' => saida.push('\\'),
                '/' => saida.push('/'),
                'n' => saida.push('\n'),
                'r' => saida.push('\r'),
                't' => saida.push('\t'),
                outro => {
                    saida.push('\\');
                    saida.push(outro);
                }
            },
            outro => saida.push(outro),
        }
    }
}

/// O numero depois de `"chave":`.
pub(super) fn numero(objeto: &str, chave: &str) -> Option<u64> {
    let resto = depois_da_chave(objeto, chave)?;
    let fim = resto
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(resto.len());
    resto[..fim].parse().ok()
}

/// As letras de `"Letras":["C:","D:"]`.
fn letras(objeto: &str) -> Vec<char> {
    let Some(resto) = depois_da_chave(objeto, "Letras") else {
        return Vec::new();
    };
    let Some(resto) = resto.strip_prefix('[') else {
        return Vec::new();
    };
    let Some(fim) = resto.find(']') else {
        return Vec::new();
    };

    resto[..fim]
        .split(',')
        .filter_map(|item| {
            item.trim()
                .trim_matches('"')
                .chars()
                .next()
                .filter(char::is_ascii_alphabetic)
        })
        .collect()
}

fn depois_da_chave<'a>(objeto: &'a str, chave: &str) -> Option<&'a str> {
    let marca = format!("\"{chave}\":");
    let posicao = objeto.find(&marca)? + marca.len();
    Some(objeto[posicao..].trim_start())
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn o_motivo_da_recusa_chega_como_o_powershell_o_escreveu_e_nao_em_xml() {
        // Roda o PowerShell de verdade, pelo `rodar` que as consultas daqui e o
        // particionamento usam. O script so lanca um erro e nao toca em disco.
        // Os tres pedacos do `throw` sao os que o CLIXML escapa — o `<`, o `&`
        // e um `_x` que ja estava no texto —, medidos em 10/12/2026 (WPC-705).
        let erro = rodar(
            "$ProgressPreference='SilentlyContinue'\n\
             $ErrorActionPreference='Stop'\n\
             throw 'a <b> & \"c\" _x0041_ cao'",
        )
        .unwrap_err();

        assert!(
            matches!(erro, Erro::FerramentaRecusou { codigo: 1, .. }),
            "{erro:?}"
        );
        let tela = erro.to_string();
        // So a primeira linha e a mensagem do `throw`; as de baixo sao a
        // posicao no script, e saem na lingua do Windows.
        assert!(
            tela.starts_with("powershell recusou (codigo 1): a <b> & \"c\" _x0041_ cao\n"),
            "{tela}"
        );
        for xml in ["CLIXML", "<Objs", "<S ", "_x000D_", "&amp;"] {
            assert!(!tela.contains(xml), "sobrou {xml:?} em {tela}");
        }
    }

    #[test]
    fn uma_resposta_que_nao_se_entende_nao_vira_recusa_com_codigo_de_exito() {
        // O PowerShell saiu com 0 e respondeu; quem nao entendeu foi o ARCA.
        // Ate 10/12/2026 (WPC-704) a tela dizia "powershell recusou (codigo
        // 0)": uma recusa que nao houve, com o codigo do exito.
        for erro in [
            ler(r#"[{"Index":0}]"#).unwrap_err(),
            ler_o_computador("NOME=WPC\n").unwrap_err(),
        ] {
            assert!(
                matches!(
                    erro,
                    Erro::RespostaNaoEntendida {
                        ferramenta: "powershell",
                        ..
                    }
                ),
                "{erro:?}"
            );
            assert!(!erro.to_string().contains("recusou"), "{erro}");
        }
    }

    #[test]
    fn o_computador_desta_mesa_e_lido_das_duas_linhas() {
        // O `UUID` na forma em que o Windows desta mesa o responde:
        // maiusculo, com hifens. O numero e o inventado dos duplos. O `\r` e o fim de linha que o PowerShell escreve.
        let do_windows =
            ler_o_computador("UUID=3A8E6B41-37C9-4A05-B1F8-5C0E92D7A3B6\r\nNOME=WPC\r\n")
                .expect("as duas linhas se lêem");

        assert_eq!(
            do_windows,
            DoWindows {
                numero_da_placa: "3A8E6B41-37C9-4A05-B1F8-5C0E92D7A3B6".to_string(),
                nome: "WPC".to_string(),
            }
        );
    }

    #[test]
    fn um_uuid_nulo_chega_vazio_e_quem_julga_e_outro() {
        // O WMI de uma placa sem numero responde nulo, e o `"$(...)"` o
        // escreve como linha vazia. Vazio nao e erro aqui: e a resposta, e
        // `crate::computador` e quem a recusa.
        let do_windows = ler_o_computador("UUID=\nNOME=NOTE-TRABALHO\n").unwrap();

        assert_eq!(do_windows.numero_da_placa, "");
        assert_eq!(do_windows.nome, "NOTE-TRABALHO");
    }

    #[test]
    fn uma_resposta_sem_a_linha_do_uuid_e_recusada_e_nao_vira_placa_vazia() {
        // Placa vazia e uma afirmacao sobre o hardware. Uma resposta que o
        // leitor nao conhece nao pode virar essa afirmacao.
        let erro = ler_o_computador("NOME=WPC\n").unwrap_err();

        assert!(erro.to_string().contains("UUID="), "{erro}");
    }

    /// A resposta deste computador na execucao de 22/08/2026, sem as duas
    /// chaves `MediaType`: elas sairam daqui em 10/12/2026 (WPC-656), junto
    /// com o pedido delas na consulta, e o resto continua byte a byte o que o
    /// PowerShell devolveu naquele dia.
    const DESTE_COMPUTADOR: &str = concat!(
        r#"[{"Index":0,"Model":"KINGSTON SNV3S500G","Size":500105249280,"#,
        r#""Letras":["C:"],"Livre":387131686912},"#,
        r#"{"Index":1,"Model":"KGSSE100 256 SCSI Disk Device","Size":256052966400,"#,
        r#""Letras":["E:","R:"],"Livre":177392508928}]"#
    );

    #[test]
    fn os_dois_discos_deste_computador_sao_lidos() {
        let discos = ler(DESTE_COMPUTADOR).expect("o JSON deste computador se lê");
        assert_eq!(discos.len(), 2);

        assert_eq!(discos[0].indice, 0);
        assert_eq!(discos[0].modelo, "KINGSTON SNV3S500G");
        assert_eq!(discos[0].tamanho_bytes, 500_105_249_280);
        assert_eq!(discos[0].letras, vec!['C']);

        assert_eq!(discos[1].indice, 1);
        assert_eq!(discos[1].letras, vec!['E', 'R']);
    }

    #[test]
    fn a_etiqueta_do_media_type_e_reconhecida_e_o_que_nao_se_reconhece_nao_vira_disco_fixo() {
        // Dizer "interno" do que o WMI nao classificou seria afirmar o que
        // nao se leu. Quem usa esta leitura e o `arca prepare` (PR-5), que
        // recusa os dois e da a cada um a sua frase.
        assert_eq!(
            tipo_de_midia(Some("Fixed hard disk media")),
            TipoDeMidia::DiscoFixo
        );
        assert_eq!(
            tipo_de_midia(Some("External hard disk media")),
            TipoDeMidia::DiscoExterno
        );
        assert_eq!(
            tipo_de_midia(Some("Removable Media")),
            TipoDeMidia::Removivel
        );
        for bruto in [None, Some("Alguma coisa nova"), Some("")] {
            assert_eq!(
                tipo_de_midia(bruto),
                TipoDeMidia::Desconhecido,
                "`{bruto:?}` virou outra coisa"
            );
        }
    }

    #[test]
    fn os_dois_rotulos_estao_no_mesmo_disco_fisico() {
        // A prova que fecha a pendencia de `Dispositivo::boot`.
        let discos = ler(DESTE_COMPUTADOR).unwrap();
        let com_os_dois = discos
            .iter()
            .find(|disco| disco.tem_a_letra('E') && disco.tem_a_letra('R'))
            .expect("o ARCAVAULT e o ARCABOOT no mesmo disco");

        assert_eq!(com_os_dois.indice, 1);
    }

    #[test]
    fn o_em_uso_conta_o_disco_e_nao_so_os_volumes_com_letra() {
        // O disco 0 tem quatro particoes e so o `C:` tem letra. As outras tres
        // somam ~1,3 GB que a soma por volume ignoraria — e o
        // `Win32_DiskPartition` nem enxerga a MSR.
        let discos = ler(DESTE_COMPUTADOR).unwrap();
        assert_eq!(discos[0].em_uso_bytes, 500_105_249_280 - 387_131_686_912);

        // E o numero e maior do que o "em uso no `C:`" que o `Win32_LogicalDisk`
        // daria — medido: 498_701_692_928 de tamanho.
        let so_o_volume = 498_701_692_928u64 - 387_131_686_912;
        assert!(
            discos[0].em_uso_bytes > so_o_volume,
            "contar so o volume com letra subestima"
        );
    }

    #[test]
    fn um_campo_que_falta_e_recusa_e_nao_um_valor_inventado() {
        // Zero em `tamanho_bytes` faria a regra de espaco de B-4 aprovar
        // qualquer coisa: `em uso × 0,45` daria zero, e todo dispositivo teria
        // espaco de sobra. Modelo vazio viajaria ate a linha `Disco de origem`
        // do pre-voo. Os quatro campos sao exigidos — a revisao da E6 pegou dois
        // que adivinhavam.
        let completo = r#"{"Index":0,"Model":"X","Size":1000,"Letras":["C:"],"Livre":100}"#;
        assert!(
            ler(&format!("[{completo}]")).is_ok(),
            "o completo tem de passar"
        );

        for faltando in [
            r#""Index":0,"#,
            r#""Size":1000,"#,
            r#""Livre":100"#,
            r#""Model":"X","#,
        ] {
            let sem = completo.replace(faltando, "");
            assert!(
                ler(&format!("[{sem}]")).is_err(),
                "passou sem `{faltando}`:\n{sem}"
            );
        }
    }

    // ─────────── a barra invertida, achada pela revisao da E6 ───────────

    #[test]
    fn um_modelo_com_aspa_escapada_nao_funde_dois_discos() {
        // `SAMSUNG 2.5" SSD` e um modelo plausivel, e o `ConvertTo-Json`
        // escapa a aspa. Uma aspa escapada e um numero **impar** de `"` na
        // cadeia: ignorar a barra inverte a paridade do resto do arquivo, o
        // `}` de cada objeto passa a ser lido como estando dentro de texto, e
        // dois discos se fundem num so **em silencio**.
        let json = concat!(
            r#"[{"Index":0,"Model":"SAMSUNG 2.5\" SSD","Size":1000,"#,
            r#""Letras":["C:"],"Livre":100},"#,
            r#"{"Index":1,"Model":"KGSSE100","Size":2000,"#,
            r#""Letras":["E:","R:"],"Livre":200}]"#
        );

        let discos = ler(json).expect("os dois discos se leem");

        assert_eq!(discos.len(), 2, "os dois objetos se fundiram");
        assert_eq!(discos[0].modelo, "SAMSUNG 2.5\" SSD");
        assert_eq!(discos[1].modelo, "KGSSE100");
        assert_eq!(discos[1].letras, vec!['E', 'R']);
    }

    #[test]
    fn o_disco_do_dispositivo_nao_some_por_causa_de_uma_aspa() {
        // Por que o silencio era grave: se o disco que sumisse fosse o do
        // dispositivo ARCA, a recusa que depende de saber em que disco cada
        // letra mora — C-10 — passaria sem dizer nada.
        let json = concat!(
            r#"[{"Index":0,"Model":"ACME 3\" DISK","Size":1000,"#,
            r#""Letras":["C:"],"Livre":100},"#,
            r#"{"Index":1,"Model":"PENDRIVE","Size":2000,"#,
            r#""Letras":["E:","R:"],"Livre":200}]"#
        );

        let discos = ler(json).unwrap();
        let do_dispositivo = discos
            .iter()
            .find(|disco| disco.tem_a_letra('R'))
            .expect("o disco do dispositivo continua na lista");

        assert_eq!(do_dispositivo.indice, 1);
    }

    #[test]
    fn a_barra_invertida_no_modelo_atravessa() {
        let json = r#"[{"Index":0,"Model":"A\\B","Size":1,"Letras":[],"Livre":0}]"#;
        assert_eq!(ler(json).unwrap()[0].modelo, "A\\B");
    }

    #[test]
    fn a_lista_vazia_nao_e_erro() {
        // Um computador sem disco enumeravel e absurda, e ainda assim: lista
        // vazia e uma resposta, e quem decide o que fazer com ela e o pre-voo.
        assert!(ler("[]").unwrap().is_empty());
    }

    #[test]
    fn o_modelo_com_virgula_ou_chave_nao_reparte_o_objeto() {
        // O `Model` e texto livre do fabricante. Um `{` dentro dele repartiria
        // a leitura se ela contasse chaves sem saber onde comecam as aspas.
        let json =
            r#"[{"Index":0,"Model":"AC{ME, Inc} }","Size":1000,"Letras":["C:"],"Livre":100}]"#;
        let discos = ler(json).unwrap();

        assert_eq!(discos.len(), 1, "o objeto foi repartido");
        assert_eq!(discos[0].modelo, "AC{ME, Inc} }");
        assert_eq!(discos[0].tamanho_bytes, 1000);
    }

    // ───────────────────── o `-EncodedCommand` ─────────────────────

    #[test]
    fn o_base64_de_utf16_e_o_que_o_powershell_espera() {
        // UTF-16LE, e nao UTF-8: `A` vira `41 00`, e o base64 disso e `QQA=`.
        assert_eq!(base64_de_utf16("A"), "QQA=");
        assert_eq!(base64_de_utf16("AB"), "QQBCAA==");
        assert_eq!(base64_de_utf16("ABC"), "QQBCAEMA");
        assert_eq!(base64_de_utf16(""), "");
    }

    #[test]
    fn o_base64_so_usa_o_alfabeto_e_fecha_em_multiplo_de_quatro() {
        let codificada = base64_de_utf16(CONSULTA);

        assert_eq!(codificada.len() % 4, 0);
        assert!(
            codificada
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '+' || c == '/' || c == '='),
            "saiu caractere fora do alfabeto base64"
        );
    }

    #[test]
    fn a_consulta_nao_pede_o_caminho_de_dispositivo() {
        // S-1: o `DeviceID` do `Win32_DiskDrive` e o caminho de dispositivo
        // bruto. O ARCA nao o pede — o que nao se pede nao chega.
        assert!(
            !CONSULTA.contains("DeviceID=$d.DeviceID"),
            "a consulta passou a trazer o caminho de dispositivo do disco"
        );
        assert!(CONSULTA.contains("Index=$d.Index"), "sumiu o Index");
    }

    #[test]
    fn a_consulta_silencia_o_progresso() {
        // Medido: sem isto o `-EncodedCommand` despeja 628 bytes de CLIXML no
        // stderr. Com isto o stderr sai vazio — e e o que faz um stderr nao
        // vazio querer dizer alguma coisa.
        assert!(CONSULTA.starts_with("$ProgressPreference='SilentlyContinue'"));
    }
}
