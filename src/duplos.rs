//! Duplos das portas, para teste sem hardware.
//!
//! Existem porque o que precisa de teste no ARCA — o parser do `bcdedit`, o
//! validador da receita, a regra de espaco, a leitura do desfecho — nao pode
//! depender de um dispositivo conectado nem de um reinicio. Cada duplo
//! substitui uma porta de [`crate::portas`] e nada mais.

use crate::erro::{Erro, Resultado, erro_de_arquivo};
use crate::portas::{
    Arquivos, Console, DiscoFisico, Discos, Entrada, Entropia, Firmware, Medida, OQueHa,
    Privilegios, Relogio, SaidaDeFerramenta, Sistema, TipoDeMidia, Volume,
};
use chrono::{DateTime, Local, NaiveDateTime, TimeZone};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, VecDeque};
use std::path::{Path, PathBuf};

/// Um momento a partir de um `2026-08-21T12:56:31`.
pub fn momento(iso: &str) -> DateTime<Local> {
    let ingenuo = NaiveDateTime::parse_from_str(iso, "%Y-%m-%dT%H:%M:%S")
        .expect("momento em formato ISO-8601 sem fuso");
    Local.from_local_datetime(&ingenuo).unwrap()
}

/// Um relogio que nao anda. Ver S-6: no ARCA o tempo nunca decide nada, o que
/// torna um relogio parado suficiente para todo teste.
pub struct RelogioParado {
    momento: DateTime<Local>,
}

impl RelogioParado {
    /// A partir de um `2026-08-22T11:42:03`.
    pub fn em(momento_iso: &str) -> RelogioParado {
        RelogioParado {
            momento: momento(momento_iso),
        }
    }
}

impl Relogio for RelogioParado {
    fn agora(&self) -> DateTime<Local> {
        self.momento
    }
}

/// Uma entropia de mentira: entrega os bytes que lhe deram, ou recusa.
///
/// Existe porque um teste sobre o `estado.json` precisa saber que selo
/// esperar, e um gerador de verdade nunca deixaria. Sabe fazer as duas coisas
/// que importam: entregar bytes conhecidos e **recusar** — sem o segundo, o
/// caminho em que a falta de entropia vira um selo de zeros ficaria sem teste,
/// e zeros sao o selo de ensaio.
pub struct EntropiaDeMentira {
    bytes: Vec<u8>,
    recusar: bool,
}

impl EntropiaDeMentira {
    pub fn com(bytes: &[u8]) -> EntropiaDeMentira {
        EntropiaDeMentira {
            bytes: bytes.to_vec(),
            recusar: false,
        }
    }

    pub fn recusando() -> EntropiaDeMentira {
        EntropiaDeMentira {
            bytes: Vec::new(),
            recusar: true,
        }
    }
}

impl Entropia for EntropiaDeMentira {
    fn preencher(&self, destino: &mut [u8]) -> Resultado<()> {
        if self.recusar {
            return Err(Erro::EntropiaIndisponivel {
                estado: -1073741823,
            });
        }

        // Preencher parcialmente e o que a porta proibe: ou vai tudo, ou
        // falha. Um duplo mais frouxo que o contrato esconderia justamente o
        // caso em que o selo sai com zeros no fim.
        if destino.len() != self.bytes.len() {
            panic!(
                "a entropia de mentira tem {} byte(s) e pediram {}",
                self.bytes.len(),
                destino.len()
            );
        }

        destino.copy_from_slice(&self.bytes);
        Ok(())
    }
}

/// Um firmware de mentira: devolve o texto que lhe deram e guarda o que
/// mandaram executar.
///
/// Sabe fazer tres coisas que o `bcdedit` de verdade faz e que os testes
/// precisam reproduzir: responder de um jeito **antes** de uma escrita e de
/// outro **depois** dela — que e como se testa C-3 sem hardware —, recusar o
/// `/enum` como ele recusa sem privilegio, e recusar a escrita como ele recusa
/// quando nao ha o que apagar.
#[derive(Default)]
pub struct FirmwareDeMentira {
    respostas: BTreeMap<String, String>,

    /// O que o `/enum` passa a responder depois da primeira escrita. E assim
    /// que um firmware que **obedeceu** se comporta, e sem isso nao ha como
    /// testar a releitura de C-3.
    respostas_depois: BTreeMap<String, String>,

    /// Como o `bcdedit` recusa um `/enum`: sem privilegio, ele escreve "Acesso
    /// negado" na saida padrao e sai com codigo 1.
    recusa_do_enumerar: Option<Erro>,

    /// A outra forma de recusa, medida em 27/08/2026: o `bcdedit` **lista
    /// tudo** e sai com codigo 1, com a mensagem colada depois da listagem —
    /// em todo alvo, enquanto a entrada `ARCA` apontar para uma particao que
    /// nao existe mais (C-15). O duplo responde o que responderia, e embrulha
    /// em `FerramentaRecusou` com esse codigo.
    recusa_no_fim: Option<(i32, String)>,

    /// Como o `bcdedit` recusa uma escrita. Medido: apagar um `bootsequence`
    /// que nao existe sai com codigo 1 **sem mudar nada**.
    recusa_do_executar: Option<Erro>,

    /// O `{fwbootmgr}` **modelado**, em vez de respondido de cor.
    ///
    /// As duas formas anteriores — resposta fixa, e uma resposta antes da
    /// primeira escrita e outra depois — chegaram ao limite na E7, e o limite
    /// vale ser registrado: um comando que **desarma e depois arma** escreve
    /// duas vezes no mesmo alvo, e as duas escritas esperam respostas
    /// contrarias. Com "a primeira escrita vira a chave para sempre", o
    /// `/deletevalue` do desarmar ja produzia a resposta do armar, e o
    /// desarmar falhava dizendo que a marca sobreviveu.
    ///
    /// Aqui o duplo guarda o `bootsequence` como estado e o aplica: `/set`
    /// poe, `/deletevalue` tira, e o `/enum` conta o que ha. E o que o
    /// `bcdedit` de verdade faz — inclusive sair com codigo 1 ao apagar o que
    /// nao existe, que e o comportamento medido na E4.
    fwbootmgr: Option<RefCell<Fwbootmgr>>,

    /// A entrada que um `/copy {bootmgr}` cria, **modelada** (WPC-664).
    ///
    /// Até a WPC-664 o duplo respondia ao `/copy` com texto vazio, e nenhum
    /// teste com duplos passava pela criação: ela só rodava no teste de
    /// hardware da E10. Com o `arca sondar` criando a entrada num computador
    /// novo, a criação virou caminho comum, e o duplo passou a fazer o que o
    /// `bcdedit` faz — ver [`FirmwareDeMentira::copiando_o_bootmgr_para`].
    copia: Option<RefCell<EntradaCopiada>>,

    /// Ver [`FirmwareDeMentira::respondendo_exito_sem_gravar_o_device`].
    device_nao_grava: bool,

    pub executados: RefCell<Vec<Vec<String>>>,
}

/// A entrada que o `/copy {bootmgr}` cria, com os três campos que a criação
/// escreve e relê.
#[derive(Debug, Clone)]
struct EntradaCopiada {
    identificador: String,

    /// Se o `/copy` já aconteceu. Antes dele a entrada não existe, e o
    /// `/enum` não a mostra.
    criada: bool,

    device: String,
    path: String,
    descricao: String,
}

/// Um bloco de entrada de boot como o `bcdedit` deste computador o escreve, só
/// com os campos que o ARCA lê: identificador, `device`, `path` e
/// `description`.
pub fn bloco_de_entrada(identificador: &str, descricao: &str, device: &str, path: &str) -> String {
    format!(
        "\r\nGerenciador de Inicialização do Windows\r\n\
         ---------------------------------------\r\n\
         identificador           {identificador}\r\n\
         device                  {device}\r\n\
         path                    {path}\r\n\
         description             {descricao}\r\n"
    )
}

// As fixtures de firmware dos testes de `prepare` e de
// `entrada_de_firmware`. Moravam copiadas nos dois (WPC-664) e viraram um
// lugar so na WPC-656. Os tres primeiros sao escritos por extenso, e nao
// importados de `entrada_de_firmware`: o teste que confere o que o codigo
// manda ao `bcdedit` nao pode tirar do proprio codigo o que ele espera.

/// O objeto do `bcdedit` que guarda a ordem permanente.
pub const FWBOOTMGR: &str = "{fwbootmgr}";

/// De onde a entrada nova e copiada.
pub const BOOTMGR: &str = "{bootmgr}";

/// O alvo do `/enum` que traz as entradas de firmware.
pub const FIRMWARE: &str = "firmware";

/// O identificador da entrada `ARCA` deste computador, como o `bcdedit` o
/// escreveu na captura.
pub const GUID_DA_ENTRADA: &str = "{f4057bd0-65a4-11f1-b0f1-aa4ed9bd2b34}";

/// A mensagem com que o `bcdedit` deste computador fechou toda listagem em
/// 27/08/2026.
pub const DISPOSITIVO_INEXISTENTE: &str = "Foi especificado um dispositivo inexistente.";

/// Um `{fwbootmgr}` com a ordem permanente desta mesa e nada mais.
pub fn ordem_desta_mesa() -> String {
    format!(
        "\r\nGerenciador de Inicialização de Firmware\r\n\
         ----------------------------------------\r\n\
         identificador           {FWBOOTMGR}\r\n\
         displayorder            {BOOTMGR}\r\n\
         timeout                 1\r\n"
    )
}

/// Um bloco de entrada de boot, com os tres campos que a releitura de
/// [`crate::entrada_de_firmware::criar_a_entrada`] confere, no
/// [`GUID_DA_ENTRADA`].
pub fn entrada_com(descricao: &str, device: &str, path: &str) -> String {
    bloco_de_entrada(GUID_DA_ENTRADA, descricao, device, path)
}

/// O estado do `{fwbootmgr}` que o duplo modela.
#[derive(Debug, Clone)]
struct Fwbootmgr {
    ordem_permanente: Vec<String>,
    bootsequence: Vec<String>,
}

impl Fwbootmgr {
    /// Como o `bcdedit` deste computador enumera o gerenciador de firmware.
    fn como_o_bcdedit_escreve(&self) -> String {
        let mut saida = String::from(
            "\r\nGerenciador de Inicialização de Firmware\r\n\
             ----------------------------------------\r\n\
             identificador           {fwbootmgr}\r\n",
        );

        for (campo, valores) in [
            ("displayorder", &self.ordem_permanente),
            ("bootsequence", &self.bootsequence),
        ] {
            for (indice, valor) in valores.iter().enumerate() {
                if indice == 0 {
                    saida.push_str(&format!("{campo:<24}{valor}\r\n"));
                } else {
                    saida.push_str(&format!("{:<24}{valor}\r\n", ""));
                }
            }
        }

        saida.push_str("timeout                 1\r\n");
        saida
    }
}

impl FirmwareDeMentira {
    pub fn novo() -> FirmwareDeMentira {
        FirmwareDeMentira::default()
    }

    /// Ensina o duplo a responder a um `/enum <alvo>`.
    pub fn respondendo(mut self, alvo: &str, saida: &str) -> FirmwareDeMentira {
        self.respostas.insert(alvo.to_string(), saida.to_string());
        self
    }

    /// O que o `/enum <alvo>` responde **depois** de a primeira escrita ter
    /// acontecido — um firmware que obedeceu.
    pub fn respondendo_depois(mut self, alvo: &str, saida: &str) -> FirmwareDeMentira {
        self.respostas_depois
            .insert(alvo.to_string(), saida.to_string());
        self
    }

    pub fn recusando_o_enumerar(mut self, recusa: Erro) -> FirmwareDeMentira {
        self.recusa_do_enumerar = Some(recusa);
        self
    }

    /// O `bcdedit` de 27/08/2026: lista tudo e sai com `codigo`, com a
    /// `mensagem` colada depois da listagem, em **todo** `/enum`.
    pub fn listando_e_recusando_no_fim(mut self, codigo: i32, mensagem: &str) -> FirmwareDeMentira {
        self.recusa_no_fim = Some((codigo, mensagem.to_string()));
        self
    }

    pub fn recusando_o_executar(mut self, recusa: Erro) -> FirmwareDeMentira {
        self.recusa_do_executar = Some(recusa);
        self
    }

    /// Modela o `{fwbootmgr}` em vez de responder de cor: o `/set` poe a
    /// marca, o `/deletevalue` tira, e o `/enum` conta o que ha.
    ///
    /// E o que um comando que **desarma e depois arma** exige — ver o campo
    /// `FirmwareDeMentira::fwbootmgr`.
    pub fn modelando_o_fwbootmgr(mut self, ordem_permanente: &[&str]) -> FirmwareDeMentira {
        self.fwbootmgr = Some(RefCell::new(Fwbootmgr {
            ordem_permanente: ordem_permanente.iter().map(|o| o.to_string()).collect(),
            bootsequence: Vec::new(),
        }));
        self
    }

    /// Ensina o `/copy {bootmgr} /d <nome>` a criar uma entrada com este
    /// `identificador`, como o `bcdedit` medido em 23/08/2026 faz:
    ///
    /// - a resposta traz o identificador entre chaves, que é por onde o ARCA o
    ///   acha (`entrada_de_firmware`);
    /// - a entrada nasce copiada do `{bootmgr}` da captura deste computador —
    ///   `device` e `path` do Windows — com a descrição pedida;
    /// - e **entra sozinha no fim da ordem permanente**, se ela estiver
    ///   modelada. É o achado da medição, e o que C-5 manda desfazer.
    ///
    /// Depois do `/copy`, os `/set` dessa entrada mudam os campos dela, o
    /// `/enum firmware` a lista depois das outras, e o `/enum <identificador>`
    /// a devolve sozinha.
    pub fn copiando_o_bootmgr_para(mut self, identificador: &str) -> FirmwareDeMentira {
        self.copia = Some(RefCell::new(EntradaCopiada {
            identificador: identificador.to_string(),
            criada: false,
            device: r"partition=\Device\HarddiskVolume1".to_string(),
            path: r"\EFI\Microsoft\Boot\bootmgfw.efi".to_string(),
            descricao: String::new(),
        }));
        self
    }

    /// O `bcdedit` medido em 25/08/2026, num Kingston DataTraveler Max: ao
    /// `/set <entrada> device` ele responde "A operação foi concluída com
    /// êxito", código 0, e **mantém o valor antigo**.
    ///
    /// As outras escritas da entrada copiada continuam pegando **neste
    /// duplo**, e isso é escolha dele, para isolar a recusa do `device`: o que
    /// o `path` e a `description` fizeram naquela data não está registrado.
    ///
    /// Existe desde 09/12/2026 (WPC-693). Até ali só um embrulho local de
    /// `entrada_de_firmware` fazia isso, e as bancadas dos comandos guardam
    /// este duplo pelo tipo: nenhum comando inteiro chegava à recusa da
    /// releitura numa entrada recém-criada, que é onde o `arca prepare` e o
    /// `arca sondar` a encontram.
    pub fn respondendo_exito_sem_gravar_o_device(mut self) -> FirmwareDeMentira {
        self.device_nao_grava = true;
        self
    }

    /// Aplica à entrada copiada o que o `bcdedit` faria. `None` quando a
    /// escrita não é sobre ela.
    fn aplicar_a_copia(&self, argumentos: &[&str]) -> Option<String> {
        let copia = self.copia.as_ref()?;
        match argumentos {
            ["/copy", "{bootmgr}", "/d", descricao] => {
                let identificador = {
                    let mut copia = copia.borrow_mut();
                    copia.criada = true;
                    copia.descricao = descricao.to_string();
                    copia.identificador.clone()
                };
                if let Some(modelo) = &self.fwbootmgr {
                    modelo
                        .borrow_mut()
                        .ordem_permanente
                        .push(identificador.clone());
                }
                Some(format!(
                    "A entrada foi copiada com sucesso para {identificador}."
                ))
            }
            ["/set", alvo, campo, valor] => {
                let mut copia = copia.borrow_mut();
                if !copia.criada || !copia.identificador.eq_ignore_ascii_case(alvo) {
                    return None;
                }
                match *campo {
                    // A resposta de "êxito" sai logo abaixo, gravando ou não.
                    "device" if self.device_nao_grava => {}
                    "device" => copia.device = valor.to_string(),
                    "path" => copia.path = valor.to_string(),
                    "description" => copia.descricao = valor.to_string(),
                    _ => return None,
                }
                Some("A operação foi concluída com êxito.".to_string())
            }
            _ => None,
        }
    }

    /// O bloco da entrada copiada, se o `/copy` já aconteceu.
    fn bloco_da_copia(&self) -> Option<(String, String)> {
        let copia = self.copia.as_ref()?.borrow();
        copia.criada.then(|| {
            (
                copia.identificador.clone(),
                bloco_de_entrada(
                    &copia.identificador,
                    &copia.descricao,
                    &copia.device,
                    &copia.path,
                ),
            )
        })
    }

    fn ja_escreveu(&self) -> bool {
        !self.executados.borrow().is_empty()
    }

    /// O que se mandou o `bcdedit` executar, na ordem.
    ///
    /// Existe para cobrar que a escrita **aconteceu** — que e o que separa
    /// "nao precisava" de "nao fez", e o que uma leitura do modelo depois nao
    /// distingue: uma ordem ja certa fica igual nos dois casos.
    pub fn executados(&self) -> Vec<Vec<String>> {
        self.executados.borrow().clone()
    }

    /// A ordem permanente como o modelo a tem agora.
    ///
    /// So responde com [`FirmwareDeMentira::modelando_o_fwbootmgr`] ligado —
    /// sem modelo nao ha estado a inspecionar, e devolver uma lista vazia
    /// faria um teste passar por engano.
    pub fn ordem_permanente(&self) -> Vec<String> {
        self.fwbootmgr
            .as_ref()
            .expect("`ordem_permanente` exige `modelando_o_fwbootmgr`")
            .borrow()
            .ordem_permanente
            .clone()
    }

    /// Aplica ao modelo o que o `bcdedit` faria, e diz se a chamada teria
    /// saido com codigo zero.
    ///
    /// `None` quando esta escrita nao e do `{fwbootmgr}` modelado — e quem
    /// responde por ela e o caminho de sempre, com a
    /// [`FirmwareDeMentira::recusando_o_executar`] se houver uma.
    ///
    /// **O `_` devolvia `Some(true)`, e a revisao pegou.** Com isso, o
    /// `recusa_do_executar` ficava morto sempre que o modelo estivesse ligado:
    /// um teste escrito como `.modelando_o_fwbootmgr(...).recusando_o_executar(
    /// acesso_negado())` — que e a forma natural de exercitar um `/set
    /// description` ou `/set device` que falha — passava verde com a recusa
    /// nunca disparando. Dois construtores que parecem compor e nao compõem
    /// sao piores do que um que nao existe.
    fn aplicar_ao_modelo(&self, argumentos: &[&str]) -> Option<bool> {
        let modelo = self.fwbootmgr.as_ref()?;
        match argumentos {
            ["/set", "{fwbootmgr}", "bootsequence", entradas @ ..] => {
                modelo.borrow_mut().bootsequence = entradas.iter().map(|e| e.to_string()).collect();
                Some(true)
            }
            ["/deletevalue", "{fwbootmgr}", "bootsequence"] => {
                let mut modelo = modelo.borrow_mut();
                let havia = !modelo.bootsequence.is_empty();
                modelo.bootsequence.clear();
                // Medido na E4: apagar o que nao existe sai com codigo 1 e nao
                // muda nada. E o caso normal, e e ele que um desarmar ingenuo
                // transformaria em falha.
                Some(havia)
            }
            // Medido a mao em 23/08/2026, e o help do `bcdedit` diz a mesma
            // coisa: **move para o topo se ja estiver na lista, e insere se
            // nao estiver.** Nada sai da ordem, e a chamada sai com codigo 0
            // inclusive quando nao muda nada — que e o caso idempotente de
            // C-13.
            [
                "/set",
                "{fwbootmgr}",
                "displayorder",
                identificador,
                "/addfirst",
            ] => {
                let mut modelo = modelo.borrow_mut();
                modelo
                    .ordem_permanente
                    .retain(|id| !id.eq_ignore_ascii_case(identificador));
                modelo.ordem_permanente.insert(0, identificador.to_string());
                Some(true)
            }
            // Medido a mão em 23/08/2026, com a entrada recém-copiada: sai da
            // ordem, `exit 0`, e a segunda passada não muda nada — sai com
            // código 0 também.
            [
                "/set",
                "{fwbootmgr}",
                "displayorder",
                identificador,
                "/remove",
            ] => {
                modelo
                    .borrow_mut()
                    .ordem_permanente
                    .retain(|id| !id.eq_ignore_ascii_case(identificador));
                Some(true)
            }
            // Escrita em outro alvo — a descricao de C-4, o `device` de C-6.
            // O modelo so conhece o `{fwbootmgr}`.
            _ => None,
        }
    }
}

impl Firmware for FirmwareDeMentira {
    fn enumerar(&self, alvo: &str) -> Resultado<String> {
        if let Some(recusa) = &self.recusa_do_enumerar {
            return Err(clonar_a_recusa(recusa));
        }

        let texto = self.o_que_o_enum_responde(alvo);

        // A forma de 27/08/2026: a listagem inteira, a mensagem, e o codigo
        // — e o adaptador de verdade embrulha os tres em `FerramentaRecusou`.
        match &self.recusa_no_fim {
            Some((codigo, mensagem)) => Err(Erro::FerramentaRecusou {
                ferramenta: "bcdedit",
                codigo: *codigo,
                saida: format!("{texto}{mensagem}\r\n"),
            }),
            None => Ok(texto),
        }
    }

    fn executar(&self, argumentos: &[&str]) -> Resultado<String> {
        self.executados
            .borrow_mut()
            .push(argumentos.iter().map(|a| a.to_string()).collect());

        // A recusa injetada vem **antes** do modelo, e nao depois: quem a
        // pediu quer exercitar um `bcdedit` que recusa, e o modelo nao pode
        // engoli-la.
        if let Some(recusa) = &self.recusa_do_executar {
            return Err(clonar_a_recusa(recusa));
        }

        if let Some(resposta) = self.aplicar_a_copia(argumentos) {
            return Ok(resposta);
        }

        if let Some(deu_certo) = self.aplicar_ao_modelo(argumentos) {
            if deu_certo {
                return Ok("A operação foi concluída com êxito.".to_string());
            }
            // A recusa medida em 22/08/2026, com o `{fwbootmgr}` sem
            // `bootsequence`: codigo 1, e nada muda.
            return Err(Erro::FerramentaRecusou {
                ferramenta: "bcdedit",
                codigo: 1,
                saida: "Erro ao tentar excluir o elemento de dados especificado.\nElemento não encontrado.".to_string(),
            });
        }

        Ok(String::new())
    }
}

impl FirmwareDeMentira {
    /// O texto que o `/enum <alvo>` responde, antes de qualquer recusa.
    fn o_que_o_enum_responde(&self, alvo: &str) -> String {
        // A entrada copiada responde por si mesma no `/enum {guid}`, e entra
        // no fim do `/enum firmware`, depois das que o teste deu.
        match self.bloco_da_copia() {
            Some((identificador, bloco)) if identificador.eq_ignore_ascii_case(alvo) => bloco,
            Some((_, bloco)) if alvo == "firmware" => {
                self.o_que_o_enum_responde_sem_a_copia(alvo) + &bloco
            }
            _ => self.o_que_o_enum_responde_sem_a_copia(alvo),
        }
    }

    fn o_que_o_enum_responde_sem_a_copia(&self, alvo: &str) -> String {
        // **Os dois alvos nao respondem a mesma coisa, e o duplo os tratava
        // como se respondessem.** Medido em 23/08/2026, rodando o comando de
        // verdade: `/enum {fwbootmgr}` devolve o bloco do gerenciador
        // **sozinho**, e `/enum firmware` devolve o gerenciador **e** as
        // entradas. Com os dois iguais aqui, `crate::ordem` passava nos testes
        // lendo o alvo errado e saia com um GUID onde a tela promete um nome.
        if let Some(modelo) = &self.fwbootmgr {
            if alvo == "{fwbootmgr}" {
                return modelo.borrow().como_o_bcdedit_escreve();
            }
            if alvo == "firmware" {
                let mut saida = modelo.borrow().como_o_bcdedit_escreve();
                if let Some(entradas) = self.respostas.get(alvo) {
                    saida.push_str(entradas);
                }
                return saida;
            }
        }

        if self.ja_escreveu() {
            if let Some(saida) = self.respostas_depois.get(alvo) {
                return saida.clone();
            }
        }
        self.respostas.get(alvo).cloned().unwrap_or_default()
    }
}

/// O [`Erro`] nao e `Clone` — ele carrega `io::Error`, que nao e —, e o duplo
/// precisa devolver a mesma recusa mais de uma vez. Aqui so as variantes que
/// o `bcdedit` produz interessam; qualquer outra vira uma recusa generica,
/// visivelmente rotulada, em vez de um `unwrap` escondido.
fn clonar_a_recusa(recusa: &Erro) -> Erro {
    match recusa {
        Erro::FerramentaRecusou {
            ferramenta,
            codigo,
            saida,
        } => Erro::FerramentaRecusou {
            ferramenta,
            codigo: *codigo,
            saida: saida.clone(),
        },
        outro => Erro::FerramentaRecusou {
            ferramenta: "duplo",
            codigo: -1,
            saida: outro.to_string(),
        },
    }
}

/// Um volume de mentira, identificado pelo rotulo.
///
/// A descoberta do dispositivo so olha rotulo (S-3); a letra existe para
/// montar caminho de arquivo do lado Windows. O resto e enfeite crivel.
pub fn volume(rotulo: &str, letra: char, total_bytes: u64, livre_bytes: u64) -> Volume {
    Volume {
        rotulo: Some(rotulo.to_string()),
        letra: Some(letra),
        sistema_de_arquivos: "NTFS".to_string(),
        total_bytes,
        livre_bytes,
    }
}

/// Discos de mentira, com os volumes e os discos que o teste quiser.
#[derive(Default)]
pub struct DiscosDeMentira {
    pub volumes: Vec<Volume>,
    pub discos: Vec<DiscoFisico>,

    /// Quantas vezes [`Discos::discos_fisicos`] foi chamado.
    ///
    /// Existe desde 28/09/2026 (WPC-53): a consulta custa uns 2 s de WMI, e o
    /// `arca verify` sem `--completo` nao arma e nao a deve pagar. Sem
    /// contador, "nao consultou" nao tem como ser dito por um teste — o duplo
    /// responde igual se ninguem perguntar.
    pub consultas_aos_discos: Cell<usize>,
}

impl DiscosDeMentira {
    /// Um dispositivo ARCA inteiro: `ARCAVAULT` e `ARCABOOT`, como o §4 do PRD
    /// descreve.
    ///
    /// Os dois rotulos vem no **mesmo disco fisico**, como nesta mesa. Um
    /// duplo em que eles estivessem em discos diferentes reprovaria o pre-voo
    /// da E6 em todo teste.
    pub fn com_dispositivo() -> DiscosDeMentira {
        DiscosDeMentira {
            volumes: vec![
                volume("Windows", 'C', 498_701_692_928, 387_131_686_912),
                volume("ARCAVAULT", 'E', 254_379_290_624, 176_291_147_776),
                volume("ARCABOOT", 'R', 1_673_527_296, 1_101_361_152),
            ],
            discos: discos_desta_mesa(),
            ..DiscosDeMentira::default()
        }
    }

    pub fn com_volumes(volumes: Vec<Volume>) -> DiscosDeMentira {
        DiscosDeMentira {
            volumes,
            ..DiscosDeMentira::default()
        }
    }

    pub fn com_discos(mut self, discos: Vec<DiscoFisico>) -> DiscosDeMentira {
        self.discos = discos;
        self
    }
}

/// Os dois discos deste computador, medidos pelo WMI em 22/08/2026, com a medida
/// do `MSFT_Disk` acrescentada em 23/08/2026.
///
/// Numeros de verdade, e nao redondos: um teste que passe com
/// `498_700_000_000` e falhe com o tamanho real nao esta testando nada.
///
/// **Os dois tamanhos do mesmo disco estao aqui de proposito.** O
/// `tamanho_bytes` e o `Win32_DiskDrive.Size`, e a `medida` e o
/// `MSFT_Disk.Size`: no `KINGSTON SNV3S500G` eles diferem em 2.612.736 bytes,
/// e e nessa diferenca que R-7 tropecaria se medisse as duas pontas em reguas
/// diferentes. Um duplo que trouxesse o mesmo numero nos dois campos faria
/// todo teste de R-7 passar sem exercitar nada. Ver [`crate::gpt`].
pub fn discos_desta_mesa() -> Vec<DiscoFisico> {
    vec![
        DiscoFisico {
            indice: 0,
            modelo: "KINGSTON SNV3S500G".to_string(),
            tamanho_bytes: 500_105_249_280,
            medida: Some(Medida {
                bytes: 500_107_862_016,
                bytes_por_setor: 512,
            }),
            em_uso_bytes: 112_973_562_368,
            letras: vec!['C'],
        },
        DiscoFisico {
            indice: 1,
            modelo: "KGSSE100 256 SCSI Disk Device".to_string(),
            tamanho_bytes: 256_052_966_400,
            medida: Some(Medida {
                bytes: 256_060_514_304,
                bytes_por_setor: 512,
            }),
            em_uso_bytes: 78_660_457_472,
            letras: vec!['E', 'R'],
        },
    ]
}

impl Discos for DiscosDeMentira {
    fn volumes(&self) -> Resultado<Vec<Volume>> {
        Ok(self.volumes.clone())
    }

    fn discos_fisicos(&self) -> Resultado<Vec<DiscoFisico>> {
        self.consultas_aos_discos
            .set(self.consultas_aos_discos.get() + 1);
        Ok(self.discos.clone())
    }
}

/// Um sistema de arquivos na memoria. A escrita e atomica de graca: ou a
/// entrada do mapa mudou, ou nao.
///
/// Os diretorios sao **implicitos**: gravar `E:\imagem\MD5SUMS` faz `E:\`
/// listar `imagem` como diretorio, sem que ninguem precise cria-lo. E o que
/// torna crivel montar uma arvore de imagens em tres linhas de teste — e um
/// diretorio de verdade tambem so existe porque alguma coisa esta dentro
/// dele. [`ArquivosEmMemoria::com_pasta_vazia`] cobre o caso restante.
#[derive(Default)]
pub struct ArquivosEmMemoria {
    conteudo: RefCell<BTreeMap<PathBuf, String>>,
    diretorios: RefCell<Vec<PathBuf>>,
    datas: RefCell<BTreeMap<PathBuf, DateTime<Local>>>,

    /// Todo caminho que alguem tentou lê ou olhar, na ordem.
    ///
    /// Existe por causa de C-1: "sem consultar estado nenhum" so vira teste
    /// se der para perguntar ao duplo o que foi consultado. Sem isto, um teste
    /// de C-1 provaria no maximo que o `estado.json` nao **mudou** — e o
    /// requisito nao e sobre mudar, e sobre nem olhar.
    consultados: RefCell<Vec<PathBuf>>,

    /// Todo caminho em que alguem escreveu, criou, renomeou ou copiou para,
    /// na ordem.
    ///
    /// Existe pelo outro lado de `consultados`: "o ensaio nao escreve nada"
    /// (PR-7) e "um `--iso` recusado nao escreve na pasta do ARCA" (WPC-220)
    /// so viram teste se der para perguntar ao duplo o que foi escrito.
    escritos: RefCell<Vec<PathBuf>>,

    /// Cada copia, de onde para onde, na ordem.
    ///
    /// Existe desde a WPC-220, quando o `--iso` passou a ser copiado para o
    /// pacote guardado: o guardado e o `--iso` ficam com o mesmo conteudo, e
    /// so a origem da copia de PR-3 diz de qual dos dois ela saiu.
    copiados: RefCell<Vec<(PathBuf, PathBuf)>>,

    /// O tamanho que a listagem diz de um arquivo, no lugar do comprimento do
    /// conteudo. Existe para o `.parcial` de meio giga do `arca prepare`
    /// (PR-7), que nenhum teste vai guardar numa `String`.
    tamanhos: RefCell<BTreeMap<PathBuf, u64>>,

    pub espaco_livre: u64,
}

impl ArquivosEmMemoria {
    pub fn novo() -> ArquivosEmMemoria {
        ArquivosEmMemoria::default()
    }

    pub fn com(self, caminho: impl Into<PathBuf>, conteudo: &str) -> ArquivosEmMemoria {
        self.conteudo
            .borrow_mut()
            .insert(caminho.into(), conteudo.to_string());
        self
    }

    /// Um arquivo cuja listagem diz `bytes`, seja qual for o conteudo. Ver
    /// `tamanhos`.
    pub fn com_tamanho(
        self,
        caminho: impl Into<PathBuf>,
        conteudo: &str,
        bytes: u64,
    ) -> ArquivosEmMemoria {
        let caminho = caminho.into();
        self.tamanhos.borrow_mut().insert(caminho.clone(), bytes);
        self.com(caminho, conteudo)
    }

    /// Uma pasta sem nada dentro — o residuo de um backup interrompido cedo
    /// demais para ter escrito o primeiro arquivo.
    pub fn com_pasta_vazia(self, caminho: impl Into<PathBuf>) -> ArquivosEmMemoria {
        self.diretorios.borrow_mut().push(caminho.into());
        self
    }

    /// Carimba uma data num caminho, para os testes que exibem data de imagem.
    pub fn datado(self, caminho: impl Into<PathBuf>, momento_iso: &str) -> ArquivosEmMemoria {
        self.datas
            .borrow_mut()
            .insert(caminho.into(), momento(momento_iso));
        self
    }

    pub fn conteudo_de(&self, caminho: impl AsRef<Path>) -> Option<String> {
        self.conteudo.borrow().get(caminho.as_ref()).cloned()
    }

    /// Se alguem chegou a olhar para este caminho — lendo ou perguntando se
    /// existe. E o que torna C-1 verificavel.
    pub fn foi_consultado(&self, caminho: impl AsRef<Path>) -> bool {
        let caminho = caminho.as_ref();
        self.consultados
            .borrow()
            .iter()
            .any(|consultado| consultado == caminho)
    }

    fn anotar_consulta(&self, caminho: &Path) {
        self.consultados.borrow_mut().push(caminho.to_path_buf());
    }

    /// Os caminhos escritos, criados, renomeados ou copiados para, na ordem.
    pub fn escritos(&self) -> Vec<PathBuf> {
        self.escritos.borrow().clone()
    }

    /// As copias feitas, de onde para onde, na ordem.
    pub fn copiados(&self) -> Vec<(PathBuf, PathBuf)> {
        self.copiados.borrow().clone()
    }

    /// Se alguem escreveu neste caminho, de qualquer forma.
    pub fn foi_escrito(&self, caminho: impl AsRef<Path>) -> bool {
        let caminho = caminho.as_ref();
        self.escritos
            .borrow()
            .iter()
            .any(|escrito| escrito == caminho)
    }

    fn anotar_escrita(&self, caminho: &Path) {
        self.escritos.borrow_mut().push(caminho.to_path_buf());
    }

    /// O filho imediato de `base` no caminho de um descendente, e se esse
    /// filho e diretorio — o que se sabe por haver mais componentes depois
    /// dele.
    fn filho_imediato(base: &Path, descendente: &Path) -> Option<(PathBuf, bool)> {
        let resto = descendente.strip_prefix(base).ok()?;
        let mut componentes = resto.components();
        let primeiro = componentes.next()?;
        let e_diretorio = componentes.next().is_some();
        Some((base.join(primeiro), e_diretorio))
    }
}

impl ArquivosEmMemoria {
    /// Se ha alguma coisa neste caminho, arquivo ou pasta. Era o
    /// `Arquivos::existe` ate 10/12/2026 (WPC-704); a porta perdeu o metodo, e
    /// o duplo o guarda para as duas perguntas que dependem dele.
    fn ha_algo_em(&self, caminho: &Path) -> bool {
        self.anotar_consulta(caminho);

        // `starts_with` cobre os dois casos de uma vez: o caminho exato, que
        // comeca com ele mesmo, e o diretorio implicito, que existe porque
        // alguma coisa mora dentro dele. Uma raiz so existe se ha algo nela —
        // e por isso que um `ArquivosEmMemoria` vazio nao tem nem `E:\`.
        let arquivos = self.conteudo.borrow();
        arquivos.keys().any(|arquivo| arquivo.starts_with(caminho))
            || self
                .diretorios
                .borrow()
                .iter()
                .any(|diretorio| diretorio.starts_with(caminho))
    }
}

impl Arquivos for ArquivosEmMemoria {
    fn o_que_ha(&self, caminho: &Path) -> Resultado<OQueHa> {
        // Anotada como a de `ha_algo_em`: perguntar tambem e olhar, e e o que os
        // testes de C-1 e o do passo 7 do `arca prepare` leem em `consultados`.
        self.anotar_consulta(caminho);

        // So o que foi gravado com conteudo e arquivo. O diretorio implicito e
        // a pasta vazia sao pasta, como o `fs::metadata` responde para uma
        // pasta de verdade. Este duplo sempre sabe responder; o que nao deixa
        // olhar e o `ArquivosQueRecusam`.
        Ok(if self.conteudo.borrow().contains_key(caminho) {
            OQueHa::Arquivo
        } else if self.ha_algo_em(caminho) {
            OQueHa::Pasta
        } else {
            OQueHa::Nada
        })
    }

    fn ler_texto(&self, caminho: &Path) -> Resultado<String> {
        self.anotar_consulta(caminho);
        self.conteudo.borrow().get(caminho).cloned().ok_or_else(|| {
            erro_de_arquivo("leitura", caminho)(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "nao existe neste sistema de arquivos de mentira",
            ))
        })
    }

    fn ler_texto_alheio(&self, caminho: &Path) -> Resultado<String> {
        self.ler_texto(caminho)
    }

    fn escrever_atomico(&self, caminho: &Path, conteudo: &str) -> Resultado<()> {
        self.anotar_escrita(caminho);
        self.tamanhos.borrow_mut().remove(caminho);
        self.conteudo
            .borrow_mut()
            .insert(caminho.to_path_buf(), conteudo.to_string());
        Ok(())
    }

    fn renomear(&self, origem: &Path, destino: &Path) -> Resultado<()> {
        self.anotar_escrita(origem);
        self.anotar_escrita(destino);

        // Como o `fs::rename`: a origem que nao existe e erro, e o destino que
        // existe e substituido.
        let conteudo = self.conteudo.borrow_mut().remove(origem).ok_or_else(|| {
            erro_de_arquivo("renomeacao", origem)(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "nao existe neste sistema de arquivos de mentira",
            ))
        })?;

        let mut tamanhos = self.tamanhos.borrow_mut();
        match tamanhos.remove(origem) {
            Some(bytes) => tamanhos.insert(destino.to_path_buf(), bytes),
            None => tamanhos.remove(destino),
        };
        self.conteudo
            .borrow_mut()
            .insert(destino.to_path_buf(), conteudo);
        Ok(())
    }

    fn criar_diretorio(&self, caminho: &Path) -> Resultado<()> {
        self.anotar_escrita(caminho);
        let mut diretorios = self.diretorios.borrow_mut();
        if !diretorios.iter().any(|d| d == caminho) {
            diretorios.push(caminho.to_path_buf());
        }
        Ok(())
    }

    fn copiar(&self, origem: &Path, destino: &Path) -> Resultado<()> {
        // A copia registra a origem em `consultados` porque ela **lê** —
        // C-1 pergunta o que foi consultado, e uma copia que nao aparecesse
        // ali seria uma leitura escondida do teste. E o destino em
        // `escritos`, porque ela escreve.
        self.anotar_consulta(origem);
        self.anotar_escrita(destino);
        self.copiados
            .borrow_mut()
            .push((origem.to_path_buf(), destino.to_path_buf()));

        // Um arquivo que nao existe e erro, como no sistema de arquivos de
        // verdade. Copiar o nada em silencio deixaria o `arca prepare`
        // declarando um dispositivo pronto sem o binario do ARCA dentro.
        let conteudo = self.conteudo.borrow().get(origem).cloned().ok_or_else(|| {
            erro_de_arquivo("copia", origem)(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "nao existe neste sistema de arquivos de mentira",
            ))
        })?;

        self.conteudo
            .borrow_mut()
            .insert(destino.to_path_buf(), conteudo);
        Ok(())
    }

    fn listar(&self, caminho: &Path) -> Resultado<Vec<Entrada>> {
        // Como o `read_dir` de verdade: caminho que nao existe e erro, nao
        // diretorio vazio. Sem isto, um `arca list` apontado para a raiz
        // errada imprimiria "Nenhuma imagem em ARCAVAULT" em todo teste e
        // falharia em producao — divergencia que nenhum duplo pode ter.
        if !self.ha_algo_em(caminho) {
            return Err(erro_de_arquivo("listagem", caminho)(std::io::Error::new(
                std::io::ErrorKind::NotFound,
                "nao existe neste sistema de arquivos de mentira",
            )));
        }

        let datas = self.datas.borrow();
        let tamanhos = self.tamanhos.borrow();
        let mut entradas: BTreeMap<PathBuf, Entrada> = BTreeMap::new();

        let mut anotar = |filho: PathBuf, diretorio: bool, tamanho_bytes: u64| {
            let tamanho_bytes = tamanhos.get(&filho).copied().unwrap_or(tamanho_bytes);
            let modificado_em = datas.get(&filho).copied();
            entradas.entry(filho.clone()).or_insert(Entrada {
                caminho: filho,
                diretorio,
                tamanho_bytes,
                modificado_em,
            });
        };

        for (arquivo, conteudo) in self.conteudo.borrow().iter() {
            if let Some((filho, e_diretorio)) = Self::filho_imediato(caminho, arquivo) {
                let tamanho = if e_diretorio {
                    0
                } else {
                    conteudo.len() as u64
                };
                anotar(filho, e_diretorio, tamanho);
            }
        }

        for diretorio in self.diretorios.borrow().iter() {
            if let Some((filho, _)) = Self::filho_imediato(caminho, diretorio) {
                anotar(filho, true, 0);
            }
        }

        Ok(entradas.into_values().collect())
    }

    fn espaco_livre(&self, _caminho: &Path) -> Resultado<u64> {
        Ok(self.espaco_livre)
    }
}

/// O numero da placa do `WPC` dos duplos. Inventado na forma que o
/// `Win32_ComputerSystemProduct` responde — maiusculo, `8-4-4-4-12` —, e
/// nao copiado de placa nenhuma.
///
/// Ate 10/12/2026 era um `4C4C4544-...`, o prefixo com que a Dell guarda a
/// etiqueta de servico no numero da placa: inventado tambem, mas com cara de
/// computador de alguem, num repositorio publico. Trocado pelo mesmo
/// tamanho em todo lugar que o citava, inclusive o PRD, o README e o
/// `ensaio-da-receita.sh`, que os testes comparam com a receita (WPC-702).
///
/// **Ele tem de vir antes de [`PLACA_DO_NOTE`] na ordem alfabetica.** A lista
/// dos computadores apresentados sai na ordem das pastas da sondagem, e um
/// teste de `computador.rs` a compara com `[WPC, NOTE-TRABALHO]`. O primeiro
/// numero escolhido na troca comecava com `8`, e so esse teste caiu.
pub const PLACA_DO_WPC: &str = "3A8E6B41-37C9-4A05-B1F8-5C0E92D7A3B6";

/// O numero da placa do `NOTE-TRABALHO` dos duplos, o segundo computador do
/// exemplo da WPC-657.
pub const PLACA_DO_NOTE: &str = "6F1D2A90-5B3E-11EC-8D3D-0242AC130003";

/// O `Info-dmi.txt` de uma imagem gravada no computador de placa `numero`:
/// so o bloco que a leitura usa, com o numero em minuscula, como o
/// `dmidecode` o escreve. A forma inteira, com os outros blocos, e a captura
/// que os testes de [`crate::computador`] leem.
///
/// Desde a WPC-667 a imagem sem dono legivel nao e fonte do oraculo nem se
/// restaura, e toda imagem de bancada que precise ser deste computador leva
/// este arquivo.
pub fn info_dmi(numero: &str) -> String {
    format!(
        "Handle 0x0001, DMI type 1, 27 bytes\nSystem Information\n\tUUID: {}\n",
        numero.to_lowercase()
    )
}

/// [`PLACA_DO_WPC`] ja julgada, para os testes que precisam do tipo.
pub fn placa_do_wpc() -> crate::computador::NumeroDaPlaca {
    crate::computador::NumeroDaPlaca::novo(PLACA_DO_WPC)
        .expect("a placa dos duplos tem a forma de um UUID")
}

/// A linha do `arca.log` que contem `trecho`, lida do arquivo que o
/// `registro` escreveu.
///
/// Existe desde a WPC-656: os cinco comandos que armam passaram a dizer no
/// `arca.log` o que o armar fez com a entrada, e os cinco testes disso liam o
/// arquivo e procuravam a linha do mesmo jeito. A falha mostra o arquivo
/// inteiro, porque a linha que falta so se entende ao lado das que estao la.
pub fn linha_do_registro(registro: &crate::registro::Registro, trecho: &str) -> String {
    let conteudo = std::fs::read_to_string(registro.caminho()).expect("o arca.log se le");
    conteudo
        .lines()
        .find(|linha| linha.contains(trecho))
        .unwrap_or_else(|| panic!("o arca.log nao tem a linha com `{trecho}`:\n{conteudo}"))
        .to_string()
}

/// O computador que o dispositivo apresenta com a `placa` e o `nome`, como o
/// `arca sondar` o deixou nos `computador.txt`.
///
/// Existe desde a WPC-656: sete testes montavam este mesmo `Computador` a mao,
/// cada um com o seu auxiliar, e o proximo campo dele teria de entrar nos sete.
pub fn computador_apresentado(placa: &str, nome: &str) -> crate::computador::Computador {
    crate::computador::Computador {
        placa: crate::computador::NumeroDaPlaca::novo(placa)
            .expect("a placa dos testes tem a forma de um UUID"),
        nome: crate::computador::NomeDoComputador::novo(nome)
            .expect("o nome do computador dos testes vale"),
    }
}

/// O `WPC` e o `NOTE-TRABALHO` apresentados ao dispositivo, vistos do `WPC`:
/// os dois computadores do exemplo da WPC-657.
///
/// Existe desde a WPC-728 (13/12/2026): os testes do `arca list`, do
/// `arca resultado`, do `arca status` e do `arca restore` montavam estes
/// mesmos donos cada um do seu jeito, dois deles num auxiliar proprio.
pub fn donos_vistos_do_wpc() -> crate::computador::Donos {
    crate::computador::Donos::novo(
        Some(placa_do_wpc()),
        vec![
            computador_apresentado(PLACA_DO_WPC, "WPC"),
            computador_apresentado(PLACA_DO_NOTE, "NOTE-TRABALHO"),
        ],
    )
}

/// Uma pasta de imagem do `ARCAVAULT`, ja julgada: sem data, sem descricao e
/// sem placa.
///
/// E o unico lugar dos testes que escreve `Pasta { .. }` por extenso. Cada
/// teste acrescenta o que lhe interessa com [`datada`], [`da_placa`] e
/// [`com_descricao`], e o proximo campo de `Pasta` muda aqui e so aqui (o
/// `placa` da WPC-666 entrou em seis modulos).
pub fn pasta_de_imagem(
    nome: &str,
    tamanho_bytes: u64,
    veredito: Option<crate::imagens::Veredito>,
) -> crate::imagens::Pasta {
    crate::imagens::Pasta {
        nome: nome.to_string(),
        tamanho_bytes,
        modificado_em: None,
        especie: crate::imagens::Especie::Imagem { veredito },
        descricao: None,
        placa: None,
    }
}

/// Uma pasta sem `MD5SUMS`, o rastro de um backup interrompido. Ver
/// [`pasta_de_imagem`].
pub fn pasta_de_residuo(nome: &str, tamanho_bytes: u64) -> crate::imagens::Pasta {
    crate::imagens::Pasta {
        especie: crate::imagens::Especie::Residuo,
        ..pasta_de_imagem(nome, tamanho_bytes, None)
    }
}

/// A `pasta` com a data de modificacao `momento_iso`, no formato de [`momento`].
pub fn datada(pasta: crate::imagens::Pasta, momento_iso: &str) -> crate::imagens::Pasta {
    crate::imagens::Pasta {
        modificado_em: Some(momento(momento_iso)),
        ..pasta
    }
}

/// A `pasta` gravada no computador de placa `numero`, como o `Info-dmi.txt`
/// dela a diria.
pub fn da_placa(pasta: crate::imagens::Pasta, numero: &str) -> crate::imagens::Pasta {
    crate::imagens::Pasta {
        placa: Some(
            crate::computador::NumeroDaPlaca::novo(numero)
                .expect("a placa dos testes tem a forma de um UUID"),
        ),
        ..pasta
    }
}

/// A `pasta` com o `arca-descricao.txt` que diria `descricao` (L-3).
pub fn com_descricao(pasta: crate::imagens::Pasta, descricao: &str) -> crate::imagens::Pasta {
    crate::imagens::Pasta {
        descricao: Some(descricao.to_string()),
        ..pasta
    }
}

/// A `operacao` com a imagem e o disco de sempre dos testes,
/// `2026-08-22_Apps` e `nvme0n1`, no que ela nomeia.
///
/// Existe para os testes que percorrem [`crate::receita::Operacao::TODAS`]:
/// ate a WPC-656 eles montavam o `nome` e o `disco` com os `nomeia_*` da
/// operacao. Com o `match` aqui dentro, uma sexta operacao nao compila sem
/// dizer o que nomeia.
pub fn operacao_de_exemplo(operacao: crate::receita::Operacao) -> crate::receita::OperacaoPedida {
    use crate::receita::{Disco, Operacao, OperacaoPedida};

    let nome = || crate::nome::Nome::novo("2026-08-22_Apps").expect("o nome dos testes vale");
    let disco = || Disco::novo("nvme0n1").expect("o disco dos testes vale");
    match operacao {
        Operacao::Backup => OperacaoPedida::Backup {
            nome: nome(),
            disco: disco(),
        },
        Operacao::Restauracao => OperacaoPedida::Restauracao {
            nome: nome(),
            disco: disco(),
        },
        Operacao::Verificacao => OperacaoPedida::Verificacao { nome: nome() },
        Operacao::Sondagem => OperacaoPedida::Sondagem,
        Operacao::Limpeza => OperacaoPedida::Limpeza { disco: disco() },
    }
}

/// O `computador.txt` do `WPC` num `ARCAVAULT` em `E:`: com ele, o dispositivo
/// dos duplos conhece o computador padrao de [`SistemaDeMentira`].
///
/// Desde a WPC-665 quem arma recusa o computador nao apresentado, e toda
/// bancada que chega a armar precisa deste arquivo — e da entrada `ARCA` no
/// firmware, que a captura desta mesa ja traz.
pub const NOME_DO_WPC_NO_DISPOSITIVO: &str =
    r"E:\ARCA-LOGS\sondagem-3A8E6B41-37C9-4A05-B1F8-5C0E92D7A3B6\computador.txt";

/// A captura do `bcdedit /enum firmware` desta mesa **sem** o bloco da entrada
/// `ARCA`: o `{fwbootmgr}` e o `{bootmgr}`, e mais nada — um computador que
/// nunca viu o dispositivo.
///
/// Recortada da captura, e nao escrita a mao: o resto do texto continua sendo
/// o que o `bcdedit` deste computador escreveu.
pub fn firmware_sem_a_entrada() -> String {
    let captura = include_str!("../recursos/capturas/bcdedit-enum-firmware-pt.txt");
    let inicio_da_arca = captura
        .rfind("\r\nGerenciador de Inicialização do Windows")
        .expect("a captura tem o bloco da entrada ARCA por ultimo");
    let sem = captura[..inicio_da_arca].to_string();
    assert!(!sem.contains("ARCA"), "{sem}");
    sem
}

/// Os tres `grub.cfg` inertes que um dispositivo desta mesa pode ter, cada um
/// com a origem que o teste diz ao reprovar: o do ISO preparado a mao (E4), o
/// do zip da 3.3.3-15 e o do zip da 3.3.5-3, estes dois ja desarmados — o que
/// o `arca prepare` instala (ADR-0018, WPC-658).
///
/// Estava copiado em `tests/e4_desarmar_o_dispositivo.rs` e em
/// `tests/e7_armar_o_dispositivo.rs`, e um quarto inerte teria de entrar nos
/// dois (WPC-656, 10/12/2026). Os pacotes vem com `set default="0"`, que nao e
/// o estado inerte, por isso passam pelo desarmar antes de virar alvo.
pub fn inertes_conhecidos() -> Vec<(&'static str, String)> {
    let do_zip = |grub: &str| {
        crate::grub::desarmar(grub)
            .expect("o grub.cfg do pacote se desarma")
            .texto
    };
    vec![
        (
            "o do ISO, preparado a mao (E4)",
            include_str!("../recursos/capturas/grub-inerte-arcaboot.cfg").to_string(),
        ),
        (
            "o do zip da 3.3.3-15, instalado pelo `arca prepare` (E10)",
            do_zip(include_str!(
                "../recursos/capturas/grub-clonezilla-do-pacote-3.3.3-15.cfg"
            )),
        ),
        (
            "o do zip da 3.3.5-3, instalado pelo `arca prepare` (WPC-658)",
            do_zip(include_str!(
                "../recursos/capturas/grub-clonezilla-do-pacote-3.3.5-3.cfg"
            )),
        ),
    ]
}

/// Um sistema de mentira: responde o que lhe ensinaram sobre a Inicializacao
/// Rapida e sobre o `chkdsk`.
///
/// O padrao — `HiberbootEnabled = 0` e `chkdsk` com codigo 0 — e o que este
/// computador respondeu em 22/08/2026: e o caso normal, e nao o caso conveniente.
pub struct SistemaDeMentira {
    pub inicializacao_rapida: Resultado<Option<u32>>,
    pub chkdsk: Resultado<SaidaDeFerramenta>,
    pub conferidos: RefCell<Vec<char>>,

    /// Quantas vezes mandaram reiniciar. E o unico jeito de um teste afirmar
    /// que o reinicio **nao** aconteceu — e a E7 tem mais casos em que ele nao
    /// deve acontecer do que casos em que deve.
    pub reinicios: Cell<usize>,

    /// A recusa do `shutdown`, quando se quer exercitar o caminho em que o
    /// reinicio falha com o dispositivo ja armado.
    pub recusa_ao_reiniciar: Option<Erro>,

    /// O que o WMI responde do computador. O padrao e o `WPC`, com
    /// [`PLACA_DO_WPC`] — ver [`SistemaDeMentira::no_computador`].
    pub computador: Resultado<crate::portas::DoWindows>,

    /// O que o `certutil` responde por arquivo, para V-1 e PR-1.
    ///
    /// A chave e o caminho **em minusculas**, porque quem abriria o arquivo e
    /// o Windows, onde `DISK` e `disk` sao o mesmo. Um caminho que ninguem
    /// ensinou cai em [`SistemaDeMentira::resumo_padrao`].
    pub resumos: RefCell<BTreeMap<String, SaidaDeFerramenta>>,

    /// O que responder por um caminho que nao foi ensinado.
    ///
    /// O padrao e a resposta do `certutil` para arquivo ausente, medida em
    /// 23/08/2026 — e nao um resumo plausivel. Um duplo que inventasse hash
    /// para arquivo que ninguem pôs na bancada faria um teste de verificacao
    /// passar sem que o arquivo existisse, que e o oposto do que V-1 confere.
    pub resumo_padrao: SaidaDeFerramenta,

    /// O que o `certutil` responde de um caminho **a partir da segunda vez**.
    ///
    /// Existe para o pacote que muda entre o pre-voo e o passo 7 do `arca
    /// prepare`, que e o intervalo que a segunda conferencia cobre (PR-7).
    pub resumos_seguintes: RefCell<BTreeMap<String, SaidaDeFerramenta>>,

    /// Os caminhos resumidos, na ordem. E o que permite a um teste afirmar
    /// **quais** arquivos foram lidos, e nao so quantos.
    pub resumidos: RefCell<Vec<PathBuf>>,

    /// O que cada fonte responde, por URL, uma resposta por pedido. Uma URL
    /// que ninguem ensinou entrega o pacote inteiro, que e o caso normal.
    ///
    /// Uma fila, e nao uma resposta so, desde a segunda volta da WPC-220: a
    /// mesma fonte e pedida duas vezes, e a fonte lenta da primeira volta
    /// pode entregar na segunda. Cada pedido tira a primeira resposta da
    /// fila, e a ultima fica para os pedidos seguintes.
    ///
    /// O duplo nao escreve no sistema de arquivos — ele nao alcanca o
    /// [`ArquivosEmMemoria`] da bancada. O que ele diz do destino e o
    /// `tamanho_no_destino` ensinado, e quem prepara o `.parcial` e o teste.
    pub downloads: RefCell<BTreeMap<String, VecDeque<DownloadDeMentira>>>,

    /// As URLs pedidas, na ordem. `arca prepare --iso` **nao** pode baixar
    /// nada, e este vetor e o que torna isso afirmavel.
    pub baixados: RefCell<Vec<String>>,

    /// As URLs cujo andamento pediu para encerrar, na ordem. E o que separa
    /// "a fonte saiu por lenta" de "a fonte nunca foi julgada" — a segunda
    /// volta nao pode pedir.
    pub encerrados: RefCell<Vec<String>>,

    /// O destino de cada pedido, na mesma ordem de `baixados`.
    pub destinos: RefCell<Vec<PathBuf>>,

    /// O que o `bsdtar -x` responde, e os caminhos que ele "extrai".
    pub extracao: Resultado<SaidaDeFerramenta>,
    pub extraidos: RefCell<Vec<(PathBuf, PathBuf)>>,

    /// O que o `bsdtar -t` lista. O padrao e o pacote de verdade, abreviado —
    /// ver [`SistemaDeMentira::listando`].
    pub listagem: Resultado<SaidaDeFerramenta>,

    /// Os pacotes listados, na ordem. Existe desde a WPC-220: a copia do
    /// `--iso` no `.parcial` e conferida pelos quatro caminhos, e sem isto
    /// nenhum teste distinguiria a listagem do `--iso` da listagem da copia.
    pub listados: RefCell<Vec<PathBuf>>,

    /// O que o `bsdtar -t` lista dentro de um pacote em particular, por
    /// caminho em minusculas, no lugar de `listagem`. Existe para a copia do
    /// `--iso` que nao tem os quatro caminhos, ao lado de um `--iso` que tem
    /// (WPC-220): um caso que nao acontece de verdade, porque a copia tem os
    /// bytes do `--iso`, e que o codigo trata mesmo assim.
    pub listagens: RefCell<BTreeMap<String, SaidaDeFerramenta>>,
}

impl Default for SistemaDeMentira {
    fn default() -> SistemaDeMentira {
        SistemaDeMentira {
            inicializacao_rapida: Ok(Some(0)),
            chkdsk: Ok(SaidaDeFerramenta {
                codigo: 0,
                texto: "Nao ha problemas no sistema de arquivos.\n".to_string(),
            }),
            conferidos: RefCell::new(Vec::new()),
            reinicios: Cell::new(0),
            recusa_ao_reiniciar: None,
            computador: Ok(crate::portas::DoWindows {
                numero_da_placa: PLACA_DO_WPC.to_string(),
                nome: "WPC".to_string(),
            }),
            resumos: RefCell::new(BTreeMap::new()),
            resumo_padrao: SaidaDeFerramenta {
                codigo: -2147024894,
                texto: concat!(
                    "CertUtil: -hashfile comando FALHOU: 0x80070002",
                    " (WIN32: 2 ERROR_FILE_NOT_FOUND)\r\n",
                    "CertUtil: O sistema nao pode encontrar o arquivo especificado.\r\n"
                )
                .to_string(),
            },
            resumos_seguintes: RefCell::new(BTreeMap::new()),
            resumidos: RefCell::new(Vec::new()),
            downloads: RefCell::new(BTreeMap::new()),
            baixados: RefCell::new(Vec::new()),
            encerrados: RefCell::new(Vec::new()),
            destinos: RefCell::new(Vec::new()),
            extracao: Ok(SaidaDeFerramenta {
                codigo: 0,
                texto: String::new(),
            }),
            extraidos: RefCell::new(Vec::new()),
            listagem: Ok(SaidaDeFerramenta {
                codigo: 0,
                texto: LISTAGEM_DO_PACOTE.to_string(),
            }),
            listados: RefCell::new(Vec::new()),
            listagens: RefCell::new(BTreeMap::new()),
        }
    }
}

/// A listagem do pacote de verdade, abreviada — extraída com o `bsdtar` do
/// `System32` em 23/08/2026. São 356 entradas no total; estas dez cobrem os
/// quatro caminhos obrigatórios de [`crate::pacote::CAMINHOS_OBRIGATORIOS`] e
/// a forma das outras.
const LISTAGEM_DO_PACOTE: &str = "\
.disk/info
Clonezilla-Live-Version
EFI/boot/bootx64.efi
boot/grub/grub.cfg
home/partimag/
live/filesystem.squashfs
live/initrd.img
live/vmlinuz
syslinux/isolinux.cfg
utils/
";

/// O que uma fonte responde ao duplo, e as amostras de andamento no caminho.
pub struct DownloadDeMentira {
    pub resposta: Resultado<crate::portas::Transferencia>,
    pub amostras: Vec<crate::portas::Amostra>,
}

/// Uma transferencia que entregou o pacote inteiro.
pub fn entregou() -> crate::portas::Transferencia {
    crate::portas::Transferencia {
        codigo: 0,
        texto: String::new(),
        http: Some(200),
        parou: false,
        encerrada: false,
        tamanho_no_destino: crate::pacote::TAMANHO_BYTES,
    }
}

/// Uma amostra de andamento: `recebido` bytes no destino, `segundos` depois
/// do comeco da fonte.
pub fn amostra(segundos: f64, recebido: u64) -> crate::portas::Amostra {
    crate::portas::Amostra {
        recebido,
        decorrido: std::time::Duration::from_secs_f64(segundos),
    }
}

/// O que o adaptador devolve quando o andamento pede para encerrar: o `curl`
/// morto, sem codigo e sem o `-w` do HTTP, e o destino com o que veio.
fn encerrada_com(recebido: u64) -> crate::portas::Transferencia {
    crate::portas::Transferencia {
        codigo: -1,
        texto: String::new(),
        http: None,
        parou: false,
        encerrada: true,
        tamanho_no_destino: recebido,
    }
}

impl SistemaDeMentira {
    pub fn novo() -> SistemaDeMentira {
        SistemaDeMentira::default()
    }

    /// Outro computador: o numero da placa como o WMI o responde, cru, e o
    /// nome do Windows. Uma placa vazia ou de enchimento entra aqui do mesmo
    /// jeito, porque e assim que ela chega do Windows.
    pub fn no_computador(self, numero_da_placa: &str, nome: &str) -> SistemaDeMentira {
        SistemaDeMentira {
            computador: Ok(crate::portas::DoWindows {
                numero_da_placa: numero_da_placa.to_string(),
                nome: nome.to_string(),
            }),
            ..self
        }
    }

    /// O que a fonte de `url` responde no proximo pedido ainda nao ensinado,
    /// e as amostras que o andamento recebe antes disso. Chamado duas vezes
    /// para a mesma URL, ensina a primeira e a segunda volta.
    ///
    /// Quando o andamento pede para encerrar numa amostra, as seguintes nao
    /// sao mandadas e a resposta ensinada e trocada pela do adaptador que
    /// encerrou o `curl`: `encerrada`, com o `recebido` daquela amostra.
    pub fn baixando_de(
        self,
        url: &str,
        resposta: crate::portas::Transferencia,
        amostras: &[crate::portas::Amostra],
    ) -> SistemaDeMentira {
        self.ensinar(
            url,
            DownloadDeMentira {
                resposta: Ok(resposta),
                amostras: amostras.to_vec(),
            },
        )
    }

    /// A fonte de `url` nem chega a responder: o `curl` nao rodou, ou foi
    /// interrompido de um jeito que nao deixou resposta.
    pub fn recusando_o_download(self, url: &str, recusa: Erro) -> SistemaDeMentira {
        self.ensinar(
            url,
            DownloadDeMentira {
                resposta: Err(recusa),
                amostras: Vec::new(),
            },
        )
    }

    fn ensinar(self, url: &str, download: DownloadDeMentira) -> SistemaDeMentira {
        self.downloads
            .borrow_mut()
            .entry(url.to_string())
            .or_default()
            .push_back(download);
        self
    }

    /// O resumo de um arquivo a partir da segunda vez que ele e resumido.
    pub fn com_resumo_depois(self, caminho: &str, digitos: &str) -> SistemaDeMentira {
        self.resumos_seguintes.borrow_mut().insert(
            caminho.to_ascii_lowercase(),
            SaidaDeFerramenta {
                codigo: 0,
                texto: format!(
                    "MD5 hash de {caminho}:\r\n{digitos}\r\nCertUtil: -hashfile : comando concluido com exito.\r\n"
                ),
            },
        );
        self
    }

    /// O que o `bsdtar -x` responde.
    pub fn extraindo(mut self, codigo: i32, texto: &str) -> SistemaDeMentira {
        self.extracao = Ok(SaidaDeFerramenta {
            codigo,
            texto: texto.to_string(),
        });
        self
    }

    /// O que o `bsdtar -t` lista dentro do pacote.
    pub fn listando(mut self, codigo: i32, texto: &str) -> SistemaDeMentira {
        self.listagem = Ok(SaidaDeFerramenta {
            codigo,
            texto: texto.to_string(),
        });
        self
    }

    /// O que o `bsdtar -t` lista dentro do pacote em `caminho`, e so dele.
    pub fn listando_em(self, caminho: &str, texto: &str) -> SistemaDeMentira {
        self.listagens.borrow_mut().insert(
            caminho.to_ascii_lowercase(),
            SaidaDeFerramenta {
                codigo: 0,
                texto: texto.to_string(),
            },
        );
        self
    }

    /// O valor bruto do registro. `None` reproduz o valor ausente, que **nao**
    /// e o mesmo que desativada.
    pub fn com_inicializacao_rapida(mut self, valor: Option<u32>) -> SistemaDeMentira {
        self.inicializacao_rapida = Ok(valor);
        self
    }

    pub fn com_chkdsk(mut self, codigo: i32, texto: &str) -> SistemaDeMentira {
        self.chkdsk = Ok(SaidaDeFerramenta {
            codigo,
            texto: texto.to_string(),
        });
        self
    }

    pub fn recusando_o_reiniciar(mut self, recusa: Erro) -> SistemaDeMentira {
        self.recusa_ao_reiniciar = Some(recusa);
        self
    }

    /// Ensina o resumo de um arquivo, na forma em que o `certutil` responde.
    ///
    /// Monta as **tres linhas** medidas, e nao so o hash: o que esta sendo
    /// exercitado do outro lado e o leitor de [`crate::resumo::do_certutil`],
    /// que acha a linha pela forma no meio das duas frases traduzidas. Um
    /// duplo que devolvesse so o hash tiraria do teste justamente a parte que
    /// pode dar errado em producao.
    pub fn com_resumo(self, caminho: &str, digitos: &str) -> SistemaDeMentira {
        self.com_resposta_do_certutil(
            caminho,
            0,
            &format!(
                "MD5 hash de {caminho}:\r\n{digitos}\r\nCertUtil: -hashfile : comando concluido com exito.\r\n"
            ),
        )
    }

    /// Ensina uma resposta crua do `certutil`, para os casos que não são um
    /// resumo bem-sucedido.
    pub fn com_resposta_do_certutil(
        self,
        caminho: &str,
        codigo: i32,
        texto: &str,
    ) -> SistemaDeMentira {
        self.resumos.borrow_mut().insert(
            caminho.to_ascii_lowercase(),
            SaidaDeFerramenta {
                codigo,
                texto: texto.to_string(),
            },
        );
        self
    }

    /// Os caminhos que passaram pelo `certutil`, na ordem.
    pub fn resumidos(&self) -> Vec<PathBuf> {
        self.resumidos.borrow().clone()
    }

    /// Quantas vezes o reinicio foi pedido. Zero e a resposta esperada na
    /// maioria dos testes desta etapa.
    pub fn reinicios(&self) -> usize {
        self.reinicios.get()
    }
}

impl Sistema for SistemaDeMentira {
    fn inicializacao_rapida(&self) -> Resultado<Option<u32>> {
        match &self.inicializacao_rapida {
            Ok(valor) => Ok(*valor),
            Err(erro) => Err(clonar_a_recusa(erro)),
        }
    }

    fn conferir_volume(&self, letra: char) -> Resultado<SaidaDeFerramenta> {
        self.conferidos.borrow_mut().push(letra);
        match &self.chkdsk {
            Ok(saida) => Ok(saida.clone()),
            Err(erro) => Err(clonar_a_recusa(erro)),
        }
    }

    fn resumir(
        &self,
        caminho: &Path,
        algoritmo: crate::resumo::Algoritmo,
    ) -> Resultado<SaidaDeFerramenta> {
        let chave = caminho.to_string_lossy().to_ascii_lowercase();
        let ja_resumido = self
            .resumidos
            .borrow()
            .iter()
            .any(|anterior| anterior.to_string_lossy().to_ascii_lowercase() == chave);
        self.resumidos.borrow_mut().push(caminho.to_path_buf());

        let seguinte = if ja_resumido {
            self.resumos_seguintes.borrow().get(&chave).cloned()
        } else {
            None
        };
        let saida = seguinte
            .or_else(|| self.resumos.borrow().get(&chave).cloned())
            .unwrap_or_else(|| self.resumo_padrao.clone());

        // O algoritmo entra no texto da primeira linha, como o `certutil`
        // faz. Sem isso, um teste de SHA256 leria `MD5 hash de ...` e o duplo
        // estaria mentindo sobre qual pergunta foi feita.
        Ok(SaidaDeFerramenta {
            texto: saida
                .texto
                .replace("MD5 hash de", &format!("{} hash de", algoritmo.nome())),
            ..saida
        })
    }

    fn baixar(
        &self,
        url: &str,
        destino: &Path,
        _limites: crate::portas::Limites,
        andamento: &mut dyn FnMut(crate::portas::Amostra) -> std::ops::ControlFlow<()>,
    ) -> Resultado<crate::portas::Transferencia> {
        // Registra **antes** de decidir se recusa, pelo mesmo motivo do
        // `reiniciar`: um download que falhou tambem foi tentado, e `arca
        // prepare --iso` nao pode ter tentado nenhum.
        self.baixados.borrow_mut().push(url.to_string());
        self.destinos.borrow_mut().push(destino.to_path_buf());

        let mut downloads = self.downloads.borrow_mut();
        let Some(fila) = downloads.get_mut(url) else {
            return Ok(entregou());
        };
        let tirado = if fila.len() > 1 {
            fila.pop_front()
        } else {
            None
        };
        let ensinado = tirado
            .as_ref()
            .or(fila.front())
            .expect("uma URL ensinada tem ao menos uma resposta");

        for amostra in &ensinado.amostras {
            if andamento(*amostra).is_break() {
                self.encerrados.borrow_mut().push(url.to_string());
                return Ok(encerrada_com(amostra.recebido));
            }
        }
        match &ensinado.resposta {
            Ok(transferencia) => Ok(transferencia.clone()),
            Err(erro) => Err(clonar_a_recusa(erro)),
        }
    }

    fn extrair(&self, pacote: &Path, destino: &Path) -> Resultado<SaidaDeFerramenta> {
        self.extraidos
            .borrow_mut()
            .push((pacote.to_path_buf(), destino.to_path_buf()));
        match &self.extracao {
            Ok(saida) => Ok(saida.clone()),
            Err(erro) => Err(clonar_a_recusa(erro)),
        }
    }

    fn listar_pacote(&self, pacote: &Path) -> Resultado<SaidaDeFerramenta> {
        self.listados.borrow_mut().push(pacote.to_path_buf());
        let chave = pacote.to_string_lossy().to_ascii_lowercase();
        if let Some(saida) = self.listagens.borrow().get(&chave) {
            return Ok(saida.clone());
        }
        match &self.listagem {
            Ok(saida) => Ok(saida.clone()),
            Err(erro) => Err(clonar_a_recusa(erro)),
        }
    }

    fn computador(&self) -> Resultado<crate::portas::DoWindows> {
        match &self.computador {
            Ok(do_windows) => Ok(do_windows.clone()),
            Err(erro) => Err(clonar_a_recusa(erro)),
        }
    }

    fn reiniciar(&self) -> Resultado<()> {
        // Conta antes de decidir se recusa: um `shutdown` que falhou tambem
        // **foi chamado**, e um teste que confunde "nao chamou" com "chamou e
        // nao deu" nao distingue os dois estados que importam aqui.
        self.reinicios.set(self.reinicios.get() + 1);
        match &self.recusa_ao_reiniciar {
            Some(erro) => Err(clonar_a_recusa(erro)),
            None => Ok(()),
        }
    }
}

// ─────────────────────── o particionador de mentira ───────────────────────

/// Um particionador que responde o que lhe ensinaram e **registra o que lhe
/// mandaram fazer**.
///
/// O registro é o ponto: este é o único duplo do projeto cuja operação de
/// verdade apaga um disco, e o que a maioria dos testes precisa afirmar é que
/// ela **não** foi chamada. Um duplo que só respondesse não distinguiria
/// "recusou antes de escrever" de "escreveu e deu certo".
pub struct ParticionadorDeMentira {
    pub discos: Vec<crate::portas::particionador::DiscoParaPreparar>,

    /// Os planos executados, na ordem. Vazio é o que a maioria dos testes
    /// desta etapa espera.
    pub particionados: RefCell<Vec<crate::portas::particionador::PlanoDeParticoes>>,

    /// O que a releitura responde depois de particionar.
    pub saida: Resultado<crate::portas::particionador::ParticoesFeitas>,

    /// Quantas vezes descreveram um disco. É o que permite provar que o
    /// terceiro tempo de PR-4 releu antes de agir, em vez de reusar a leitura
    /// que imprimiu o plano.
    pub descricoes: Cell<usize>,

    /// Quantas vezes listaram os discos. Zero é o que prova que o pré-voo do
    /// pacote recusou antes de o `arca prepare` chegar aos discos (PR-7).
    pub enumeracoes: Cell<usize>,
}

impl ParticionadorDeMentira {
    /// Os três discos desta mesa em 23/08/2026, com o segundo dispositivo
    /// ainda intacto.
    pub fn desta_mesa() -> ParticionadorDeMentira {
        ParticionadorDeMentira {
            discos: discos_para_preparar_desta_mesa(),
            particionados: RefCell::new(Vec::new()),
            saida: Ok(o_que_o_particionamento_deixou()),
            descricoes: Cell::new(0),
            enumeracoes: Cell::new(0),
        }
    }

    pub fn com_discos(
        discos: Vec<crate::portas::particionador::DiscoParaPreparar>,
    ) -> ParticionadorDeMentira {
        ParticionadorDeMentira {
            discos,
            particionados: RefCell::new(Vec::new()),
            saida: Ok(o_que_o_particionamento_deixou()),
            descricoes: Cell::new(0),
            enumeracoes: Cell::new(0),
        }
    }

    /// O que a releitura responde. Serve para exercitar a conferência de
    /// [`crate::preparacao::conferir_o_que_saiu`] pelo caminho da divergência.
    pub fn devolvendo(
        mut self,
        saida: Resultado<crate::portas::particionador::ParticoesFeitas>,
    ) -> ParticionadorDeMentira {
        self.saida = saida;
        self
    }

    /// Se o disco foi apagado. A pergunta que a maioria dos testes faz.
    pub fn particionou(&self) -> bool {
        !self.particionados.borrow().is_empty()
    }
}

impl crate::portas::Particionador for ParticionadorDeMentira {
    fn descrever(
        &self,
        indice: u32,
    ) -> Resultado<Option<crate::portas::particionador::DiscoParaPreparar>> {
        self.descricoes.set(self.descricoes.get() + 1);
        Ok(self
            .discos
            .iter()
            .find(|disco| disco.indice == indice)
            .cloned())
    }

    fn enumerar(&self) -> Resultado<Vec<crate::portas::particionador::DiscoParaPreparar>> {
        self.enumeracoes.set(self.enumeracoes.get() + 1);
        Ok(self.discos.clone())
    }

    fn particionar(
        &self,
        plano: &crate::portas::particionador::PlanoDeParticoes,
    ) -> Resultado<crate::portas::particionador::ParticoesFeitas> {
        self.particionados.borrow_mut().push(plano.clone());
        match &self.saida {
            Ok(saida) => Ok(saida.clone()),
            Err(erro) => Err(clonar_a_recusa(erro)),
        }
    }
}

/// Os três discos desta mesa em 23/08/2026, como o `arca prepare` os vê.
///
/// Números de verdade: o `JMicron Generic` de 447 GB que a E10 destrói de
/// propósito, o dispositivo já preparado, e o `KINGSTON` do Windows. E os dois
/// modelos de cada disco são **diferentes de propósito** onde eles diferem de
/// verdade — o `MSFT_Disk` diz `JMicron Generic` e o WMI diz `JMicron Generic
/// SCSI Disk Device`.
pub fn discos_para_preparar_desta_mesa() -> Vec<crate::portas::particionador::DiscoParaPreparar> {
    use crate::portas::particionador::{DiscoParaPreparar, ParticaoExistente};

    vec![
        DiscoParaPreparar {
            indice: 0,
            modelo: "KINGSTON SNV3S500G".to_string(),
            modelo_no_wmi: Some("KINGSTON SNV3S500G".to_string()),
            tamanho_bytes: 500_107_862_016,
            barramento: "NVMe".to_string(),
            tipo_de_midia: TipoDeMidia::DiscoFixo,
            estilo_de_particao: "GPT".to_string(),
            e_do_sistema: true,
            e_de_boot: true,
            somente_leitura: false,
            particoes: vec![ParticaoExistente {
                numero: 3,
                letra: Some('C'),
                rotulo: Some("Windows".to_string()),
                sistema_de_arquivos: Some("NTFS".to_string()),
                tamanho_bytes: 498_701_697_024,
            }],
        },
        DiscoParaPreparar {
            indice: 1,
            modelo: "JMicron Generic".to_string(),
            modelo_no_wmi: Some("JMicron Generic SCSI Disk Device".to_string()),
            tamanho_bytes: 480_103_981_056,
            barramento: "USB".to_string(),
            tipo_de_midia: TipoDeMidia::DiscoExterno,
            estilo_de_particao: "MBR".to_string(),
            e_do_sistema: false,
            e_de_boot: false,
            somente_leitura: false,
            particoes: vec![ParticaoExistente {
                numero: 1,
                letra: Some('E'),
                rotulo: Some("Dell Beta Apps NO IA WSL".to_string()),
                sistema_de_arquivos: Some("NTFS".to_string()),
                tamanho_bytes: 480_099_958_784,
            }],
        },
        DiscoParaPreparar {
            indice: 2,
            modelo: "KGSSE100 256".to_string(),
            modelo_no_wmi: Some("KGSSE100 256 SCSI Disk Device".to_string()),
            tamanho_bytes: 256_060_514_304,
            barramento: "USB".to_string(),
            tipo_de_midia: TipoDeMidia::DiscoExterno,
            estilo_de_particao: "MBR".to_string(),
            e_do_sistema: false,
            e_de_boot: false,
            somente_leitura: false,
            particoes: vec![
                ParticaoExistente {
                    numero: 1,
                    letra: Some('D'),
                    rotulo: Some("ARCAVAULT".to_string()),
                    sistema_de_arquivos: Some("NTFS".to_string()),
                    tamanho_bytes: 254_379_294_720,
                },
                ParticaoExistente {
                    numero: 2,
                    letra: Some('R'),
                    rotulo: Some("ARCABOOT".to_string()),
                    sistema_de_arquivos: Some("FAT32".to_string()),
                    tamanho_bytes: 1_677_721_600,
                },
            ],
        },
    ]
}

/// O que o Windows respondeu depois do particionamento em GPT de 25/08/2026.
///
/// Transcrito de `recursos/capturas/medicao-gpt-2026-08-25.txt`, do KGSSE100
/// 256 — o dispositivo que **bootou** no marco em hardware, e não de um
/// particionamento qualquer. Os mesmos números saíram do Kingston DataTraveler
/// Max horas antes, o que os torna medição repetida em vez de refeita.
///
/// O `GptType` é **o mesmo nas duas**, e é assim que a captura o registra: em
/// GPT o tipo não distingue a `ARCAVAULT` da `ARCABOOT`. Ver o
/// [ADR-0025](../docs/adr/0025-o-arca-particiona-em-gpt.md).
pub fn o_que_o_particionamento_deixou() -> crate::portas::particionador::ParticoesFeitas {
    use crate::portas::particionador::{ParticaoFeita, ParticoesFeitas};
    use crate::preparacao::TIPO_GPT_DADOS_BASICOS;

    ParticoesFeitas {
        vault: ParticaoFeita {
            numero: 1,
            letra: 'D',
            rotulo: "ARCAVAULT".to_string(),
            sistema_de_arquivos: "NTFS".to_string(),
            tipo_gpt: TIPO_GPT_DADOS_BASICOS.to_string(),
            tamanho_bytes: 254_381_391_872,
            offset_bytes: 1_048_576,
            unidade_de_alocacao: 4096,
            ativa: false,
        },
        boot: ParticaoFeita {
            numero: 2,
            letra: 'E',
            rotulo: "ARCABOOT".to_string(),
            sistema_de_arquivos: "FAT32".to_string(),
            tipo_gpt: TIPO_GPT_DADOS_BASICOS.to_string(),
            tamanho_bytes: 1_677_721_600,
            offset_bytes: 254_382_440_448,
            unidade_de_alocacao: 4096,
            ativa: false,
        },
    }
}

/// Um console que responde o que lhe ensinaram, uma linha por chamada.
///
/// Existe para S-2 ter teste: a confirmacao digitada e o que separa "armou" de
/// "nao armou", e um requisito de seguranca sem teste e uma frase. Esgotadas
/// as respostas, devolve linha vazia — que e o que o `stdin` fechado faz, e o
/// que nunca confirma nada.
pub struct ConsoleDeMentira {
    respostas: RefCell<std::collections::VecDeque<String>>,
    pub lidas: Cell<usize>,
}

impl ConsoleDeMentira {
    pub fn respondendo(linhas: &[&str]) -> ConsoleDeMentira {
        ConsoleDeMentira {
            respostas: RefCell::new(linhas.iter().map(|linha| linha.to_string()).collect()),
            lidas: Cell::new(0),
        }
    }

    /// Um console em que ninguem digitou nada.
    pub fn mudo() -> ConsoleDeMentira {
        ConsoleDeMentira::respondendo(&[])
    }
}

impl Console for ConsoleDeMentira {
    fn ler_linha(&self) -> Resultado<String> {
        self.lidas.set(self.lidas.get() + 1);
        Ok(self.respostas.borrow_mut().pop_front().unwrap_or_default())
    }
}

/// Um sistema de arquivos em que um caminho **existe e nao se deixa lê**.
///
/// Existe por causa de um achado da revisao da etapa E5: a diferenca entre
/// "nao esta la" e "nao consegui olhar" nao tem como ser testada com um
/// duplo que so sabe ter ou nao ter o arquivo. Sem ele, o codigo que confunde
/// os dois casos passa em todo teste — e foi o que aconteceu.
///
/// Delega tudo a um [`ArquivosEmMemoria`], menos o caminho recusado.
pub struct ArquivosQueRecusam {
    dentro: ArquivosEmMemoria,
    recusado: PathBuf,
    especie: std::io::ErrorKind,
    mensagem: String,
}

impl ArquivosQueRecusam {
    pub fn com(
        recusado: impl Into<PathBuf>,
        especie: std::io::ErrorKind,
        mensagem: &str,
    ) -> ArquivosQueRecusam {
        ArquivosQueRecusam {
            dentro: ArquivosEmMemoria::novo(),
            recusado: recusado.into(),
            especie,
            mensagem: mensagem.to_string(),
        }
    }

    /// O espaco livre do volume, para os testes que passam da pergunta do
    /// espaco e chegam ao caminho recusado — a copia do `--iso` da WPC-220.
    pub fn com_espaco_livre(mut self, bytes: u64) -> ArquivosQueRecusam {
        self.dentro.espaco_livre = bytes;
        self
    }

    /// O que foi escrito no que nao foi recusado. Ver
    /// [`ArquivosEmMemoria::escritos`].
    pub fn escritos(&self) -> Vec<PathBuf> {
        self.dentro.escritos()
    }

    /// Um arquivo que se lê normalmente, ao lado do recusado.
    pub fn com_arquivo(self, caminho: impl Into<PathBuf>, conteudo: &str) -> ArquivosQueRecusam {
        ArquivosQueRecusam {
            dentro: self.dentro.com(caminho, conteudo),
            ..self
        }
    }

    fn recusa(&self, caminho: &Path) -> Option<Erro> {
        (caminho == self.recusado).then(|| {
            erro_de_arquivo("leitura", caminho)(std::io::Error::new(
                self.especie,
                self.mensagem.clone(),
            ))
        })
    }
}

impl Arquivos for ArquivosQueRecusam {
    /// **Erro para o caminho recusado**, que e o que o adaptador de verdade
    /// responde quando os metadados nao se deixam ler. Ate 29/09/2026 (WPC-68)
    /// a pergunta daqui respondia "e arquivo", e por isso nenhum teste com
    /// este duplo via o que o pre-voo do `arca prepare` e a conferencia do
    /// `arca verify` faziam com o "nao sei".
    fn o_que_ha(&self, caminho: &Path) -> Resultado<OQueHa> {
        match self.recusa(caminho) {
            Some(erro) => Err(erro),
            None => self.dentro.o_que_ha(caminho),
        }
    }

    fn ler_texto(&self, caminho: &Path) -> Resultado<String> {
        match self.recusa(caminho) {
            Some(erro) => Err(erro),
            None => self.dentro.ler_texto(caminho),
        }
    }

    fn ler_texto_alheio(&self, caminho: &Path) -> Resultado<String> {
        match self.recusa(caminho) {
            Some(erro) => Err(erro),
            None => self.dentro.ler_texto_alheio(caminho),
        }
    }

    /// A recusa vale para escrever tambem: e a pasta do pacote guardado que
    /// nao aceita escrita, do criterio 8 da WPC-134.
    fn escrever_atomico(&self, caminho: &Path, conteudo: &str) -> Resultado<()> {
        match self.recusa(caminho) {
            Some(erro) => Err(erro),
            None => self.dentro.escrever_atomico(caminho, conteudo),
        }
    }

    fn criar_diretorio(&self, caminho: &Path) -> Resultado<()> {
        match self.recusa(caminho) {
            Some(erro) => Err(erro),
            None => self.dentro.criar_diretorio(caminho),
        }
    }

    fn listar(&self, caminho: &Path) -> Resultado<Vec<Entrada>> {
        self.dentro.listar(caminho)
    }

    /// A recusa vale para os dois lados: a **origem**, que se lê, e, desde a
    /// WPC-220, o **destino** — o `.parcial` que nao aceita a copia do
    /// `--iso`, do criterio 22.
    fn copiar(&self, origem: &Path, destino: &Path) -> Resultado<()> {
        match self.recusa(origem).or_else(|| self.recusa(destino)) {
            Some(erro) => Err(erro),
            None => self.dentro.copiar(origem, destino),
        }
    }

    fn renomear(&self, origem: &Path, destino: &Path) -> Resultado<()> {
        match self.recusa(origem) {
            Some(erro) => Err(erro),
            None => self.dentro.renomear(origem, destino),
        }
    }

    fn espaco_livre(&self, caminho: &Path) -> Resultado<u64> {
        self.dentro.espaco_livre(caminho)
    }
}

/// Privilegios de mentira: diz se esta elevado e guarda o que teria sido
/// repassado ao relancar. E com ele que C-7 se verifica sem UAC.
pub struct PrivilegiosDeMentira {
    /// `None` reproduz a consulta de token que falhou — o caso em que "nao
    /// sei" nao pode virar "nao elevado".
    pub elevado: Option<bool>,
    pub codigo_do_relancamento: i32,
    pub recusar: bool,
    pub repassados: RefCell<Vec<Vec<String>>>,
}

impl PrivilegiosDeMentira {
    pub fn elevado() -> PrivilegiosDeMentira {
        PrivilegiosDeMentira {
            elevado: Some(true),
            codigo_do_relancamento: 0,
            recusar: false,
            repassados: RefCell::new(Vec::new()),
        }
    }

    pub fn sem_elevacao() -> PrivilegiosDeMentira {
        PrivilegiosDeMentira {
            elevado: Some(false),
            ..PrivilegiosDeMentira::elevado()
        }
    }

    pub fn recusando() -> PrivilegiosDeMentira {
        PrivilegiosDeMentira {
            recusar: true,
            ..PrivilegiosDeMentira::sem_elevacao()
        }
    }

    /// A consulta de token nao responde.
    pub fn indeterminado() -> PrivilegiosDeMentira {
        PrivilegiosDeMentira {
            elevado: None,
            ..PrivilegiosDeMentira::elevado()
        }
    }

    /// O que foi repassado no ultimo relancamento.
    pub fn ultimo_repasse(&self) -> Option<Vec<String>> {
        self.repassados.borrow().last().cloned()
    }
}

impl Privilegios for PrivilegiosDeMentira {
    fn elevado(&self) -> Resultado<bool> {
        self.elevado
            .ok_or_else(|| Erro::ElevacaoIndeterminada("consulta de token de mentira".to_string()))
    }

    fn relancar_elevado(&self, argumentos: &[String]) -> Resultado<i32> {
        self.repassados.borrow_mut().push(argumentos.to_vec());
        if self.recusar {
            return Err(Erro::ElevacaoRecusada);
        }
        Ok(self.codigo_do_relancamento)
    }
}
