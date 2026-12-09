//! O pre-voo: tudo que o §5.2 mostra **antes** da confirmacao digitada.
//!
//! Cobre B-2, B-3, B-4, B-5 e B-6. Termina antes de armar, de proposito:
//! confirmar e armar sao a E7, e um pre-voo que armasse aqui pularia o que o
//! plano poe entre os dois.
//!
//! # O que este modulo julga, e o que ele so relata
//!
//! Tres coisas **recusam**: nome invalido (B-2), nome ja usado inclusive por
//! residuo (B-3), e espaco abaixo do minimo (B-4). Duas coisas so **relatam**:
//! a Inicializacao Rapida (B-5) e o `chkdsk` (B-6).
//!
//! A divisao nao e arbitraria. As tres primeiras dizem que a operacao **nao
//! pode** acontecer como pedida; as duas ultimas dizem que ela pode acontecer
//! e o usuario devia fazer alguma coisa antes. B-5 e B-6 usam a palavra
//! "oferecer", e aqui oferecer e **dizer o comando e o que ele custa** — o
//! ARCA nao roda nenhum dos dois. O §5.2 mostra as duas como linha de status,
//! sem pergunta, e e assim que elas saem.
//!
//! Isso vale ser dito porque parece uma omissao e nao e: `powercfg /h off`
//! desliga a **hibernacao inteira**, e nao so a Inicializacao Rapida. Quem
//! aceitasse a oferta perderia o "Hibernar" do menu Iniciar. Rodar isso por
//! conta propria seria o ARCA mexer em mais coisa do que anunciou.

use crate::blkdev::{NomeDoDisco, SemNome};
use crate::computador::{Computador, Dono, Donos, NumeroDaPlaca};
use crate::dispositivo::Dispositivo;
use crate::espaco::{self, Estimativa, Veredito};
use crate::firmware::Leitura;
use crate::formato::{gigabytes, linha, tamanho};
use crate::imagens::Pasta;
use crate::nome::Nome;
use crate::portas::{DiscoFisico, SaidaDeFerramenta};
use std::fmt;

/// O comando que B-5 manda oferecer, com o que ele custa junto.
pub const DESLIGAR_INICIALIZACAO_RAPIDA: &str = "powercfg /h off";

/// A Inicializacao Rapida, pelo que o registro respondeu (B-5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InicializacaoRapida {
    Desativada,
    Ativada,
    /// O registro nao traz o valor. **Nao e "desativada"**: ausencia de prova
    /// nunca vira o desfecho conveniente, do mesmo jeito que imagem sem
    /// veredito nao vira aprovada (ADR-0003).
    NaoSeSabe,
}

impl InicializacaoRapida {
    /// A partir do `HiberbootEnabled`. Diferente de zero e ligada.
    pub fn do_registro(valor: Option<u32>) -> InicializacaoRapida {
        match valor {
            Some(0) => InicializacaoRapida::Desativada,
            Some(_) => InicializacaoRapida::Ativada,
            None => InicializacaoRapida::NaoSeSabe,
        }
    }
}

/// O que o `chkdsk /scan` respondeu (B-6).
///
/// Julgado pelo **codigo de saida**, e nunca pelo texto: o `chkdsk` desta
/// maquina responde em portugues, e interpretar frase traduzida e o erro que a
/// E2 nomeou.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Chkdsk {
    /// Codigo 0: sem problema no sistema de arquivos.
    Limpo,
    /// Codigo diferente de zero. O texto vai junto porque ele e o unico lugar
    /// onde esta o que o `chkdsk` achou.
    Acusou { codigo: i32, resumo: String },
}

impl Chkdsk {
    pub fn da_saida(saida: &SaidaDeFerramenta) -> Chkdsk {
        if saida.codigo == 0 {
            return Chkdsk::Limpo;
        }
        Chkdsk::Acusou {
            codigo: saida.codigo,
            // Poucas linhas: o `chkdsk` desta maquina imprime mais de cem, e
            // quase todas sao barra de progresso. Despejar tudo esconderia o
            // resto do dialogo do §5.2.
            resumo: saida.resumo(3),
        }
    }
}

/// Por que o pre-voo recusou. Uma variante por motivo, como toda recusa deste
/// projeto.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecusaDoPreVoo {
    /// B-3: a pasta ja existe, e o ARCA nunca escreve por cima.
    ///
    /// O `dono` e de quem a pasta e, lido de dentro dela (WPC-666). A recusa
    /// so fala dele quando e outro computador: e o caso em que quem digitou o
    /// nome nao tem como saber que ele ja existia, porque a imagem nao e dele.
    NomeJaUsado {
        nome: String,
        e_residuo: bool,
        dono: Dono,
    },

    /// B-4: nao cabe.
    SemEspaco(Estimativa),

    /// Os dois rotulos nao estao no mesmo disco fisico (C-10, e a pendencia
    /// que a E4 deixou para esta etapa).
    DispositivoPartido { vault: char, boot: char },

    /// O dispositivo nao conhece este computador (WPC-665, ADR-0030). O nome
    /// e o do Windows, porque aqui ele ainda nao tem outro.
    ComputadorNaoApresentado { nome_no_windows: String },

    /// O dispositivo conhece este computador, e o firmware dele nao tem a
    /// entrada `ARCA` nem a legada (C-4, WPC-665). O nome e o que o usuario
    /// lhe deu no dispositivo.
    SemEntradaNoFirmware { nome: String },
}

// WPC-670, 08/12/2026: a tela diz só o que aconteceu e o que fazer; o porquê
// mora aqui. O que as recusas explicavam e deixaram de explicar:
//
// - B-3: o ARCA nunca escreve por cima de uma imagem, e as de todos os
//   computadores ficam lado a lado no `ARCAVAULT`. Um residuo e a pasta sem
//   `MD5SUMS` de um backup interrompido, e gravar por cima destruiria o que
//   sobrou dele sem ninguem ter olhado; quem apaga e a pessoa, porque o ARCA
//   nunca apaga nada (B-10).
// - B-4: a conta e o maior entre a maior imagem deste computador x1,3 e o
//   disco em uso x0,45. As parcelas vao para o `arca.log`.
// - C-10: com os dois rotulos em discos diferentes, a receita e o estado iriam
//   para um e as imagens estariam no outro.
// - WPC-665: o `arca sondar` apresenta o computador e cria a entrada de boot
//   sem apagar nada do dispositivo; armar nao cria entrada (C-4).
impl fmt::Display for RecusaDoPreVoo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RecusaDoPreVoo::NomeJaUsado {
                nome,
                e_residuo: false,
                dono: Dono::Outro(dono),
            } => write!(
                f,
                "ja ha uma imagem chamada `{nome}` no dispositivo, e ela e do `{dono}`. Escolha outro nome"
            ),
            RecusaDoPreVoo::NomeJaUsado {
                nome,
                e_residuo: false,
                ..
            } => write!(
                f,
                "ja ha uma imagem chamada `{nome}` no dispositivo. Escolha outro nome"
            ),
            RecusaDoPreVoo::NomeJaUsado {
                nome,
                e_residuo: true,
                dono,
            } => write!(
                f,
                "ja ha uma pasta chamada `{nome}` no dispositivo{}: e residuo de um backup interrompido. Escolha outro nome, ou apague a pasta a mao",
                match dono {
                    Dono::Outro(dono) => format!(", e ela e do `{dono}`"),
                    Dono::Este(_) | Dono::Desconhecido => String::new(),
                }
            ),
            RecusaDoPreVoo::SemEspaco(estimativa) => write!(
                f,
                "a imagem deve ocupar cerca de {}, e o dispositivo tem {} livres. Libere espaco apagando imagens antigas a mao",
                tamanho(estimativa.minimo),
                tamanho(estimativa.livre),
            ),
            RecusaDoPreVoo::DispositivoPartido { vault, boot } => write!(
                f,
                "o ARCAVAULT ({vault}:) e o ARCABOOT ({boot}:) estao em discos diferentes. Deixe conectado so o dispositivo ARCA"
            ),
            RecusaDoPreVoo::ComputadorNaoApresentado { nome_no_windows } => write!(
                f,
                "este computador (`{nome_no_windows}`) ainda nao foi apresentado ao dispositivo. Rode: arca sondar"
            ),
            RecusaDoPreVoo::SemEntradaNoFirmware { nome } => write!(
                f,
                "este computador (`{nome}`) perdeu a entrada de boot do ARCA. Rode: arca sondar"
            ),
        }
    }
}

/// O disco de origem, e o que se sabe do nome que o Linux lhe da.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiscoDeOrigem {
    Descoberto(NomeDoDisco),
    /// Nao foi possivel determinar. **Nao e falha do pre-voo** — e uma
    /// resposta, e ela e herdada pela E7, que e quem arma.
    PorDeterminar(SemNome),
}

/// A primeira metade do dialogo: o que ja aconteceu quando ela e impressa.
///
/// # Por que o dialogo sai em duas metades
///
/// Porque o desarmar de C-1 acontece **antes** de o pre-voo julgar, e uma
/// recusa corta o resto. Imprimir tudo no fim faria o caso "nome ja usado num
/// dispositivo armado" sair como so a recusa — e o job armado teria sumido em
/// silencio. Ver o comentario em [`crate::comandos::backup::executar`].
///
/// O que esta aqui e o que ja e fato: o dispositivo, a estimativa e o
/// desarmar. O que vem depois — B-5, B-6, o disco — so faz sentido se o
/// julgamento passar.
///
/// A linha `Origem:` saiu daqui na WPC-670: o modelo e o tamanho do disco de
/// origem foram para a linha `Disco de origem` de [`PreVoo`], e o "em uso"
/// so servia a conta de B-4, que a tela nao mostra mais.
pub struct Cabecalho<'a> {
    pub dispositivo: &'a Dispositivo,
    pub nome: &'a Nome,
    pub espaco: Estimativa,

    /// O que o desarmar de C-1 fez, e `None` no `--dry-run`, em que ele nao
    /// aconteceu.
    ///
    /// A linha `Receita anterior ..... desarmada` so sai quando de fato
    /// desarmou um job. No ensaio ela nao sai — dizer que desarmou sobre uma
    /// acao que nao aconteceu e o modo de falha que o `--dry-run` deste
    /// projeto ja teve uma vez (§11).
    pub desarme: Option<&'a crate::desarme::Desarme>,
}

/// A segunda metade: o que so se colhe depois de o julgamento passar.
pub struct PreVoo<'a> {
    pub disco: &'a DiscoDeOrigem,

    /// O disco onde o Windows mora, como o WMI o descreve: o modelo e o
    /// tamanho que a pessoa reconhece na linha `Disco de origem`.
    pub origem: &'a DiscoFisico,

    pub inicializacao_rapida: InicializacaoRapida,
    pub chkdsk: Chkdsk,

    /// Se o que vem a seguir e a confirmacao digitada e o armar (E7), ou se e
    /// o ensaio, que nao arma nada.
    ///
    /// Desde a WPC-670 isto decide so os avisos do disco por determinar e da
    /// sobra de outro sistema: no caminho que arma, a recusa vem logo abaixo e
    /// diz a mesma coisa, e o aviso seria a mesma frase duas vezes. No ensaio,
    /// que nao chega a recusar, o aviso e o unico lugar em que ela aparece.
    pub arma_em_seguida: bool,
}

/// As recusas de B-3, B-4 e C-10, na ordem em que valem a pena.
///
/// A ordem e do mais barato de corrigir para o mais caro. Um nome ja usado se
/// resolve digitando outro; um dispositivo partido exige desconectar hardware.
/// Quem digitou um nome repetido nao devia ter de ouvir sobre disco fisico
/// primeiro.
pub fn julgar(
    nome: &Nome,
    pastas: &[Pasta],
    espaco: &Estimativa,
    dispositivo: &Dispositivo,
    discos: &[DiscoFisico],
    donos: &Donos,
) -> Result<(), RecusaDoPreVoo> {
    // B-3: recusar nome cuja pasta ja exista, **mesmo sem `MD5SUMS`**. Um
    // residuo e rastro de backup interrompido, e escrever por cima destruiria
    // o que sobrou dele sem que ninguem tivesse olhado.
    if let Some(pasta) = pastas
        .iter()
        .find(|pasta| pasta.nome.eq_ignore_ascii_case(nome.como_texto()))
    {
        return Err(RecusaDoPreVoo::NomeJaUsado {
            nome: pasta.nome.clone(),
            e_residuo: !pasta.e_imagem(),
            dono: donos.de(pasta.placa.as_ref()),
        });
    }

    if espaco.veredito == Veredito::Insuficiente {
        return Err(RecusaDoPreVoo::SemEspaco(*espaco));
    }

    julgar_o_dispositivo(dispositivo, discos)
}

/// A recusa que vale para **toda** operacao que arma: o dispositivo partido
/// entre dois discos (C-10).
///
/// # Por que ela saiu do `julgar`, na etapa E9
///
/// B-3 e B-4 falam do **backup** — de um nome que vai ser gravado e de espaco
/// para gravar. Esta fala do **dispositivo**, e o `arca restore` arma no mesmo
/// `grub.cfg` e no mesmo firmware.
///
/// A primeira versao do `arca restore` não a chamava, e o furo era real:
/// `dispositivo::encontrar` recusa rotulo **repetido**, e nao rotulo orfao. Com
/// o dispositivo partido, o `estado.json` iria para o `ARCABOOT` de um
/// dispositivo e o desfecho para o `ARCAVAULT` do outro — e a colheita
/// procuraria o desfecho de um job no lugar errado.
///
/// A E11 (`arca verify --completo`) e a E12 (`arca sondar`) nasceram depois e
/// repetiram o furo, e ficaram assim ate 28/09/2026 (WPC-53). Hoje todo
/// comando que arma passa por aqui.
///
/// Duas versoes da mesma regra divergem na primeira mudanca. Esta e uma so.
///
/// # A etiqueta do Windows saiu daqui em 09/12/2026 (WPC-693)
///
/// Ate essa data esta funcao recusava duas coisas, e a etiqueta vinha antes de
/// C-10: o disco do `ARCABOOT` que o `MediaType` do WMI chama de `Removable
/// Media` era recusado antes da confirmacao, com a tela mandando usar um SSD
/// ou HD externo. O argumento era poupar a pessoa de digitar o nome de uma
/// imagem para ouvir um nao que a etiqueta ja sabia dar.
///
/// **A etiqueta nunca soube.** A recusa nao tinha medicao por tras, e no unico
/// caso medido ela errou: o Kingston DataTraveler Max e `External hard disk
/// media`, foi recusado pelo `bcdedit` em 25/08/2026 e aceito em 09/12/2026,
/// quando o boot unico levou o `WPC` ao menu do Clonezilla dele, sem F12
/// (WPC-684). Um disco `Removable Media` ninguem mediu. Um pendrive preparado
/// pelo `arca prepare` e um dispositivo (`GLOSSARY.md`), e quem julga e a
/// releitura de [`crate::armar`]: gravar para onde a entrada de boot aponta e
/// conferir relendo (C-6).
///
/// O custo foi aceito na decisao (WPC-687): num dispositivo em que o `bcdedit`
/// nao grave, o "nao" chega **depois** da confirmacao digitada, em vez de
/// antes. Nada fica armado nos dois casos.
pub fn julgar_o_dispositivo(
    dispositivo: &Dispositivo,
    discos: &[DiscoFisico],
) -> Result<(), RecusaDoPreVoo> {
    // A pendencia que a E4 deixou nomeada para a E6: C-10 recusa rotulo
    // **repetido**, e nao rotulo orfao. Com dois dispositivos meio prontos na
    // mesa — um so com o `ARCAVAULT`, o outro so com o `ARCABOOT` — cada
    // rotulo aparece uma vez, a contagem passa, e a receita iria para um
    // dispositivo com as imagens no outro.
    if let (Some(vault), Some(boot)) = (
        dispositivo.vault.letra,
        dispositivo.boot.as_ref().and_then(|boot| boot.letra),
    ) {
        let disco_do_vault = discos.iter().find(|disco| disco.tem_a_letra(vault));
        let disco_do_boot = discos.iter().find(|disco| disco.tem_a_letra(boot));

        // So recusa quando a enumeracao **encontrou os dois** e eles diferem.
        // Nao achar um deles nao e prova de nada, e transformar "nao consegui
        // olhar" em "sao dispositivos diferentes" e o padrao que o ADR-0005
        // nomeou.
        if let (Some(a), Some(b)) = (disco_do_vault, disco_do_boot)
            && a.indice != b.indice
        {
            return Err(RecusaDoPreVoo::DispositivoPartido { vault, boot });
        }
    }

    Ok(())
}

/// Se este computador esta apresentado a este dispositivo: se o dispositivo o
/// conhece, e se o firmware dele tem a entrada do ARCA (WPC-665, ADR-0030).
///
/// # Por que antes da confirmacao, e nao so no armar
///
/// O armar ja recusava o firmware sem entrada (`SemEntradaDeFirmware`), mas
/// **depois** do nome digitado — e a mensagem mandava preparar, o que apagaria
/// as imagens do outro computador. E o computador que o dispositivo nao
/// conhece nem era recusado: com uma entrada `ARCA` de outra vida no firmware,
/// ele armava sem sondagem propria, e o oraculo do disco ficava so com as
/// imagens — que sao de outro computador.
///
/// As duas metades sao julgadas juntas porque a saida e uma so, o `arca
/// sondar`. Na ordem em que ele as resolve: primeiro quem e o computador,
/// depois a entrada dele.
///
/// Nao vale para o `arca sondar`, que e quem apresenta.
pub fn julgar_a_apresentacao(
    placa: &NumeroDaPlaca,
    nome_no_windows: &str,
    apresentados: &[Computador],
    firmware: &Leitura,
) -> Result<(), RecusaDoPreVoo> {
    let Some(este) = apresentados
        .iter()
        .find(|apresentado| apresentado.placa == *placa)
    else {
        return Err(RecusaDoPreVoo::ComputadorNaoApresentado {
            nome_no_windows: nome_no_windows.to_string(),
        });
    };

    if firmware.entrada_do_arca().is_none() {
        return Err(RecusaDoPreVoo::SemEntradaNoFirmware {
            nome: este.nome.to_string(),
        });
    }

    Ok(())
}

/// A primeira metade do §5.2, impressa antes de o pre-voo julgar.
pub fn montar_cabecalho(cabecalho: &Cabecalho) -> String {
    let mut saida = String::new();

    saida.push_str(&format!(
        "Dispositivo ARCA: {} ({}) · {} livres\n",
        crate::dispositivo::ARCAVAULT,
        match cabecalho.dispositivo.vault.letra {
            Some(letra) => format!("{letra}:"),
            None => "sem letra".to_string(),
        },
        gigabytes(cabecalho.dispositivo.vault.livre_bytes)
    ));

    saida.push_str(&format!(
        "Imagem: {} · {}\n\n",
        cabecalho.nome, cabecalho.espaco
    ));

    // Esta linha e a razao de o cabecalho existir separado: o desarmar ja
    // aconteceu quando ela e impressa, e uma recusa do julgamento nao pode
    // engolir a noticia de que ele aconteceu.
    //
    // A montagem mora em [`crate::desarme::linha_do_desarme`] desde a E11, onde
    // um terceiro comando passou a arma — os tres imprimem a mesma linha, e
    // tres copias divergiriam.
    saida.push_str(&crate::desarme::linha_do_desarme(cabecalho.desarme));

    saida
}

/// A segunda metade do §5.2, ate a linha antes da confirmacao.
pub fn montar_o_resto(prevoo: &PreVoo) -> String {
    let mut saida = String::new();

    // WPC-670, 08/12/2026: a tela diz só o que aconteceu e o que fazer; o
    // porquê mora aqui. Os valores sao `ok` ou o dado que a pessoa reconhece,
    // e o `chkdsk /scan` ganhou um rotulo que diz o que foi conferido em vez
    // do nome da ferramenta. O que o `chkdsk` achou vai inteiro para o
    // `arca.log`, onde o `arca backup` o registra.
    saida.push_str(&linha(
        "Inicializacao rapida",
        match prevoo.inicializacao_rapida {
            InicializacaoRapida::Desativada => "desativada",
            InicializacaoRapida::Ativada => "ativada",
            InicializacaoRapida::NaoSeSabe => "nao se sabe",
        },
    ));
    saida.push_str(&linha(
        "Sistema de arquivos do C:",
        match &prevoo.chkdsk {
            Chkdsk::Limpo => "ok",
            Chkdsk::Acusou { .. } => "com problemas",
        },
    ));
    saida.push_str(&linha("Nome disponivel", "ok"));

    // A versao curta proposta na WPC-670 (07/12/2026): o disco, o modelo e
    // o tamanho, que e o que a pessoa reconhece. De onde o nome veio — a
    // sondagem, com o carimbo, ou uma imagem — fica no `arca.log`.
    //
    // O tamanho tem linha propria desde a WPC-679 (09/12/2026). Na mesma
    // linha, o modelo do `CARR` (`SAMSUNG MZVLW256HEHP-000L2`) a levava a 83
    // colunas, e o `GB` caia sozinho na linha de baixo. Encurtar o rotulo nao
    // adiantava: `linha` completa os pontos ate a mesma coluna. A `arca clean`
    // tirou o tamanho pelo mesmo motivo; aqui o usuario quis mante-lo.
    saida.push_str(&linha(
        "Disco de origem",
        &match prevoo.disco {
            DiscoDeOrigem::Descoberto(achado) => {
                format!("{} · {}", achado.disco, prevoo.origem.modelo)
            }
            DiscoDeOrigem::PorDeterminar(_) => {
                format!("por determinar · {}", prevoo.origem.modelo)
            }
        },
    ));
    saida.push_str(&linha(
        "Tamanho do disco",
        &tamanho(prevoo.origem.tamanho_bytes),
    ));

    saida.push_str(&avisos(prevoo));

    // O paragrafo "Pre-voo concluido, e o dispositivo esta inerte..." saiu na
    // WPC-670: no caminho que arma, a pergunta logo abaixo ja mostra que nada
    // foi feito ainda; no ensaio, o cabecalho do ensaio diz que nada foi
    // armado.
    saida
}

/// O que precisa de mais de uma linha, depois da lista.
///
/// Cada aviso diz **o comando e o que ele custa**. Um aviso que so diz "isto
/// esta errado" empurra o problema de volta para quem nao sabe resolve-lo.
fn avisos(prevoo: &PreVoo) -> String {
    let mut saida = String::new();

    // B-5. Com a Inicializacao Rapida ligada o Windows nao desliga de verdade:
    // ele hiberna o kernel, e o `C:` fica com estado pendente que o Clonezilla
    // veria como sujo. O comando desliga a hibernacao **inteira**, e e isso
    // que o parenteses diz. Quem o roda e a pessoa — ver o doc deste modulo.
    //
    // "Nao se sabe" ganha o mesmo comando, e nao um "confira": a pessoa nao
    // tem como conferir o `HiberbootEnabled`, e o comando e o mesmo nos dois
    // casos. Ausencia de prova nao vira "desativada" (ADR-0003).
    let desativar = format!(
        "  Para desativar (tira tambem o Hibernar do menu Iniciar):  {DESLIGAR_INICIALIZACAO_RAPIDA}\n"
    );
    match prevoo.inicializacao_rapida {
        InicializacaoRapida::Ativada => {
            saida.push_str(
                "\n  A Inicializacao Rapida esta ativada: a imagem pode sair com defeito.\n",
            );
            saida.push_str(&desativar);
        }
        InicializacaoRapida::NaoSeSabe => {
            saida.push_str("\n  Nao deu para saber se a Inicializacao Rapida esta ativada.\n");
            saida.push_str(&desativar);
        }
        InicializacaoRapida::Desativada => {}
    }

    // B-6. O ARCA nao roda o `chkdsk C: /f`: ele exige reiniciar, e reiniciar
    // e o que este pre-voo esta preparando.
    if let Chkdsk::Acusou { .. } = &prevoo.chkdsk {
        saida.push_str(concat!(
            "\n  A verificacao do C: achou problemas no sistema de arquivos.\n",
            "  Para agendar a correcao no proximo reinicio:  chkdsk C: /f\n",
        ));
    }

    // O disco por determinar e a sobra de outro sistema (WPC-673) so no
    // ensaio: no caminho que arma, a recusa vem logo abaixo e diz o mesmo.
    // Sem eles o `--dry-run`, que nao chega a recusar, mostraria um disco de
    // origem sem nada de errado.
    if !prevoo.arma_em_seguida {
        if let DiscoDeOrigem::PorDeterminar(porque) = prevoo.disco {
            saida.push_str(&format!("\n  {}\n", com_maiuscula(&porque.to_string())));
        }

        // Com a sobra na linha do disco inteiro, o Clonezilla nao salva a
        // tabela de particao, para pedindo Enter, e a imagem sai reprovada.
        if let DiscoDeOrigem::Descoberto(achado) = prevoo.disco
            && let Some(sobra) = &achado.sobra
        {
            // "Sobra", e nao "restos": o `GLOSSARY.md` manda evitar a segunda.
            saida.push_str(&format!(
                "\n  O disco {} tem uma sobra de outro sistema ({sobra}).\n\
                 \x20 O backup seria recusado. {}\n",
                achado.disco,
                crate::limpeza::como_tirar(sobra)
            ));
        }
    }

    // A divergencia de SD-5, numa linha propria e so quando ela acontece: o
    // ARCA usa a sondagem, que descreve esta maquina agora, e a imagem
    // descreve a de quando aquele backup foi feito. Nunca resolvida em
    // silencio — e o porque fica aqui, e nao na tela.
    if let DiscoDeOrigem::Descoberto(achado) = prevoo.disco
        && let crate::blkdev::Origem::LidoDaSondagem {
            divergencia: Some(divergencia),
            ..
        } = &achado.origem
    {
        saida.push_str(&format!(
            "\n  Na imagem {} este disco e {}; vale a sondagem.\n",
            divergencia.imagem, divergencia.disco
        ));
    }

    saida
}

/// O motivo de uma recusa, que nasce para vir depois de dois-pontos, posto
/// no comeco de uma linha.
fn com_maiuscula(texto: &str) -> String {
    let mut letras = texto.chars();
    match letras.next() {
        Some(primeira) => primeira.to_uppercase().chain(letras).collect(),
        None => String::new(),
    }
}

/// A estimativa de espaco a partir das pastas do dispositivo e do disco de
/// origem.
pub fn estimar(pastas: &[Pasta], donos: &Donos, origem: &DiscoFisico, livre: u64) -> Estimativa {
    // So imagem conta como "maior imagem": um residuo e uma gravacao pela
    // metade, e o tamanho dele nao diz nada sobre o tamanho de uma imagem
    // inteira — contaria para menos, que e o lado caro.
    //
    // E so imagem **deste computador** (WPC-672). A conta `x1,3` vale porque a
    // maior imagem e o que uma imagem desta maquina de fato ocupou; a de outro
    // computador nao diz nada sobre esta. No marco da WPC-669, em 07/12/2026,
    // o `CARR` estimou ~102,0 GB pela `MARCO_WPC` do outro computador, e a
    // imagem dele saiu com 36,0 GB. O dono e decidido como na restauracao
    // (WPC-667): pela placa do `Info-dmi.txt`, e a imagem sem dono conhecido
    // tambem fica de fora.
    let maior_imagem = pastas
        .iter()
        .filter(|pasta| pasta.e_imagem())
        .filter(|pasta| matches!(donos.de(pasta.placa.as_ref()), Dono::Este(_)))
        .map(|pasta| pasta.tamanho_bytes)
        .max()
        .unwrap_or(0);

    espaco::avaliar(maior_imagem, origem.em_uso_bytes, livre)
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::blkdev::Origem;
    use crate::computador::NomeDoComputador;
    use crate::duplos::{PLACA_DO_NOTE, PLACA_DO_WPC, volume};
    use crate::imagens::Especie;
    use crate::portas::{TipoDeMidia, Volume};
    use crate::receita::Disco;

    const MAIOR_IMAGEM: u64 = 38_823_813_652;
    const EM_USO: u64 = 112_973_562_368;
    const LIVRE: u64 = 176_291_147_776;

    fn disco(indice: u32, modelo: &str, letras: &[char], midia: TipoDeMidia) -> DiscoFisico {
        DiscoFisico {
            indice,
            modelo: modelo.to_string(),
            tamanho_bytes: 500_105_249_280,
            medida: Some(crate::portas::Medida {
                bytes: 500_107_862_016,
                bytes_por_setor: 512,
            }),
            em_uso_bytes: EM_USO,
            tipo_de_midia: midia,
            letras: letras.to_vec(),
        }
    }

    /// Os dois discos desta maquina.
    fn discos() -> Vec<DiscoFisico> {
        vec![
            disco(0, "KINGSTON SNV3S500G", &['C'], TipoDeMidia::DiscoFixo),
            disco(
                1,
                "KGSSE100 256 SCSI Disk Device",
                &['E', 'R'],
                TipoDeMidia::DiscoExterno,
            ),
        ]
    }

    fn dispositivo() -> Dispositivo {
        Dispositivo {
            vault: volume(crate::dispositivo::ARCAVAULT, 'E', 254_379_290_624, LIVRE),
            boot: Some(Volume {
                sistema_de_arquivos: "FAT32".to_string(),
                ..volume(
                    crate::dispositivo::ARCABOOT,
                    'R',
                    1_673_527_296,
                    1_101_361_152,
                )
            }),
        }
    }

    fn imagem(nome: &str, tamanho_bytes: u64) -> Pasta {
        Pasta {
            nome: nome.to_string(),
            tamanho_bytes,
            modificado_em: None,
            especie: Especie::Imagem { veredito: None },
            descricao: None,
            placa: None,
        }
    }

    fn residuo(nome: &str) -> Pasta {
        Pasta {
            nome: nome.to_string(),
            tamanho_bytes: 12_000,
            modificado_em: None,
            especie: Especie::Residuo,
            descricao: None,
            placa: None,
        }
    }

    fn pastas() -> Vec<Pasta> {
        vec![
            imagem("2026-08-21_WindowsCompleto", MAIOR_IMAGEM),
            imagem("ARCA-TESTE-03", 35_282_371_427),
        ]
    }

    /// Nenhum computador apresentado: toda imagem fica sem dono conhecido, e
    /// por isso nenhuma entra na estimativa de B-4 (WPC-672). Serve aos testes
    /// que nao julgam dono nem espaco.
    fn sem_donos() -> Donos {
        Donos::novo(None, Vec::new())
    }

    fn nome(bruto: &str) -> Nome {
        Nome::novo(bruto).expect("nome valido no teste")
    }

    fn julgar_com(bruto: &str, pastas: &[Pasta]) -> Result<(), RecusaDoPreVoo> {
        let estimativa = estimar(pastas, &sem_donos(), &discos()[0], LIVRE);
        julgar(
            &nome(bruto),
            pastas,
            &estimativa,
            &dispositivo(),
            &discos(),
            &sem_donos(),
        )
    }

    // ────────────────────────── B-3 ──────────────────────────

    #[test]
    fn nome_novo_passa() {
        assert!(julgar_com("2026-08-22_Apps", &pastas()).is_ok());
    }

    #[test]
    fn nome_de_imagem_existente_e_recusado() {
        match julgar_com("2026-08-21_WindowsCompleto", &pastas()).unwrap_err() {
            RecusaDoPreVoo::NomeJaUsado {
                nome, e_residuo, ..
            } => {
                assert_eq!(nome, "2026-08-21_WindowsCompleto");
                assert!(!e_residuo);
            }
            outro => panic!("esperava a recusa por nome, veio {outro}"),
        }
    }

    #[test]
    fn nome_de_residuo_e_recusado_e_a_mensagem_e_outra() {
        // B-3 na letra: "mesmo sem `MD5SUMS`". E a mensagem tem de dizer que o
        // usuario apaga a mao, porque o ARCA nunca apaga nada (B-10).
        let mut com_residuo = pastas();
        com_residuo.push(residuo("2026-08-22_Interrompido"));

        match julgar_com("2026-08-22_Interrompido", &com_residuo).unwrap_err() {
            RecusaDoPreVoo::NomeJaUsado { e_residuo, .. } => {
                assert!(e_residuo);
            }
            outro => panic!("esperava a recusa por residuo, veio {outro}"),
        }

        let mensagem = RecusaDoPreVoo::NomeJaUsado {
            nome: "X".to_string(),
            e_residuo: true,
            dono: Dono::Desconhecido,
        }
        .to_string();
        assert!(mensagem.contains("residuo"), "{mensagem}");
        assert!(mensagem.contains("a mao"), "{mensagem}");
    }

    /// O `WPC` e o `NOTE-TRABALHO` apresentados, vistos do `NOTE-TRABALHO`.
    fn vistos_do_note() -> Donos {
        let computador = |numero: &str, nome: &str| Computador {
            placa: NumeroDaPlaca::novo(numero).unwrap(),
            nome: NomeDoComputador::novo(nome).unwrap(),
        };
        Donos::novo(
            Some(NumeroDaPlaca::novo(PLACA_DO_NOTE).unwrap()),
            vec![
                computador(PLACA_DO_WPC, "WPC"),
                computador(PLACA_DO_NOTE, "NOTE-TRABALHO"),
            ],
        )
    }

    fn do_computador(pasta: Pasta, numero: &str) -> Pasta {
        Pasta {
            placa: Some(NumeroDaPlaca::novo(numero).unwrap()),
            ..pasta
        }
    }

    #[test]
    fn o_nome_de_uma_imagem_de_outro_computador_e_recusado_dizendo_de_quem_e() {
        // No `NOTE-TRABALHO`, o nome de uma imagem do `WPC`: as imagens dos
        // dois ficam lado a lado na raiz do `ARCAVAULT` (ADR-0030).
        let pastas = vec![do_computador(imagem("2026-08-22_Apps", 100), PLACA_DO_WPC)];
        let estimativa = estimar(&pastas, &sem_donos(), &discos()[0], LIVRE);

        let recusa = julgar(
            &nome("2026-08-22_Apps"),
            &pastas,
            &estimativa,
            &dispositivo(),
            &discos(),
            &vistos_do_note(),
        )
        .unwrap_err();

        assert_eq!(
            recusa,
            RecusaDoPreVoo::NomeJaUsado {
                nome: "2026-08-22_Apps".to_string(),
                e_residuo: false,
                dono: Dono::Outro(NomeDoComputador::novo("WPC").unwrap()),
            }
        );
        let mensagem = recusa.to_string();
        assert!(
            mensagem.contains(
                "ja ha uma imagem chamada `2026-08-22_Apps` no dispositivo, e ela e do `WPC`"
            ),
            "{mensagem}"
        );
        assert!(mensagem.contains("Escolha outro nome"), "{mensagem}");
    }

    #[test]
    fn o_residuo_de_outro_computador_tambem_diz_de_quem_e() {
        let pastas = vec![do_computador(
            residuo("2026-09-10_Interrompido"),
            PLACA_DO_WPC,
        )];
        let estimativa = estimar(&pastas, &sem_donos(), &discos()[0], LIVRE);

        let mensagem = julgar(
            &nome("2026-09-10_Interrompido"),
            &pastas,
            &estimativa,
            &dispositivo(),
            &discos(),
            &vistos_do_note(),
        )
        .unwrap_err()
        .to_string();

        assert!(mensagem.contains("e ela e do `WPC`"), "{mensagem}");
        assert!(mensagem.contains("residuo"), "{mensagem}");
        assert!(mensagem.contains("a mao"), "{mensagem}");
    }

    #[test]
    fn o_nome_de_uma_imagem_deste_computador_nao_fala_de_dono() {
        // A recusa de sempre: dizer "e do `NOTE-TRABALHO`" a quem esta no
        // `NOTE-TRABALHO` so alongaria a frase.
        let pastas = vec![do_computador(
            imagem("2026-09-03_Trabalho", 100),
            PLACA_DO_NOTE,
        )];
        let estimativa = estimar(&pastas, &sem_donos(), &discos()[0], LIVRE);

        let mensagem = julgar(
            &nome("2026-09-03_Trabalho"),
            &pastas,
            &estimativa,
            &dispositivo(),
            &discos(),
            &vistos_do_note(),
        )
        .unwrap_err()
        .to_string();

        assert!(!mensagem.contains("e ela e do"), "{mensagem}");
        assert!(mensagem.contains("Escolha outro nome"), "{mensagem}");
    }

    #[test]
    fn o_nome_ja_usado_e_reconhecido_em_qualquer_caixa() {
        // No NTFS `Apps` e `APPS` sao a mesma pasta. Recusar so o nome exato
        // deixaria o Clonezilla gravar por cima da imagem existente.
        let com = vec![imagem("2026-08-22_Apps", 100)];
        assert!(julgar_com("2026-08-22_APPS", &com).is_err());
    }

    // ────────────────────────── B-4 ──────────────────────────

    #[test]
    fn o_espaco_deste_dispositivo_basta() {
        let estimativa = estimar(&pastas(), &sem_donos(), &discos()[0], LIVRE);
        assert_eq!(estimativa.veredito, Veredito::Suficiente);
        assert_eq!(estimativa.minimo, 50_838_103_065);
    }

    #[test]
    fn sem_espaco_o_pre_voo_recusa_dizendo_quanto_precisa_e_quanto_ha() {
        let apertado = estimar(&pastas(), &sem_donos(), &discos()[0], 1_000);
        let recusa = julgar(
            &nome("2026-08-22_Apps"),
            &pastas(),
            &apertado,
            &dispositivo(),
            &discos(),
            &sem_donos(),
        )
        .unwrap_err();

        // WPC-670: as duas parcelas da conta (x1,3 e x0,45) e o B-4 sairam da
        // tela. Fica o que a pessoa compara — quanto precisa e quanto ha — e
        // o que fazer.
        let mensagem = recusa.to_string();
        assert!(mensagem.contains(&tamanho(apertado.minimo)), "{mensagem}");
        assert!(mensagem.contains("1000 B livres"), "{mensagem}");
        assert!(mensagem.contains("Libere espaco"), "{mensagem}");
        assert!(!mensagem.contains("B-4"), "{mensagem}");
    }

    #[test]
    fn o_residuo_nao_conta_como_maior_imagem() {
        // Um residuo e uma gravacao pela metade; o tamanho dele nao diz nada
        // sobre o de uma imagem inteira, e contaria **para menos** — que e o
        // lado caro da regra.
        // Deste computador, senao o teste passaria pelo filtro do dono e nao
        // pelo do residuo.
        let so_residuo = vec![do_computador(
            residuo("2026-08-22_Interrompido"),
            PLACA_DO_NOTE,
        )];
        let estimativa = estimar(&so_residuo, &vistos_do_note(), &discos()[0], LIVRE);

        assert_eq!(estimativa.pela_maior_imagem, 0);
        assert_eq!(estimativa.minimo, estimativa.pelo_em_uso);
    }

    #[test]
    fn a_imagem_de_outro_computador_nao_entra_na_estimativa() {
        // O marco da WPC-669, em 07/12/2026: o `CARR` estimou ~102,0 GB porque
        // a maior imagem do dispositivo era a `MARCO_WPC`, de 78,4 GB, do
        // outro computador. A imagem do `CARR` saiu com 36,0 GB. Aqui, visto
        // do `NOTE-TRABALHO`, que nao tem imagem nenhuma no dispositivo.
        let pastas = vec![
            do_computador(imagem("MARCO_WPC", 78_400_000_000), PLACA_DO_WPC),
            imagem("SEM_INFO_DMI", 90_000_000_000),
        ];
        let estimativa = estimar(&pastas, &vistos_do_note(), &discos()[0], LIVRE);

        assert_eq!(estimativa.pela_maior_imagem, 0);
        assert_eq!(estimativa.minimo, 50_838_103_065);
    }

    #[test]
    fn a_imagem_deste_computador_conta_mesmo_com_outra_maior_no_dispositivo() {
        let pastas = vec![
            do_computador(imagem("MARCO_WPC", 200_000_000_000), PLACA_DO_WPC),
            do_computador(
                imagem("2026-09-03_Trabalho", 100_000_000_000),
                PLACA_DO_NOTE,
            ),
        ];
        let estimativa = estimar(&pastas, &vistos_do_note(), &discos()[0], LIVRE);

        assert_eq!(estimativa.pela_maior_imagem, 130_000_000_000);
        assert_eq!(estimativa.minimo, 130_000_000_000);
    }

    // ─────────── C-10: a pendencia que a E4 deixou para a E6 ───────────

    #[test]
    fn os_dois_rotulos_no_mesmo_disco_passam() {
        // O caso desta mesa: `E:` e `R:` no disco 1.
        assert!(julgar_com("2026-08-22_Apps", &pastas()).is_ok());
    }

    #[test]
    fn dois_dispositivos_meio_prontos_sao_recusados() {
        // A pendencia inteira, em um teste. Cada rotulo aparece uma vez, a
        // contagem de C-10 passa, e mesmo assim sao dois dispositivos: a
        // receita e o estado iriam para um e as imagens estariam no outro.
        let partidos = vec![
            disco(0, "INTERNO", &['C'], TipoDeMidia::DiscoFixo),
            disco(1, "PRIMEIRO", &['E'], TipoDeMidia::DiscoExterno),
            disco(2, "SEGUNDO", &['R'], TipoDeMidia::DiscoExterno),
        ];

        let estimativa = estimar(&pastas(), &sem_donos(), &partidos[0], LIVRE);
        match julgar(
            &nome("2026-08-22_Apps"),
            &pastas(),
            &estimativa,
            &dispositivo(),
            &partidos,
            &sem_donos(),
        )
        .unwrap_err()
        {
            RecusaDoPreVoo::DispositivoPartido { vault, boot } => {
                assert_eq!((vault, boot), ('E', 'R'));
            }
            outro => panic!("esperava o dispositivo partido, veio {outro}"),
        }
    }

    #[test]
    fn nao_achar_o_disco_de_um_volume_nao_e_prova_de_que_sao_diferentes() {
        // "Nao consegui olhar" nunca vira "sao dispositivos diferentes" — o
        // padrao que o ADR-0005 nomeou. Com a enumeracao vazia, o pre-voo
        // segue: a recusa exige ter visto os dois.
        let estimativa = estimar(&pastas(), &sem_donos(), &discos()[0], LIVRE);
        assert!(
            julgar(
                &nome("2026-08-22_Apps"),
                &pastas(),
                &estimativa,
                &dispositivo(),
                &[],
                &sem_donos()
            )
            .is_ok()
        );
    }

    // ─────────────── a etiqueta do Windows nao recusa (WPC-693) ───────────────

    #[test]
    fn midia_removivel_passa_pelo_pre_voo() {
        // Ate 09/12/2026 (WPC-693) este teste se chamava
        // `midia_removivel_e_recusa_e_o_sinal_vem_do_wmi` e cobrava o
        // contrario: o disco que o `MediaType` do WMI chama de `Removable
        // Media` era recusado aqui, antes da confirmacao. Essa recusa nunca
        // teve medicao por tras, e no unico caso medido a etiqueta errou: o
        // Kingston DataTraveler Max e `External hard disk media`, foi
        // recusado pelo `bcdedit` em 25/08/2026 e aceito em 09/12/2026. Quem
        // julga e a releitura de [`crate::armar`] (C-6).
        //
        // **Um disco `Removable Media` nunca foi medido.** O que este teste
        // prova e que o ARCA o deixa passar, e nao que o computador boota
        // nele.
        let com_pendrive = vec![
            disco(0, "INTERNO", &['C'], TipoDeMidia::DiscoFixo),
            disco(1, "PENDRIVE", &['E', 'R'], TipoDeMidia::Removivel),
        ];

        let estimativa = estimar(&pastas(), &sem_donos(), &com_pendrive[0], LIVRE);
        assert_eq!(
            julgar(
                &nome("2026-08-22_Apps"),
                &pastas(),
                &estimativa,
                &dispositivo(),
                &com_pendrive,
                &sem_donos()
            ),
            Ok(())
        );
        assert_eq!(julgar_o_dispositivo(&dispositivo(), &com_pendrive), Ok(()));
    }

    #[test]
    fn o_arcaboot_num_pendrive_alheio_continua_recusado_como_dispositivo_partido() {
        // O `ARCAVAULT` num disco, e o unico volume de boot da mesa num
        // pendrive que o Windows chama de `Removable Media`. Ate 09/12/2026 a
        // etiqueta recusava este caso primeiro, e por outro motivo; sem ela,
        // quem tem de pegar e C-10, e pega: os dois rotulos estao em discos
        // diferentes.
        let com_pendrive_alheio = vec![
            disco(0, "INTERNO", &['C'], TipoDeMidia::DiscoFixo),
            disco(1, "O DISPOSITIVO", &['E'], TipoDeMidia::DiscoExterno),
            disco(2, "PENDRIVE", &['R'], TipoDeMidia::Removivel),
        ];

        assert_eq!(
            julgar_o_dispositivo(&dispositivo(), &com_pendrive_alheio),
            Err(RecusaDoPreVoo::DispositivoPartido {
                vault: 'E',
                boot: 'R'
            })
        );
    }

    // ────────────────── B-5, B-6 e a saida do §5.2 ──────────────────

    fn descoberto() -> DiscoDeOrigem {
        DiscoDeOrigem::Descoberto(NomeDoDisco {
            disco: Disco::novo("nvme0n1").unwrap(),
            origem: Origem::LidoDaImagem {
                imagem: "2026-08-21_WindowsCompleto".to_string(),
                modelo: "KINGSTON SNV3S500G".to_string(),
            },
            sobra: None,
        })
    }

    const GRUB: &str = r"R:\boot\grub\grub.cfg";

    /// Um desarme como o que a E4 produz: nada havia, nada foi regravado.
    fn ja_estava_inerte() -> crate::desarme::Desarme {
        crate::desarme::Desarme {
            caminho_do_grub: std::path::PathBuf::from(GRUB),
            blocos_removidos: 0,
            default_devolvido: false,
            grub_regravado: false,
            boot_unico: crate::desarme::MarcaDeBootUnico::NaoHavia,
        }
    }

    fn montar_com(
        inicializacao_rapida: InicializacaoRapida,
        chkdsk: Chkdsk,
        disco: DiscoDeOrigem,
    ) -> String {
        montar_com_desarme(
            inicializacao_rapida,
            chkdsk,
            disco,
            Some(ja_estava_inerte()),
        )
    }

    /// O dialogo inteiro, as duas metades emendadas — que e o que o comando
    /// imprime quando o julgamento passa.
    fn montar_com_desarme(
        inicializacao_rapida: InicializacaoRapida,
        chkdsk: Chkdsk,
        disco: DiscoDeOrigem,
        desarme: Option<crate::desarme::Desarme>,
    ) -> String {
        let dispositivo = dispositivo();
        let discos = discos();
        let nome = nome("2026-08-22_Apps");
        let pastas = pastas();

        let cabecalho = montar_cabecalho(&Cabecalho {
            dispositivo: &dispositivo,
            nome: &nome,
            espaco: estimar(&pastas, &sem_donos(), &discos[0], LIVRE),
            desarme: desarme.as_ref(),
        });

        let resto = montar_o_resto(&PreVoo {
            disco: &disco,
            origem: &discos[0],
            inicializacao_rapida,
            chkdsk,
            arma_em_seguida: desarme.is_some(),
        });

        format!("{cabecalho}{resto}")
    }

    fn saida_normal() -> String {
        montar_com(InicializacaoRapida::Desativada, Chkdsk::Limpo, descoberto())
    }

    /// O mesmo dialogo no `--dry-run`, em que nada foi desarmado e nada vai
    /// ser armado.
    fn saida_do_ensaio() -> String {
        montar_com_desarme(
            InicializacaoRapida::Desativada,
            Chkdsk::Limpo,
            descoberto(),
            None,
        )
    }

    #[test]
    fn o_dialogo_traz_as_linhas_do_paragrafo_5_2() {
        let saida = saida_normal();

        assert!(
            saida.contains("Dispositivo ARCA: ARCAVAULT (E:)"),
            "{saida}"
        );
        assert!(
            saida.contains("Imagem: 2026-08-22_Apps · ~47,3 GB"),
            "{saida}"
        );
        assert!(
            saida.contains(&linha("Inicializacao rapida", "desativada")),
            "{saida}"
        );
        assert!(
            saida.contains(&linha("Sistema de arquivos do C:", "ok")),
            "{saida}"
        );
        assert!(saida.contains(&linha("Nome disponivel", "ok")), "{saida}");
    }

    // A linha do desarmar e montada por `crate::desarme::linha_do_desarme`, e
    // estes testes conferem o texto dela: desde a WPC-670 so existe uma
    // linha, e o que eles guardam e em que caminho ela sai.

    #[test]
    fn a_linha_do_desarme_so_sai_quando_desarmou_um_job() {
        // A primeira versao desta etapa imprimia "Desarmando receita anterior
        // ..... ok" sem desarmar nada. Nao era detalhe de saida: um
        // dispositivo armado com receita velha sairia daqui dizendo que
        // desarmou e continuaria armado. C-1 manda desarmar
        // incondicionalmente, e a linha tem de ser verdade.
        let inerte = montar_com_desarme(
            InicializacaoRapida::Desativada,
            Chkdsk::Limpo,
            descoberto(),
            Some(ja_estava_inerte()),
        );
        assert!(!inerte.contains("Receita anterior"), "{inerte}");

        let havia_receita = crate::desarme::Desarme {
            blocos_removidos: 1,
            default_devolvido: true,
            grub_regravado: true,
            ..ja_estava_inerte()
        };
        let havia = montar_com_desarme(
            InicializacaoRapida::Desativada,
            Chkdsk::Limpo,
            descoberto(),
            Some(havia_receita),
        );
        assert!(
            havia.contains("  Receita anterior ................ desarmada\n"),
            "{havia}"
        );
    }

    #[test]
    fn no_ensaio_a_linha_do_desarmar_nao_sai() {
        // O `--dry-run` deste projeto ja virou execucao real uma vez (§11), e
        // a defesa nao e so nao agir: e nao **dizer** que agiu.
        let ensaio = montar_com_desarme(
            InicializacaoRapida::Desativada,
            Chkdsk::Limpo,
            descoberto(),
            None,
        );

        assert!(!ensaio.contains("desarmad"), "{ensaio}");
    }

    #[test]
    fn o_dialogo_termina_antes_de_armar() {
        // O pre-voo continua terminando antes de armar — o que mudou na E7 e
        // o que vem **depois** dele. Nas duas versoes da frase final, o que
        // ele nao pode fazer e pedir confirmacao ou falar em reiniciar: essas
        // duas linhas pertencem a quem arma.
        for saida in [saida_normal(), saida_do_ensaio()] {
            // Nao pode dizer "nada foi gravado": o desarmar de C-1 grava
            // quando ha o que desarmar. O que nao aconteceu foi **armar**.
            assert!(
                !saida.contains("nada foi gravado"),
                "a frase final promete mais do que e verdade:\n{saida}"
            );
            assert!(
                !saida.contains("Digite o nome"),
                "o pre-voo pediu confirmacao, e isso e do comando:\n{saida}"
            );
            assert!(
                !saida.contains("Reiniciando"),
                "o pre-voo falou em reiniciar:\n{saida}"
            );
        }
    }

    #[test]
    fn o_pre_voo_e_curto_e_nao_fecha_com_paragrafo() {
        // WPC-670: o paragrafo "Pre-voo concluido, e o dispositivo esta
        // inerte..." saiu — a pergunta logo abaixo ja mostra que nada foi
        // feito. E nenhum identificador de regra, nem a fonte do nome do
        // disco, chega a tela.
        for saida in [saida_normal(), saida_do_ensaio()] {
            assert!(!saida.contains("Pre-voo concluido"), "{saida}");
            assert!(!saida.contains("etapa E7"), "{saida}");
            for proibido in ["(B-", "(C-", "(SD-", "P-7", "blkdev.list", "lido d"] {
                assert!(!saida.contains(proibido), "`{proibido}` na tela:\n{saida}");
            }
        }
    }

    #[test]
    fn a_inicializacao_rapida_ativada_diz_o_comando_e_o_que_ele_custa() {
        // "Oferecer" sem dizer que `powercfg /h off` desliga a hibernacao
        // inteira seria o ARCA mexer em mais coisa do que anunciou. Quem
        // aceitasse perderia o "Hibernar" do menu Iniciar.
        let saida = montar_com(InicializacaoRapida::Ativada, Chkdsk::Limpo, descoberto());

        assert!(
            saida.contains(&linha("Inicializacao rapida", "ativada")),
            "{saida}"
        );
        assert!(saida.contains(DESLIGAR_INICIALIZACAO_RAPIDA), "{saida}");
        assert!(saida.contains("Hibernar"), "{saida}");
    }

    #[test]
    fn nenhuma_linha_do_pre_voo_passa_de_80_colunas() {
        // WPC-670. So a metade que este modulo escreve: a linha do desarmar
        // e de `crate::desarme`. Com o disco do WPC e com o do CARR, cujo
        // modelo mais longo levava a linha `Disco de origem` a 83 colunas
        // (WPC-679).
        let mut do_carr = discos()[0].clone();
        do_carr.modelo = "SAMSUNG MZVLW256HEHP-000L2".to_string();
        do_carr.tamanho_bytes = 256_060_514_304;
        let mut sobra = match descoberto() {
            DiscoDeOrigem::Descoberto(achado) => achado,
            DiscoDeOrigem::PorDeterminar(_) => unreachable!(),
        };
        sobra.sobra = Some("zfs_member".to_string());

        for (inicializacao_rapida, disco, arma_em_seguida) in [
            (InicializacaoRapida::Ativada, descoberto(), true),
            (InicializacaoRapida::NaoSeSabe, descoberto(), true),
            (
                InicializacaoRapida::Desativada,
                DiscoDeOrigem::PorDeterminar(SemNome::SemOraculo),
                false,
            ),
            (
                InicializacaoRapida::Desativada,
                DiscoDeOrigem::Descoberto(sobra.clone()),
                false,
            ),
        ] {
            for origem in [&discos()[0], &do_carr] {
                let saida = montar_o_resto(&PreVoo {
                    disco: &disco,
                    origem,
                    inicializacao_rapida,
                    chkdsk: Chkdsk::Acusou {
                        codigo: 1,
                        resumo: "x".to_string(),
                    },
                    arma_em_seguida,
                });
                for texto in saida.lines() {
                    assert!(texto.chars().count() <= 80, "linha longa: {texto}");
                }
            }
        }
    }

    #[test]
    fn o_registro_que_nao_diz_nao_vira_desativada() {
        // Ausencia de prova nunca vira o desfecho conveniente — o mesmo que o
        // ADR-0003 decidiu para imagem sem veredito.
        assert_eq!(
            InicializacaoRapida::do_registro(None),
            InicializacaoRapida::NaoSeSabe
        );

        let saida = montar_com(InicializacaoRapida::NaoSeSabe, Chkdsk::Limpo, descoberto());
        assert!(
            saida.contains(&linha("Inicializacao rapida", "nao se sabe")),
            "{saida}"
        );
        assert!(saida.contains(DESLIGAR_INICIALIZACAO_RAPIDA), "{saida}");
    }

    #[test]
    fn a_inicializacao_rapida_e_lida_do_numero_e_nao_de_frase() {
        assert_eq!(
            InicializacaoRapida::do_registro(Some(0)),
            InicializacaoRapida::Desativada
        );
        assert_eq!(
            InicializacaoRapida::do_registro(Some(1)),
            InicializacaoRapida::Ativada
        );
        // Qualquer coisa diferente de zero e ligada, e nao so o 1.
        assert_eq!(
            InicializacaoRapida::do_registro(Some(2)),
            InicializacaoRapida::Ativada
        );
    }

    #[test]
    fn o_chkdsk_e_julgado_pelo_codigo_de_saida_e_nunca_pelo_texto() {
        // O `chkdsk` desta maquina responde em portugues. Interpretar frase
        // traduzida e o erro que a E2 nomeou e que o parser do `bcdedit` foi
        // construido para evitar.
        let em_portugues = SaidaDeFerramenta {
            codigo: 0,
            texto: "Nao ha problemas no sistema de arquivos.".to_string(),
        };
        assert_eq!(Chkdsk::da_saida(&em_portugues), Chkdsk::Limpo);

        // O mesmo texto de sucesso com codigo diferente de zero: o codigo
        // ganha. Um `chkdsk` que dissesse "sem problemas" e saisse com 2 nao
        // conseguiu conferir.
        let mentiroso = SaidaDeFerramenta {
            codigo: 2,
            texto: "Nao ha problemas no sistema de arquivos.".to_string(),
        };
        assert!(matches!(
            Chkdsk::da_saida(&mentiroso),
            Chkdsk::Acusou { codigo: 2, .. }
        ));
    }

    #[test]
    fn o_chkdsk_que_acusou_diz_o_comando_para_agendar() {
        let acusou = Chkdsk::da_saida(&SaidaDeFerramenta {
            codigo: 1,
            texto: "Erros encontrados e corrigidos.\n\nOutra linha.\n".to_string(),
        });

        let saida = montar_com(InicializacaoRapida::Desativada, acusou, descoberto());
        assert!(
            saida.contains(&linha("Sistema de arquivos do C:", "com problemas")),
            "{saida}"
        );
        assert!(saida.contains("chkdsk C: /f"), "{saida}");
    }

    #[test]
    fn o_resumo_do_chkdsk_nao_despeja_cem_linhas_de_progresso() {
        // O `chkdsk` desta maquina imprime mais de cem linhas, quase todas
        // barra de progresso. Despejar tudo esconderia o resto do §5.2.
        let muitas: String = (0..200).map(|n| format!("linha {n}\n")).collect();
        let saida = SaidaDeFerramenta {
            codigo: 1,
            texto: muitas,
        };

        assert_eq!(saida.resumo(3), "linha 0 · linha 1 · linha 2");
    }

    // ────────────── o disco de origem, e de onde o nome veio ──────────────

    #[test]
    fn o_disco_descoberto_sai_com_o_modelo_e_o_tamanho_embaixo() {
        // A versao curta proposta na WPC-670 (07/12/2026): o disco, o modelo e o
        // tamanho, que e o que a pessoa reconhece. A fonte do nome vai para o
        // `arca.log`. O tamanho tem linha propria desde a WPC-679.
        let saida = saida_normal();

        assert!(
            saida.contains(&format!(
                "{}{}",
                linha("Disco de origem", "nvme0n1 · KINGSTON SNV3S500G"),
                linha("Tamanho do disco", "465,8 GB")
            )),
            "{saida}"
        );
    }

    #[test]
    fn a_divergencia_entre_as_duas_fontes_sai_numa_linha_a_parte() {
        // **SD-5: nunca resolvida em silencio.** Desde a WPC-670 a linha
        // `Disco de origem` traz so o disco, e a divergencia tem linha
        // propria — que diz o que a imagem diz e qual das duas vale.
        let saida = montar_com(
            InicializacaoRapida::Desativada,
            Chkdsk::Limpo,
            DiscoDeOrigem::Descoberto(NomeDoDisco {
                disco: Disco::novo("nvme0n1").unwrap(),
                origem: Origem::LidoDaSondagem {
                    modelo: "KINGSTON SNV3S500G".to_string(),
                    quando: Some(crate::duplos::momento("2026-08-23T21:14:07")),
                    divergencia: Some(crate::blkdev::Divergencia {
                        imagem: "2026-08-21_WindowsCompleto".to_string(),
                        disco: "nvme1n1".to_string(),
                    }),
                },
                sobra: None,
            }),
        );

        assert!(
            saida.contains(
                "\n  Na imagem 2026-08-21_WindowsCompleto este disco e nvme1n1; vale a sondagem.\n"
            ),
            "{saida}"
        );
        assert!(
            saida.contains(&linha("Disco de origem", "nvme0n1 · KINGSTON SNV3S500G")),
            "a linha do disco diz o nome que vale: {saida}"
        );
    }

    #[test]
    fn a_sobra_no_disco_de_origem_e_dita_no_ensaio() {
        // WPC-673: o `--dry-run` nao chega a recusar, e e por esta tela que
        // ele sabe que o backup de verdade seria recusado.
        let mut achado = match descoberto() {
            DiscoDeOrigem::Descoberto(achado) => achado,
            DiscoDeOrigem::PorDeterminar(_) => unreachable!(),
        };
        achado.sobra = Some("zfs_member".to_string());

        let ensaio = montar_com_desarme(
            InicializacaoRapida::Desativada,
            Chkdsk::Limpo,
            DiscoDeOrigem::Descoberto(achado.clone()),
            None,
        );
        assert!(
            ensaio.contains("O disco nvme0n1 tem uma sobra de outro sistema (zfs_member)"),
            "{ensaio}"
        );
        // Desde a WPC-677 o ARCA tira esta sobra, e o ensaio manda o comando.
        assert!(ensaio.contains("arca clean"), "{ensaio}");

        // No caminho que arma, a recusa vem logo abaixo e diz o mesmo: o
        // aviso seria a mesma frase duas vezes (WPC-670).
        let armando = montar_com(
            InicializacaoRapida::Desativada,
            Chkdsk::Limpo,
            DiscoDeOrigem::Descoberto(achado),
        );
        assert!(!armando.contains("sobra"), "{armando}");

        // Sem sobra, o caso de todo disco com tabela de particao, nada.
        let limpa = montar_com_desarme(
            InicializacaoRapida::Desativada,
            Chkdsk::Limpo,
            descoberto(),
            None,
        );
        assert!(!limpa.contains("sobra"), "{limpa}");
    }

    #[test]
    fn concordando_as_duas_fontes_a_tela_nao_fala_de_divergencia() {
        // Aviso que aparece sempre vira ruido, e a E10 ja pagou por essa licao
        // no `arca resultado`. O caso normal — uma fonte so, ou as duas
        // concordando — nao tem o que explicar.
        let saida = montar_com(
            InicializacaoRapida::Desativada,
            Chkdsk::Limpo,
            DiscoDeOrigem::Descoberto(NomeDoDisco {
                disco: Disco::novo("nvme0n1").unwrap(),
                origem: Origem::LidoDaSondagem {
                    modelo: "KINGSTON SNV3S500G".to_string(),
                    quando: Some(crate::duplos::momento("2026-08-23T21:14:07")),
                    divergencia: None,
                },
                sobra: None,
            }),
        );

        assert!(!saida.contains("Na imagem"), "{saida}");
        assert!(!saida.contains("DIVERGE"), "{saida}");
    }

    #[test]
    fn o_disco_por_determinar_e_dito_e_nao_chutado() {
        // "Nao da para saber com seguranca ainda" e uma resposta — desde que
        // escrita. O que nao pode e o ARCA inventar uma derivacao e a
        // documentar como descoberta.
        let ensaio = montar_com_desarme(
            InicializacaoRapida::Desativada,
            Chkdsk::Limpo,
            DiscoDeOrigem::PorDeterminar(SemNome::SemOraculo),
            None,
        );

        assert!(
            ensaio.contains(&format!(
                "{}{}",
                linha("Disco de origem", "por determinar · KINGSTON SNV3S500G"),
                linha("Tamanho do disco", "465,8 GB")
            )),
            "{ensaio}"
        );
        assert!(
            ensaio.contains(
                "\n  O dispositivo nao tem a lista de discos deste computador. Rode: arca sondar\n"
            ),
            "o ensaio tem de dizer o que fazer:\n{ensaio}"
        );
        assert!(
            !ensaio.contains("nvme0n1"),
            "o pre-voo chutou um nome de disco:\n{ensaio}"
        );

        // No caminho que arma, quem diz o motivo e a recusa logo abaixo.
        let armando = montar_com(
            InicializacaoRapida::Desativada,
            Chkdsk::Limpo,
            DiscoDeOrigem::PorDeterminar(SemNome::SemOraculo),
        );
        assert!(!armando.contains("arca sondar"), "{armando}");
    }

    #[test]
    fn cada_recusa_do_pre_voo_tem_mensagem_propria() {
        let todas = [
            RecusaDoPreVoo::NomeJaUsado {
                nome: "X".to_string(),
                e_residuo: false,
                dono: Dono::Desconhecido,
            },
            RecusaDoPreVoo::NomeJaUsado {
                nome: "X".to_string(),
                e_residuo: true,
                dono: Dono::Outro(NomeDoComputador::novo("WPC").unwrap()),
            },
            RecusaDoPreVoo::SemEspaco(estimar(&pastas(), &sem_donos(), &discos()[0], 0)),
            RecusaDoPreVoo::DispositivoPartido {
                vault: 'E',
                boot: 'R',
            },
        ];

        for recusa in todas {
            let mensagem = recusa.to_string();
            assert!(
                mensagem.chars().count() > 40,
                "{recusa:?} sem mensagem propria"
            );
            // WPC-670: o identificador da regra fica no codigo e nos testes.
            for id in ["(B-", "(C-", "B-10", "bcdedit", "MD5SUMS"] {
                assert!(!mensagem.contains(id), "`{id}` na recusa: {mensagem}");
            }
        }
    }
}
