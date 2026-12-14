//! `arca list` — as imagens do dispositivo conectado (§5.4, L-1, L-2, D6).
//!
//! Este arquivo lê e nada mais. Nao escreve no dispositivo, nem log: na etapa
//! E1 o `ARCAVAULT` e so lido. O registro local em `%LOCALAPPDATA%` continua
//! valendo, porque ele nao mora no dispositivo.
//!
//! O comando inteiro pode escrever, desde a WPC-668: antes dele, como antes de
//! todo comando menos o `prepare`, [`crate::app::executar`] colhe o job que
//! outro computador deixou e devolve a ordem permanente que este deve (ver
//! [`crate::colheita`]).

use crate::app::Contexto;
use crate::computador::{Dono, Donos, Grupo};
use crate::dispositivo;
use crate::erro::Resultado;
use crate::formato;
use crate::imagens::{self, Pasta};
use std::path::Path;

/// Espacos entre a coluna do nome e a da data, como no §5.4.
const SEPARACAO: usize = 3;

/// O recuo da linha da descricao (L-3), sob a linha da imagem.
///
/// Fixo, e nao alinhado com a coluna do nome: a coluna acompanha o nome mais
/// longo do dispositivo, e a descricao comecaria num lugar diferente a cada
/// listagem — inclusive na mesma imagem, depois de a vizinha ser renomeada.
const RECUO_DA_DESCRICAO: &str = "      ";

/// Onde a linha da descricao quebra, recuo incluido.
///
/// A descricao chega de [`crate::imagens::interpretar_descricao`] como **uma
/// frase so**, de ate 300 caracteres — quem decide onde ela quebra e esta
/// tela, e nunca o arquivo que alguem digitou num bloco de notas. Sobram 70
/// caracteres por linha depois do recuo, e uma descricao no limite ocupa
/// cinco.
pub const LARGURA: usize = 76;

/// Se a listagem mostra a descricao de cada pasta (L-3).
///
/// Um enum, e nao um `bool`, porque esta funcao tem quatro chamadores e tres
/// deles dizem "nao": o `arca resultado` e o `arca status` reusam a listagem
/// em vez de formatar as imagens de novo, e a descricao nao e diagnostico —
/// e do `arca list`. Num `montar(&pastas, livre, false)` nao ha como ver o
/// que e falso.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Descricoes {
    Mostrar,
    Omitir,
}

pub fn executar(contexto: &Contexto) -> Resultado<()> {
    print!("{}", montar_a_listagem(contexto)?);
    Ok(())
}

/// O comando inteiro menos o `print!`: separado para que o caminho WMI →
/// donos → grupos → tela tenha teste com os duplos, e nao so cada peca
/// sozinha (WPC-666).
fn montar_a_listagem(contexto: &Contexto) -> Resultado<String> {
    let dispositivo = dispositivo::encontrar(contexto.discos)?;
    let raiz = dispositivo.raiz_do_vault()?;

    let pastas = imagens::enumerar(contexto.arquivos, &raiz)?;

    // Uma consulta ao WMI, so para saber qual grupo e `(este computador)`.
    // Falhar e erro, e nao listagem sem esse grupo: "o WMI nao respondeu"
    // calado viraria "este computador nao tem imagem aqui" (WPC-666).
    let do_windows = contexto.sistema.computador()?;
    let donos = Donos::ler(contexto.arquivos, &raiz, &do_windows)?;

    let imagens = pastas.iter().filter(|pasta| pasta.e_imagem()).count();
    contexto.registro.info(format!(
        "list em {} · {imagens} imagem(ns) · {} residuo(s)",
        raiz.display(),
        pastas.len() - imagens
    ));

    Ok(montar_por_computador(
        &donos.agrupar(pastas),
        dispositivo.vault.livre_bytes,
        Descricoes::Mostrar,
    ))
}

/// A saida do `arca list` desde a WPC-666: as pastas agrupadas por
/// computador, e o espaco livre uma vez so, no fim.
///
/// O espaco e um so porque o `ARCAVAULT` e um so (ADR-0030): quem vai gravar
/// a proxima imagem precisa ver tudo o que o ocupa, e nao so o que e dele.
pub fn montar_por_computador(grupos: &[Grupo], livre_bytes: u64, descricoes: Descricoes) -> String {
    let corpo = if grupos.is_empty() {
        None
    } else {
        Some(montar_os_grupos(grupos, descricoes, ""))
    };
    // Uma linha em branco entre o cabecalho e o primeiro titulo de grupo.
    moldura(corpo, "\n", livre_bytes)
}

/// O que as duas listagens tem em comum: o cabecalho, a frase do dispositivo
/// vazio e o espaco livre no fim.
///
/// Um lugar so porque a frase do dispositivo vazio e a linha do espaco livre
/// foram escritas duas vezes ate a WPC-656, e mudar uma sem a outra deixaria o
/// `arca list` e o `arca status` dizendo a mesma coisa com palavras
/// diferentes. `corpo` e `None` quando nao ha pasta nenhuma; `separador` e o
/// que vem entre o cabecalho e o corpo.
fn moldura(corpo: Option<String>, separador: &str, livre_bytes: u64) -> String {
    let mut saida = match corpo {
        None => format!("Nenhuma imagem em {}.\n", dispositivo::ARCAVAULT),
        Some(corpo) => format!("Imagens em {}:\n{separador}{corpo}", dispositivo::ARCAVAULT),
    };
    saida.push_str(&format!("\n{} livres\n", formato::gigabytes(livre_bytes)));
    saida
}

/// So os grupos, um titulo por computador e uma linha por pasta, separados
/// por uma linha em branco. E o que o aviso do `arca prepare` reusa: preparar
/// por cima apaga as imagens de todos os computadores, e a tela tem de
/// mostra-las como o `arca list` as mostra.
///
/// A coluna da data e uma so para todos os grupos, e nao uma por grupo: com
/// uma por grupo, as datas de dois computadores ficariam em colunas
/// diferentes na mesma tela.
///
/// `recuo` vai na frente de toda linha que tem texto, a das descricoes
/// inclusive, e nunca na linha em branco entre dois grupos. O `arca list`
/// passa `""`; o aviso do `arca prepare` passa o dele, e deixa de recuar o
/// texto pronto linha a linha do lado de la (WPC-656).
pub fn montar_os_grupos(grupos: &[Grupo], descricoes: Descricoes, recuo: &str) -> String {
    let coluna = coluna_do_nome(grupos.iter().flat_map(|grupo| &grupo.pastas));

    grupos
        .iter()
        .map(|grupo| {
            let mut bloco = format!("{recuo}{}:\n", titulo(&grupo.dono));
            for pasta in &grupo.pastas {
                bloco.push_str(&linha_da_pasta(pasta, coluna, descricoes, recuo));
            }
            bloco
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// O titulo de um grupo.
///
/// O grupo sem dono conhecido junta a imagem sem `Info-dmi.txt` legivel e a
/// de um computador que o dispositivo nao conhece, e diz so isso: o
/// dispositivo nao sabe de quem ela e. Nao mostrar o numero da placa e
/// decisao — e um UUID de 36 caracteres que ninguem reconhece de relance, e o
/// `Info-dmi.txt` esta na pasta para quem quiser olhar.
fn titulo(dono: &Dono) -> String {
    match dono {
        Dono::Este(nome) => format!("{nome} (este computador)"),
        Dono::Outro(nome) => nome.to_string(),
        Dono::Desconhecido => "Computador desconhecido".to_string(),
    }
}

/// A listagem do `arca resultado` e do `arca status`: a do `arca list`, sem a
/// descricao de cada imagem.
///
/// Agrupada desde a WPC-727 (13/12/2026). Ate ali as duas telas reusavam a
/// listagem sem grupos, e o `arca resultado` deste computador mostrava a
/// imagem do computador do trabalho na mesma lista que as dele, sem dizer de
/// quem era cada uma. Sem a descricao por decisao do usuario: as duas sao
/// telas de diagnostico, e a descricao e do `arca list`.
///
/// `donos` e `None` quando nao deu para saber quem e este computador — ver
/// [`donos_do_diagnostico`]. As imagens saem entao num bloco so, sob o
/// titulo `SEM_DONOS`, e nao em grupos sem `(este computador)`: esses
/// diriam, calados, que este computador nao tem imagem no dispositivo, que e o
/// que a WPC-666 recusou no `arca list`.
pub fn montar_no_diagnostico(pastas: &[Pasta], donos: Option<&Donos>, livre_bytes: u64) -> String {
    match donos {
        Some(donos) => montar_por_computador(
            &donos.agrupar(pastas.to_vec()),
            livre_bytes,
            Descricoes::Omitir,
        ),
        None => {
            let corpo = (!pastas.is_empty()).then(|| {
                let coluna = coluna_do_nome(pastas);
                let linhas: String = pastas
                    .iter()
                    .map(|pasta| linha_da_pasta(pasta, coluna, Descricoes::Omitir, ""))
                    .collect();
                format!("{SEM_DONOS}:\n{linhas}")
            });
            moldura(corpo, "\n", livre_bytes)
        }
    }
}

/// O titulo do bloco unico de quando nao deu para saber de quem e cada imagem.
///
/// No lugar em que os grupos estariam, e com a forma de um titulo de grupo,
/// para que a falta deles nao passe calada. A primeira versao da WPC-727 so
/// voltava a lista sem grupos e deixava o motivo no `arca.log`, e quem olhava
/// a tela nao tinha como saber que algo tinha falhado: o usuario pediu a
/// linha em 13/12/2026. Sem o motivo, que e tecnico e mora no log: a tela diz
/// o que aconteceu, e nenhuma tela do ARCA manda alguem abrir o `arca.log`.
const SEM_DONOS: &str = "Nao deu para saber de qual computador e cada imagem";

/// Quem e quem no dispositivo, para a listagem do `arca resultado` e do
/// `arca status`; `None`, e um aviso no `arca.log`, quando o WMI nao responde
/// ou os nomes do dispositivo nao se deixam lê.
///
/// No `arca list` essa falha e erro (WPC-666), e aqui nao pode ser: o
/// `arca resultado` ja desarmou e leu o desfecho quando chega a listagem, e
/// perder a tela por causa dos grupos seria repetir a WPC-699, em que a falha
/// da ordem de boot engolia a tela inteira. O `arca status` e o comando que se
/// roda quando algo nao esta como se esperava, e tambem nao pode calar o resto
/// por isso. A lista sai num bloco so, que diz isso no titulo, e o motivo
/// fica no log (WPC-727).
pub fn donos_do_diagnostico(contexto: &Contexto, raiz_do_vault: &Path) -> Option<Donos> {
    let donos = contexto
        .sistema
        .computador()
        .and_then(|do_windows| Donos::ler(contexto.arquivos, raiz_do_vault, &do_windows));
    match donos {
        Ok(donos) => Some(donos),
        Err(erro) => {
            contexto.registro.aviso(format!(
                "as imagens saem sem os grupos por computador: {erro}"
            ));
            None
        }
    }
}

/// A saida do §5.4 sem grupos: uma linha por pasta, a descricao de quem tiver
/// uma, e o espaco livre no fim.
///
/// Desde a WPC-727 nenhuma tela a usa: o `arca resultado` e o `arca status`
/// passaram a [`montar_no_diagnostico`]. Ficou para os testes da forma da
/// linha, e sai na limpeza da WPC-728.
pub fn montar(pastas: &[Pasta], livre_bytes: u64, descricoes: Descricoes) -> String {
    let corpo = if pastas.is_empty() {
        None
    } else {
        let coluna = coluna_do_nome(pastas);
        Some(
            pastas
                .iter()
                .map(|pasta| linha_da_pasta(pasta, coluna, descricoes, ""))
                .collect(),
        )
    };
    moldura(corpo, "", livre_bytes)
}

/// Onde a data comeca: o nome mais longo e a [`SEPARACAO`].
///
/// Recebe qualquer sequencia de pastas porque a listagem agrupada a mede
/// sobre todos os grupos juntos, e a sem grupos sobre a lista inteira.
fn coluna_do_nome<'a>(pastas: impl IntoIterator<Item = &'a Pasta>) -> usize {
    pastas
        .into_iter()
        .map(|pasta| pasta.nome.chars().count())
        .max()
        .unwrap_or(0)
        + SEPARACAO
}

/// A linha de uma pasta, e as da descricao dela quando se mostra.
///
/// Uma funcao so para as duas listagens, com e sem grupos: o `arca list` e o
/// `arca status` nao podem mostrar a mesma imagem com linhas diferentes.
fn linha_da_pasta(pasta: &Pasta, coluna: usize, descricoes: Descricoes, recuo: &str) -> String {
    // O preenchimento e contado a mao: `{:<n$}` conta bytes, e um nome com
    // acento sairia desalinhado.
    let preenchimento = " ".repeat(coluna - pasta.nome.chars().count());
    let mut saida = format!(
        "{recuo}  {}{preenchimento}{} · {} · {}\n",
        pasta.nome,
        formato::dia_e_mes(pasta.modificado_em),
        formato::tamanho(pasta.tamanho_bytes),
        pasta.especie.parecer(),
    );

    if descricoes == Descricoes::Mostrar {
        if let Some(descricao) = &pasta.descricao {
            for linha in quebrar(descricao) {
                saida.push_str(&format!("{recuo}{RECUO_DA_DESCRICAO}{linha}\n"));
            }
        }
    }
    saida
}

/// A frase da descricao repartida em linhas que cabem em [`LARGURA`].
///
/// Conta caracteres e nao bytes, pela mesma razao que a coluna do nome ja
/// contava: uma descricao em portugues tem mais bytes do que caracteres, e
/// medir por byte quebraria a linha cedo demais — em cima de um acento.
///
/// Uma palavra maior que a largura fica sozinha e passa do limite, de
/// proposito: parti-la esconderia o que ela e, e o unico jeito de aparecer
/// uma dessas e alguem ter digitado um caminho ou uma URL — justamente o que
/// se quer poder copiar inteiro.
///
/// `split_whitespace` e nao `split(' ')`: hoje a frase chega de
/// [`crate::imagens::interpretar_descricao`] com espacos ja colapsados, mas
/// essa invariante mora em outro modulo e nada aqui a cobra. Um espaco duplo
/// que chegasse por outro caminho sairia como espaco solto no fim de uma
/// linha, e a diferenca entre os dois primitivos e nenhuma para a frase
/// normalizada.
fn quebrar(frase: &str) -> Vec<String> {
    let cabe = LARGURA - RECUO_DA_DESCRICAO.len();
    let mut linhas = Vec::new();
    let mut atual = String::new();

    for palavra in frase.split_whitespace() {
        let com_a_palavra = atual.chars().count() + 1 + palavra.chars().count();
        if !atual.is_empty() && com_a_palavra > cabe {
            linhas.push(std::mem::take(&mut atual));
        }
        if !atual.is_empty() {
            atual.push(' ');
        }
        atual.push_str(palavra);
    }

    if !atual.is_empty() {
        linhas.push(atual);
    }
    linhas
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::computador::Donos;
    use crate::duplos::{
        PLACA_DO_NOTE, PLACA_DO_WPC, com_descricao, computador_apresentado, da_placa, datada,
        info_dmi, pasta_de_imagem, pasta_de_residuo, placa_do_wpc,
    };
    use crate::imagens::Veredito;

    fn imagem(nome: &str, dia: &str, tamanho_bytes: u64, veredito: Option<Veredito>) -> Pasta {
        datada(pasta_de_imagem(nome, tamanho_bytes, veredito), dia)
    }

    fn residuo(nome: &str, dia: &str, tamanho_bytes: u64) -> Pasta {
        datada(pasta_de_residuo(nome, tamanho_bytes), dia)
    }

    fn apps_descrita() -> Vec<Pasta> {
        vec![com_descricao(
            imagem(
                "2026-08-22_Apps",
                "2026-08-22T09:14:02",
                38_823_623_035,
                Some(Veredito::Aprovada),
            ),
            "Depois do Office e do Visual Studio.",
        )]
    }

    // ─────────────────────── agrupada por computador ───────────────────────

    /// O exemplo da WPC-657 visto do `WPC`: duas imagens dele, duas do
    /// `NOTE-TRABALHO`, uma sem `Info-dmi.txt` e um residuo do `NOTE`.
    fn grupos_vistos_do_wpc() -> Vec<Grupo> {
        let (donos, pastas) = vistas_do_wpc();
        donos.agrupar(pastas)
    }

    /// O mesmo exemplo antes de agrupar: quem e quem, e as pastas na ordem da
    /// enumeracao.
    fn vistas_do_wpc() -> (Donos, Vec<Pasta>) {
        let donos = Donos::novo(
            Some(placa_do_wpc()),
            vec![
                computador_apresentado(PLACA_DO_WPC, "WPC"),
                computador_apresentado(PLACA_DO_NOTE, "NOTE-TRABALHO"),
            ],
        );
        let pastas = vec![
            da_placa(
                imagem(
                    "2026-08-21_WindowsCompleto",
                    "2026-08-21T12:56:31",
                    38_823_623_035,
                    Some(Veredito::Aprovada),
                ),
                PLACA_DO_WPC,
            ),
            da_placa(
                imagem(
                    "2026-08-22_Apps",
                    "2026-08-22T09:14:02",
                    42_627_878_912,
                    Some(Veredito::Aprovada),
                ),
                PLACA_DO_WPC,
            ),
            imagem(
                "2026-08-30_Antiga",
                "2026-08-30T22:01:00",
                32_212_254_720,
                None,
            ),
            da_placa(
                imagem(
                    "2026-09-03_Trabalho",
                    "2026-09-03T19:30:00",
                    21_474_836_480,
                    Some(Veredito::Aprovada),
                ),
                PLACA_DO_NOTE,
            ),
            da_placa(
                residuo("2026-09-10_Interrompido", "2026-09-10T20:02:00", 512),
                PLACA_DO_NOTE,
            ),
        ];
        (donos, pastas)
    }

    // ─────────────────── o comando inteiro, com os duplos ───────────────────

    /// O `ARCAVAULT` em `E:` com o exemplo da WPC-657: o `WPC` e o
    /// `NOTE-TRABALHO` apresentados, duas imagens de cada e uma sem
    /// `Info-dmi.txt`.
    fn vault_de_dois_computadores() -> crate::duplos::ArquivosEmMemoria {
        let mut arquivos = crate::duplos::ArquivosEmMemoria::novo()
            .com(crate::duplos::NOME_DO_WPC_NO_DISPOSITIVO, "WPC\n")
            .com(
                format!(r"E:\ARCA-LOGS\sondagem-{PLACA_DO_NOTE}\computador.txt"),
                "NOTE-TRABALHO\n",
            );
        for (imagem, placa) in [
            ("2026-08-21_WindowsCompleto", Some(PLACA_DO_WPC)),
            ("2026-08-22_Apps", Some(PLACA_DO_WPC)),
            ("2026-08-30_Antiga", None),
            ("2026-09-03_Trabalho", Some(PLACA_DO_NOTE)),
            ("2026-09-17_Trabalho", Some(PLACA_DO_NOTE)),
        ] {
            arquivos = arquivos.com(format!(r"E:\{imagem}\MD5SUMS"), "abc");
            if let Some(placa) = placa {
                arquivos = arquivos.com(format!(r"E:\{imagem}\Info-dmi.txt"), &info_dmi(placa));
            }
        }
        arquivos
    }

    /// A listagem que o comando monta, no computador que o WMI de mentira
    /// responde.
    fn listar_em(sistema: crate::duplos::SistemaDeMentira) -> Resultado<String> {
        com_o_vault_de_dois_computadores(sistema, montar_a_listagem)
    }

    /// `fazer` com um [`Contexto`] sobre o [`vault_de_dois_computadores`], no
    /// computador que o WMI de mentira responde.
    fn com_o_vault_de_dois_computadores<T>(
        sistema: crate::duplos::SistemaDeMentira,
        fazer: impl FnOnce(&Contexto) -> T,
    ) -> T {
        use crate::duplos::{
            ConsoleDeMentira, DiscosDeMentira, EntropiaDeMentira, FirmwareDeMentira,
            ParticionadorDeMentira, RelogioParado,
        };
        let registro = crate::registro::Registro::em(
            std::env::temp_dir().join(format!(
                "arca-list-{}-{:?}",
                std::process::id(),
                std::thread::current().id()
            )),
            Box::new(crate::adaptadores::RelogioDoSistema),
        );
        let arquivos = vault_de_dois_computadores();
        let contexto = Contexto {
            dry_run: false,
            registro: &registro,
            firmware: &FirmwareDeMentira::novo(),
            discos: &DiscosDeMentira::com_dispositivo(),
            arquivos: &arquivos,
            relogio: &RelogioParado::em("2026-09-20T10:00:00"),
            sistema: &sistema,
            entropia: &EntropiaDeMentira::com(&[0; 8]),
            console: &ConsoleDeMentira::mudo(),
            particionador: &ParticionadorDeMentira::desta_mesa(),
        };
        let saida = fazer(&contexto);
        let _ = std::fs::remove_dir_all(registro.caminho().parent().unwrap());
        saida
    }

    /// Os titulos dos grupos e, sob cada um, os nomes das pastas.
    fn grupos_na_tela(saida: &str) -> Vec<(String, Vec<String>)> {
        let mut grupos: Vec<(String, Vec<String>)> = Vec::new();
        for linha in saida.lines().skip(1) {
            if let Some(titulo) = linha.strip_suffix(':') {
                grupos.push((titulo.to_string(), Vec::new()));
            } else if let Some(nome) = linha.strip_prefix("  ") {
                let nome = nome.split_whitespace().next().unwrap().to_string();
                grupos.last_mut().expect("pasta fora de grupo").1.push(nome);
            }
        }
        grupos
    }

    #[test]
    fn no_wpc_o_arca_list_mostra_as_imagens_de_todos_agrupadas() {
        let saida = listar_em(crate::duplos::SistemaDeMentira::novo()).unwrap();

        assert_eq!(
            grupos_na_tela(&saida),
            vec![
                (
                    "WPC (este computador)".to_string(),
                    vec![
                        "2026-08-21_WindowsCompleto".to_string(),
                        "2026-08-22_Apps".to_string()
                    ]
                ),
                (
                    "NOTE-TRABALHO".to_string(),
                    vec![
                        "2026-09-03_Trabalho".to_string(),
                        "2026-09-17_Trabalho".to_string()
                    ]
                ),
                (
                    "Computador desconhecido".to_string(),
                    vec!["2026-08-30_Antiga".to_string()]
                ),
            ],
            "{saida}"
        );
        assert_eq!(saida.matches("livres").count(), 1, "{saida}");
        assert!(saida.ends_with(" livres\n"), "{saida}");
    }

    #[test]
    fn no_note_o_grupo_dele_vem_primeiro() {
        let saida = listar_em(
            crate::duplos::SistemaDeMentira::novo().no_computador(PLACA_DO_NOTE, "NOTEBOOK-01"),
        )
        .unwrap();

        let titulos: Vec<String> = grupos_na_tela(&saida)
            .into_iter()
            .map(|(titulo, _)| titulo)
            .collect();
        assert_eq!(
            titulos,
            vec![
                "NOTE-TRABALHO (este computador)",
                "WPC",
                "Computador desconhecido"
            ],
            "{saida}"
        );
    }

    #[test]
    fn o_wmi_que_nao_responde_e_erro_e_nao_listagem_sem_este_computador() {
        let mut sistema = crate::duplos::SistemaDeMentira::novo();
        sistema.computador = Err(crate::erro::Erro::FirmwareIlegivel { alvo: "wmi" });

        assert!(listar_em(sistema).is_err());
    }

    // ──────────── a listagem do `arca resultado` e do `arca status` ────────────

    #[test]
    fn no_diagnostico_as_imagens_saem_agrupadas_como_no_arca_list() {
        // WPC-727: o `arca resultado` deste computador mostrava as imagens do
        // computador do trabalho misturadas com as dele.
        let (donos, pastas) = vistas_do_wpc();

        assert_eq!(
            montar_no_diagnostico(&pastas, Some(&donos), 196_400_000_000),
            "Imagens em ARCAVAULT:\n\
             \n\
             WPC (este computador):\n\
             \x20 2026-08-21_WindowsCompleto   21/08 · 36,2 GB · aprovada\n\
             \x20 2026-08-22_Apps              22/08 · 39,7 GB · aprovada\n\
             \n\
             NOTE-TRABALHO:\n\
             \x20 2026-09-03_Trabalho          03/09 · 20,0 GB · aprovada\n\
             \x20 2026-09-10_Interrompido      10/09 · 512 B · residuo\n\
             \n\
             Computador desconhecido:\n\
             \x20 2026-08-30_Antiga            30/08 · 30,0 GB · sem veredito\n\
             \n\
             183 GB livres\n"
        );
    }

    #[test]
    fn no_diagnostico_a_descricao_continua_de_fora() {
        // Decidido na WPC-727: os grupos entram, a descricao (L-3) nao.
        let donos = Donos::novo(
            Some(placa_do_wpc()),
            vec![computador_apresentado(PLACA_DO_WPC, "WPC")],
        );
        let pastas: Vec<Pasta> = apps_descrita()
            .into_iter()
            .map(|pasta| da_placa(pasta, PLACA_DO_WPC))
            .collect();

        assert_eq!(
            montar_no_diagnostico(&pastas, Some(&donos), 196_400_000_000),
            "Imagens em ARCAVAULT:\n\
             \n\
             WPC (este computador):\n\
             \x20 2026-08-22_Apps   22/08 · 36,2 GB · aprovada\n\
             \n\
             183 GB livres\n"
        );
    }

    #[test]
    fn sem_saber_os_donos_o_diagnostico_diz_isso_no_lugar_dos_grupos() {
        // O WMI que nao respondeu: as imagens numa lista so, sob um titulo
        // que diz por que nao ha grupos, e nao grupos sem `(este computador)`,
        // que diriam calados que este computador nao tem imagem no
        // dispositivo. Sem o titulo, a lista sem grupos tambem calava a
        // falha — pedido do usuario em 13/12/2026 (WPC-727).
        let (_, pastas) = vistas_do_wpc();

        assert_eq!(
            montar_no_diagnostico(&pastas, None, 196_400_000_000),
            "Imagens em ARCAVAULT:\n\
             \n\
             Nao deu para saber de qual computador e cada imagem:\n\
             \x20 2026-08-21_WindowsCompleto   21/08 · 36,2 GB · aprovada\n\
             \x20 2026-08-22_Apps              22/08 · 39,7 GB · aprovada\n\
             \x20 2026-08-30_Antiga            30/08 · 30,0 GB · sem veredito\n\
             \x20 2026-09-03_Trabalho          03/09 · 20,0 GB · aprovada\n\
             \x20 2026-09-10_Interrompido      10/09 · 512 B · residuo\n\
             \n\
             183 GB livres\n"
        );
    }

    #[test]
    fn sem_imagem_nao_ha_o_que_separar_nem_o_que_avisar() {
        assert_eq!(
            montar_no_diagnostico(&[], None, 196_400_000_000),
            "Nenhuma imagem em ARCAVAULT.\n\n183 GB livres\n"
        );
    }

    #[test]
    fn o_diagnostico_sabe_quem_e_este_computador_pelo_wmi() {
        let donos = com_o_vault_de_dois_computadores(
            crate::duplos::SistemaDeMentira::novo().no_computador(PLACA_DO_NOTE, "NOTEBOOK-01"),
            |contexto| donos_do_diagnostico(contexto, std::path::Path::new(r"E:\")),
        );

        assert_eq!(
            donos
                .as_ref()
                .and_then(Donos::nome_deste)
                .map(|nome| nome.como_texto()),
            Some("NOTE-TRABALHO")
        );
    }

    #[test]
    fn o_wmi_que_nao_responde_nao_derruba_a_tela_do_diagnostico() {
        // No `arca resultado` a tela do desfecho tem de sair mesmo assim
        // (WPC-699); no `arca list` o mesmo WMI e erro.
        let mut sistema = crate::duplos::SistemaDeMentira::novo();
        sistema.computador = Err(crate::erro::Erro::FirmwareIlegivel { alvo: "wmi" });

        let donos = com_o_vault_de_dois_computadores(sistema, |contexto| {
            donos_do_diagnostico(contexto, std::path::Path::new(r"E:\"))
        });
        assert_eq!(donos, None);
    }

    #[test]
    fn o_arca_list_agrupa_por_computador_com_este_primeiro() {
        assert_eq!(
            montar_por_computador(
                &grupos_vistos_do_wpc(),
                196_400_000_000,
                Descricoes::Mostrar
            ),
            "Imagens em ARCAVAULT:\n\
             \n\
             WPC (este computador):\n\
             \x20 2026-08-21_WindowsCompleto   21/08 · 36,2 GB · aprovada\n\
             \x20 2026-08-22_Apps              22/08 · 39,7 GB · aprovada\n\
             \n\
             NOTE-TRABALHO:\n\
             \x20 2026-09-03_Trabalho          03/09 · 20,0 GB · aprovada\n\
             \x20 2026-09-10_Interrompido      10/09 · 512 B · residuo\n\
             \n\
             Computador desconhecido:\n\
             \x20 2026-08-30_Antiga            30/08 · 30,0 GB · sem veredito\n\
             \n\
             183 GB livres\n"
        );
    }

    #[test]
    fn a_descricao_continua_sob_a_imagem_dentro_do_grupo() {
        let donos = Donos::novo(
            Some(placa_do_wpc()),
            vec![computador_apresentado(PLACA_DO_WPC, "WPC")],
        );
        let grupos = donos.agrupar(
            apps_descrita()
                .into_iter()
                .map(|pasta| da_placa(pasta, PLACA_DO_WPC))
                .collect(),
        );

        assert_eq!(
            montar_por_computador(&grupos, 196_400_000_000, Descricoes::Mostrar),
            "Imagens em ARCAVAULT:\n\
             \n\
             WPC (este computador):\n\
             \x20 2026-08-22_Apps   22/08 · 36,2 GB · aprovada\n\
             \x20     Depois do Office e do Visual Studio.\n\
             \n\
             183 GB livres\n"
        );
    }

    #[test]
    fn o_dispositivo_vazio_continua_dizendo_que_esta_vazio() {
        assert_eq!(
            montar_por_computador(&[], 196_400_000_000, Descricoes::Mostrar),
            "Nenhuma imagem em ARCAVAULT.\n\n183 GB livres\n"
        );
    }

    #[test]
    fn o_espaco_livre_aparece_uma_vez_so_no_fim() {
        let saida = montar_por_computador(
            &grupos_vistos_do_wpc(),
            196_400_000_000,
            Descricoes::Mostrar,
        );
        assert_eq!(saida.matches("livres").count(), 1, "{saida}");
        assert!(saida.ends_with("\n183 GB livres\n"), "{saida}");
    }

    #[test]
    fn a_coluna_das_datas_e_a_mesma_em_todos_os_grupos() {
        let saida = montar_por_computador(&grupos_vistos_do_wpc(), 0, Descricoes::Mostrar);
        let colunas: Vec<usize> = saida
            .lines()
            .filter(|linha| linha.starts_with("  "))
            .map(|linha| linha.find(" · ").unwrap() - 5)
            .collect();

        assert_eq!(colunas.len(), 5, "{saida}");
        assert!(
            colunas.iter().all(|coluna| *coluna == colunas[0]),
            "{saida}"
        );
    }

    #[test]
    fn a_descricao_aparece_sob_a_imagem_no_arca_list() {
        assert_eq!(
            montar(&apps_descrita(), 196_400_000_000, Descricoes::Mostrar),
            "Imagens em ARCAVAULT:\n\
             \x20 2026-08-22_Apps   22/08 · 36,2 GB · aprovada\n\
             \x20     Depois do Office e do Visual Studio.\n\
             \n\
             183 GB livres\n"
        );
    }

    #[test]
    fn as_telas_que_reusam_a_listagem_nao_ganham_a_descricao() {
        // `arca resultado` e `arca status` reusam esta funcao em vez de
        // formatar as imagens de novo, e as duas sao telas de diagnostico que
        // este projeto vem encurtando. A descricao e do `arca list`, e o
        // parametro existe para que isso seja escolha e nao efeito colateral.
        assert_eq!(
            montar(&apps_descrita(), 196_400_000_000, Descricoes::Omitir),
            "Imagens em ARCAVAULT:\n\
             \x20 2026-08-22_Apps   22/08 · 36,2 GB · aprovada\n\
             \n\
             183 GB livres\n"
        );
    }

    #[test]
    fn imagem_sem_descricao_continua_uma_linha_so() {
        // O caso de toda imagem gravada antes de 27/08/2026: sem o arquivo, a
        // listagem e byte a byte a que sempre foi.
        let pastas = vec![imagem(
            "2026-08-22_Apps",
            "2026-08-22T09:14:02",
            38_823_623_035,
            Some(Veredito::Aprovada),
        )];

        assert_eq!(
            montar(&pastas, 196_400_000_000, Descricoes::Mostrar),
            montar(&pastas, 196_400_000_000, Descricoes::Omitir)
        );
    }

    #[test]
    fn a_descricao_longa_quebra_em_linhas_recuadas() {
        // Ela vem de `interpretar_descricao` como **uma frase so**, de ate 300
        // caracteres. Quem decide onde a linha quebra e esta tela, e nao o
        // arquivo que alguem digitou.
        let pastas = vec![com_descricao(
            imagem("2026-08-22_Apps", "2026-08-22T09:14:02", 1024, None),
            "palavra ".repeat(20).trim(),
        )];

        let saida = montar(&pastas, 0, Descricoes::Mostrar);
        let linhas: Vec<&str> = saida
            .lines()
            .filter(|linha| linha.contains("palavra"))
            .collect();

        assert!(linhas.len() > 1, "a frase tinha de quebrar: {linhas:?}");
        assert!(
            linhas
                .iter()
                .all(|linha| linha.starts_with(RECUO_DA_DESCRICAO)),
            "toda linha da descricao e recuada: {linhas:?}"
        );
        assert!(
            linhas.iter().all(|linha| linha.chars().count() <= LARGURA),
            "nenhuma passa da largura: {linhas:?}"
        );
    }

    #[test]
    fn uma_palavra_maior_que_a_largura_nao_some_nem_trava() {
        let pastas = vec![com_descricao(
            imagem("2026-08-22_Apps", "2026-08-22T09:14:02", 1024, None),
            &"x".repeat(LARGURA * 2),
        )];

        let saida = montar(&pastas, 0, Descricoes::Mostrar);
        assert!(saida.contains(&"x".repeat(LARGURA * 2)));
    }

    #[test]
    fn a_saida_e_a_do_paragrafo_5_4_do_prd() {
        let pastas = vec![
            imagem(
                "2026-08-21_WindowsCompleto",
                "2026-08-21T12:56:31",
                38_823_623_035,
                Some(Veredito::Aprovada),
            ),
            imagem(
                "2026-08-22_Apps",
                "2026-08-22T09:14:02",
                38_823_623_035,
                Some(Veredito::Aprovada),
            ),
        ];

        assert_eq!(
            montar(&pastas, 196_400_000_000, Descricoes::Mostrar),
            "Imagens em ARCAVAULT:\n\
             \x20 2026-08-21_WindowsCompleto   21/08 · 36,2 GB · aprovada\n\
             \x20 2026-08-22_Apps              22/08 · 36,2 GB · aprovada\n\
             \n\
             183 GB livres\n"
        );
    }

    #[test]
    fn residuo_aparece_marcado_como_residuo() {
        // L-2: pasta sem MD5SUMS aparece como residuo, nunca como imagem.
        let pastas = vec![residuo(
            "2026-08-22_Interrompido",
            "2026-08-22T03:11:00",
            512,
        )];

        assert!(
            montar(&pastas, 0, Descricoes::Mostrar)
                .contains("2026-08-22_Interrompido   22/08 · 512 B · residuo")
        );
    }

    #[test]
    fn imagem_sem_check_log_diz_que_nao_ha_veredito() {
        let pastas = vec![imagem("2026-08-22_Apps", "2026-08-22T09:14:02", 1024, None)];
        assert!(montar(&pastas, 0, Descricoes::Mostrar).contains("· sem veredito"));
    }

    #[test]
    fn imagem_reprovada_aparece_reprovada() {
        // Em maiuscula, como na lista do `arca restore` e nas telas do
        // `arca resultado` e do `arca verify`: a reprovacao e o unico parecer
        // que pede atencao. Ate 10/12/2026 (WPC-704) esta lista dizia
        // `reprovada`, de uma copia da funcao que tinha divergido da outra.
        let pastas = vec![imagem(
            "2026-08-22_Apps",
            "2026-08-22T09:14:02",
            1024,
            Some(Veredito::Reprovada),
        )];
        assert!(montar(&pastas, 0, Descricoes::Mostrar).contains("· REPROVADA"));
    }

    #[test]
    fn vault_vazio_diz_que_esta_vazio_e_ainda_mostra_o_espaco() {
        // Nenhuma linha e silencio (§5.5).
        assert_eq!(
            montar(&[], 196_400_000_000, Descricoes::Mostrar),
            "Nenhuma imagem em ARCAVAULT.\n\n183 GB livres\n"
        );
    }

    #[test]
    fn a_coluna_acompanha_o_nome_mais_longo() {
        let pastas = vec![
            imagem("curto", "2026-08-22T09:14:02", 1024, None),
            imagem(
                "um_nome_bem_mais_longo_que_o_outro",
                "2026-08-22T09:14:02",
                1024,
                None,
            ),
        ];

        let saida = montar(&pastas, 0, Descricoes::Mostrar);
        let colunas: Vec<usize> = saida
            .lines()
            .filter(|linha| linha.contains("22/08"))
            .map(|linha| linha.find("22/08").unwrap())
            .collect();

        assert_eq!(colunas.len(), 2);
        assert_eq!(colunas[0], colunas[1], "as datas tem de ficar alinhadas");
    }
}
