//! `arca status` — diagnostico nao destrutivo (§8 do PRD).
//!
//! Diz quatro coisas e nao faz nenhuma: qual dispositivo esta conectado, que
//! imagens ele tem, qual e a entrada de firmware do ARCA e se ha job pendente.
//! Lê o dispositivo, lê o `bcdedit`, e nao escreve em lugar nenhum — nem no
//! `grub.cfg`, nem no firmware, nem no dispositivo.
//!
//! E o comando que se roda **antes** de armar, e o que se roda quando alguma
//! coisa nao esta como se esperava. Por isso ele nomeia o que esta errado em
//! vez de so descrever o que encontrou: uma entrada de firmware apontando para
//! o volume errado e a diferenca entre a maquina bootar no Clonezilla e bootar
//! no Windows com um job armado esperando.

use crate::app::Contexto;
use crate::desfecho::{self, Encontrado};
use crate::dispositivo::{self, Dispositivo};
use crate::erro::Resultado;
use crate::estado::{self, Estado};
use crate::firmware::{self, Alvo, Leitura};
use crate::formato::{linha, tamanho};
use crate::imagens::{self, Pasta};
use crate::portas::{Arquivos, Volume};

use super::list;

/// O alvo que se pergunta ao `bcdedit`: as entradas de boot do firmware, que
/// sao as que apontam para o dispositivo.
const ALVO: &str = "firmware";

/// Se ha job por colher, pelo que o `ARCABOOT` mostra.
///
/// Ate a etapa E4 isto era so "o arquivo existe". A E5 passou a **lê o
/// conteudo**, porque um `estado.json` que existe e nao se lê nao e o mesmo
/// que nao haver job — e a diferenca decide se alguem vai reiniciar achando
/// que nao ha nada esperando.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EstadoDoJob {
    Nenhum,

    /// Ha job armado, e o que ele diz. Junto vai o que se encontrou no lugar
    /// onde o desfecho dele apareceria — julgado pelo selo (C-11, §5.5).
    Pendente {
        estado: Estado,
        desfecho: Encontrado,
    },

    /// Ha `estado.json` e o job **ja foi colhido**. Nao ha nada esperando.
    ///
    /// Acrescentado na etapa E8, e e o que fecha o par que a E5 deixou aberto:
    /// depois de um `arca desarmar`, esta secao mostrava "Boot unico: nao
    /// armado" ao lado de um job pendente, e ninguem encerrava o job. Quem
    /// encerra e o `arca resultado`, ao colher; o arquivo continua no
    /// dispositivo porque ele e o unico registro que liga um selo a um nome
    /// (ver [`crate::estado::Situacao`]).
    Colhido {
        estado: Estado,
    },

    /// O `estado.json` esta la e nao da para entender. **Nao e "nao ha job"**:
    /// o dispositivo pode estar armado, e o que dizia qual job era este se
    /// perdeu.
    ///
    /// Carrega o motivo em texto porque ha duas origens diferentes com o mesmo
    /// significado para quem lê — o arquivo nao se deixou abrir, ou abriu e
    /// nao se deixou entender — e nenhuma das duas pode virar ausencia.
    Ilegivel {
        motivo: String,
    },

    /// Nao ha caminho para o `estado.json`, e isso nao e o mesmo que nao haver
    /// job: e o ARCA nao ter conseguido perguntar.
    ///
    /// Carrega o motivo porque ha **dois**, e eles pedem reacoes diferentes:
    /// nao existir `ARCABOOT`, e existir sem letra atribuida
    /// (`Erro::VolumeSemLetra`). No segundo o dispositivo esta na mesa e pode
    /// ter job armado — dizer "sem ARCABOOT" ali mandaria alguem procurar um
    /// dispositivo que ja esta conectado.
    SemOndeOlhar {
        motivo: String,
    },
}

/// Tudo que o `status` colheu, antes de virar texto.
pub struct Diagnostico<'a> {
    pub dispositivo: &'a Dispositivo,
    pub pastas: &'a [Pasta],
    pub firmware: &'a Leitura,
    pub estado_do_job: EstadoDoJob,
}

pub fn executar(contexto: &Contexto) -> Resultado<()> {
    let dispositivo = dispositivo::encontrar(contexto.discos)?;
    let raiz_do_vault = dispositivo.raiz_do_vault()?;
    let pastas = imagens::enumerar(contexto.arquivos, &raiz_do_vault)?;

    let firmware = firmware::enumerar(contexto.firmware, ALVO)?;

    let estado_do_job = ler_o_job(contexto.arquivos, &dispositivo, &raiz_do_vault);

    contexto.registro.info(format!(
        "status · {} entrada(s) no firmware · entrada do ARCA: {} · boot unico: {} · job: {}",
        firmware.entradas.len(),
        match firmware.entrada_do_arca() {
            Some(achado) => format!("{} ({:?})", achado.descricao, achado.procedencia),
            None => "nenhuma".to_string(),
        },
        if firmware.tem_boot_unico() {
            "armado"
        } else {
            "nao armado"
        },
        match &estado_do_job {
            EstadoDoJob::Nenhum => "nenhum".to_string(),
            EstadoDoJob::Pendente { estado, desfecho } => format!(
                "{} · selo {} · desfecho: {desfecho:?}",
                estado.descricao(),
                estado.selo
            ),
            EstadoDoJob::Colhido { estado } => {
                format!("{} · selo {} · ja colhido", estado.descricao(), estado.selo)
            }
            EstadoDoJob::Ilegivel { motivo } => format!("estado ilegivel: {motivo}"),
            EstadoDoJob::SemOndeOlhar { motivo } => format!("sem onde olhar: {motivo}"),
        },
    ));

    print!(
        "{}",
        montar(&Diagnostico {
            dispositivo: &dispositivo,
            pastas: &pastas,
            firmware: &firmware,
            estado_do_job,
        })
    );
    Ok(())
}

/// O job pendente, pelo `estado.json`, e o que ha no lugar do desfecho dele.
///
/// Nao ha decisao nenhuma sendo tomada aqui: `arca status` diagnostica. Quem
/// colhe o desfecho, desarma e imprime a §5.4 e a etapa E8. O que este comando
/// entrega e a resposta a "o que ha no dispositivo agora", com o selo ja
/// julgado — e e por isso que ele e o comando que se roda antes de armar.
fn ler_o_job(
    arquivos: &dyn Arquivos,
    dispositivo: &Dispositivo,
    raiz_do_vault: &std::path::Path,
) -> EstadoDoJob {
    // Nao ha **um** motivo para nao haver caminho, ha dois: nao existir
    // `ARCABOOT`, e existir sem letra atribuida (`Erro::VolumeSemLetra`). Sao
    // situacoes diferentes para quem esta olhando — na segunda o dispositivo
    // esta na mesa e pode ter job armado —, e por isso o motivo vai junto em
    // vez de virar uma frase so.
    let caminho = match dispositivo.caminho_do_estado() {
        Ok(caminho) => caminho,
        Err(erro) => {
            return EstadoDoJob::SemOndeOlhar {
                motivo: erro.to_string(),
            };
        }
    };

    // Sem `existe()` antes, e nao por descuido. Um `bool` nao tem como dizer
    // "nao sei", e `Path::exists` transforma qualquer falha de I/O em `false`:
    // perguntar antes de lê seria fazer a pergunta a quem ja confundiu "nao
    // esta la" com "nao consegui olhar". Lê-se, e o erro diz qual dos dois foi
    // — ver [`Erro::e_arquivo_ausente`].
    let estado = match estado::ler(arquivos, &caminho) {
        Ok(estado) => estado,
        Err(erro) if erro.e_arquivo_ausente() => return EstadoDoJob::Nenhum,
        // Tudo o mais e o arquivo estar la sem se deixar entender — recusado
        // pelo leitor, ou nao lido por problema de disco ou permissao. **Nunca**
        // vira "nao ha job": um dispositivo com job armado e estado corrompido
        // continua armado.
        Err(erro) => {
            return EstadoDoJob::Ilegivel {
                motivo: erro.to_string(),
            };
        }
    };

    // Um job colhido nao tem desfecho a procurar: ele ja foi lido e dito. Ir
    // olhar de novo faria o `arca status` reabrir uma pergunta que o
    // `arca resultado` fechou — e, pior, um `arca-fim.txt` que a proxima
    // operacao truncasse apareceria aqui como "o boot nao aconteceu" para um
    // job que aconteceu.
    if estado.situacao == crate::estado::Situacao::Colhido {
        return EstadoDoJob::Colhido { estado };
    }

    // O `estado.json` ja passou pelo leitor, que cobra a coerencia de que a
    // pasta sai. A recusa aqui e de um estado que ninguem escreve, e ela e
    // dita como as outras: o estado nao serve.
    let pasta_do_log = match estado.pasta_do_log() {
        Ok(pasta) => pasta,
        Err(recusa) => {
            return EstadoDoJob::Ilegivel {
                motivo: recusa.to_string(),
            };
        }
    };

    let onde = estado::caminho_do_desfecho(raiz_do_vault, &pasta_do_log);

    // Pelo mesmo caminho: "nao ha desfecho" quer dizer que o boot nao
    // aconteceu (C-12), e "nao consegui lê" nao diz nada sobre o boot.
    // Confundi-las faria um backup bem-sucedido com o arquivo ilegivel sair
    // como boot que nunca ocorreu — o padrao que o ADR-0005 nomeou no firmware.
    //
    // `ler_texto_alheio` porque quem escreveu foi o `echo` de um bash do outro
    // lado do reinicio, e nao o ARCA: um byte solto nao pode fazer o desfecho
    // inteiro sumir.
    let desfecho = match arquivos.ler_texto_alheio(&onde) {
        Ok(texto) => Encontrado::Arquivo(desfecho::julgar(&desfecho::ler(&texto), &estado.selo)),
        Err(erro) if erro.e_arquivo_ausente() => Encontrado::SemArquivo,
        Err(erro) => Encontrado::NaoDeuParaLer {
            motivo: erro.to_string(),
        },
    };

    // A recusa de S-7 com os mesmos dois nomes que o `arca resultado` vai
    // dizer ao colher (WPC-675).
    let desfecho = crate::computador::os_dois_da_recusa(
        desfecho,
        arquivos,
        raiz_do_vault,
        &pasta_do_log,
        &estado.computador,
    );

    EstadoDoJob::Pendente { estado, desfecho }
}

/// O diagnostico inteiro, em texto.
///
/// # Curto desde a WPC-670
///
/// WPC-670, 08/12/2026: a tela diz so o que aconteceu e o que fazer; o porque
/// mora aqui. Sairam o identificador da entrada, o `partition=R:`, o `.efi`,
/// o selo, o momento do armar e a pasta do desfecho: nenhum deles muda o que
/// quem esta na frente da tela faz, e todos continuam no `arca.log` ou no
/// proprio dispositivo. Ficou o que responde as perguntas do comando — qual
/// dispositivo, se ha algo armado e o que fazer — e os avisos que protegem o
/// disco, numa linha cada.
pub fn montar(diagnostico: &Diagnostico) -> String {
    let mut saida = String::new();

    saida.push_str(&secao_do_dispositivo(diagnostico.dispositivo));
    saida.push('\n');

    // Sem segunda formatacao das imagens: a saida do §5.4 e criterio de aceite
    // da E1, e duas versoes dela divergiriam na primeira mudanca.
    saida.push_str(&list::montar(
        diagnostico.pastas,
        diagnostico.dispositivo.vault.livre_bytes,
        list::Descricoes::Omitir,
    ));
    saida.push('\n');

    saida.push_str(&secao_do_boot(
        diagnostico.firmware,
        diagnostico.dispositivo,
    ));
    saida.push('\n');

    saida.push_str(&secao_do_job(
        diagnostico.firmware,
        &diagnostico.estado_do_job,
    ));
    saida
}

/// As duas particoes, e mais nada.
///
/// Ate 09/12/2026 (WPC-693) o bloco fechava com uma terceira linha quando o
/// Windows chamava o `ARCABOOT` de midia removivel: "este dispositivo so boota
/// pelo menu do F12". Ela dava como certa uma recusa do `bcdedit` que ninguem
/// mediu num disco assim, e saiu sem deixar outra no lugar. O que o computador
/// aceita so se sabe gravando e relendo, e isso e do [`crate::armar`].
fn secao_do_dispositivo(dispositivo: &Dispositivo) -> String {
    let mut saida = String::from("Dispositivo ARCA\n");

    saida.push_str(&linha(
        dispositivo::ARCAVAULT,
        &descrever(&dispositivo.vault),
    ));
    // O nome no lugar do papel, quando o `ARCABOOT` tem um (C-16): e o mesmo
    // rotulo que o Explorer mostra, e e ele que diz qual dos dispositivos
    // esta conectado.
    let nome = dispositivo
        .boot
        .as_ref()
        .and_then(|boot| boot.rotulo.as_deref())
        .and_then(dispositivo::nome_do_boot);

    saida.push_str(&linha(
        nome.unwrap_or(dispositivo::ARCABOOT),
        &match &dispositivo.boot {
            Some(boot) => descrever(boot),
            // Sem `ARCABOOT` da para listar imagens, e nao da para armar: a
            // receita e o estado do job moram nele (§4.1).
            None => "ausente · sem ele nao da para armar".to_string(),
        },
    ));

    saida
}

fn descrever(volume: &Volume) -> String {
    let letra = match volume.letra {
        Some(letra) => format!("{letra}:"),
        // Sem letra o volume existe e nao tem caminho. `arca list` recusa antes
        // de chegar aqui; o status tem de dizer por que.
        None => "sem letra".to_string(),
    };

    format!(
        "{letra} · {} · {}",
        volume.sistema_de_arquivos,
        tamanho(volume.total_bytes)
    )
}

/// A entrada do ARCA no firmware, e por onde o computador boota quando
/// ninguem pede nada.
fn secao_do_boot(leitura: &Leitura, dispositivo: &Dispositivo) -> String {
    let mut saida = String::from("Boot deste computador\n");

    let Some(achado) = leitura.entrada_do_arca() else {
        // Esta linha dizia "a etapa E7 cria a entrada", e a E7 chegou fazendo
        // o contrario: ela **recusa** em vez de criar (C-4). Depois mandou
        // para o `arca prepare`, que apaga o disco; desde a WPC-664 manda para
        // o `arca sondar`, que cria a entrada sem apagar nada — o caso comum
        // desta linha e um dispositivo pronto num computador que nunca o viu.
        saida.push_str(&linha("Entrada de boot", "nenhuma · crie com: arca sondar"));
        return saida;
    };

    // A legada (C-4) aparece pelo nome que tem, sem nota: e a entrada certa
    // com o nome antigo, e quem a renomeia e o armar, sozinho. A pessoa nao
    // tem nada a fazer com isso.
    let destino = match (&achado.entrada.caminho, &achado.entrada.alvo) {
        // Sem `.efi` a entrada nao boota em nada, aponte para onde apontar.
        (None, _) => "incompleta".to_string(),
        (Some(_), Some(alvo)) => confere_com_o_arcaboot(alvo, dispositivo),
        (Some(_), None) => "sem destino".to_string(),
    };
    saida.push_str(&linha(
        "Entrada de boot",
        &format!("{} · {destino}", achado.descricao),
    ));

    saida.push_str(&secao_da_ordem_de_boot(leitura, dispositivo));

    saida
}

/// O que esta entrada diz sobre chegar ao `ARCABOOT` que esta na mesa.
///
/// **Tres estados, e nao dois** — e o terceiro e C-14, que nasceu de P-28. Ver
/// [ADR-0021](../../docs/adr/0021-uma-entrada-sem-alvo-na-ordem-nao-e-seguranca.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Alcance {
    /// O alvo e o `ARCABOOT` desta mesa: bootar por ela e bootar no
    /// dispositivo.
    Leva,

    /// O alvo e outra coisa, e da para conferir que e outra coisa — ou nao ha
    /// `ARCABOOT` conectado a que chegar.
    NaoLeva,

    /// A entrada **nao diz** para onde aponta, e o firmware a resolve no POST.
    /// Nao e "nao leva": e a falta da resposta.
    NaoSeSabe,
}

/// Se esta entrada leva ao `ARCABOOT` que esta na mesa.
///
/// A versao de julgamento do `confere_com_o_arcaboot`, e ela responde
/// **`NaoLeva`** para o que da para conferir que e outra coisa e **`NaoSeSabe`**
/// para o que nao declara alvo nenhum.
///
/// # A entrada por caminho de dispositivo e `NaoLeva`, e nao `NaoSeSabe`
///
/// O `{bootmgr}` aponta para `partition=\Device\HarddiskVolume1`: uma particao
/// concreta, que so nao da para conferir por letra. Chama-lo de "nao se sabe"
/// faria o aviso de P-28 sair em toda tela — ele esta em primeiro desde sempre
/// —, e um aviso que dispara sempre e o mesmo que nao avisar. **Ter `device` e
/// apontar para alguma coisa**; e a ausencia dele que e o buraco.
pub fn alcance(entrada: &firmware::EntradaDeFirmware, dispositivo: &Dispositivo) -> Alcance {
    // Sem `ARCABOOT` na mesa nao ha a que chegar, e ai nem a entrada sem alvo
    // e duvida: nenhum reinicio boota num dispositivo que nao esta conectado.
    let Some(boot) = &dispositivo.boot else {
        return Alcance::NaoLeva;
    };
    let Some(alvo) = &entrada.alvo else {
        return Alcance::NaoSeSabe;
    };
    match (alvo.letra(), boot.letra) {
        (Some(apontada), Some(atual)) if apontada.eq_ignore_ascii_case(&atual) => Alcance::Leva,
        _ => Alcance::NaoLeva,
    }
}

/// Onde o dispositivo esta na ordem permanente, e por quantas entradas.
///
/// # Por que isto e uma funcao publica, e nao um `if` repetido
///
/// A E9 precisa da mesma pergunta que a E8 ja fazia: antes de reiniciar para
/// uma **restauracao**, o aviso de que a maquina boota no dispositivo sozinha
/// deixa de ser chateacao e passa a ser "religar apaga o disco de novo". Duas
/// versoes da mesma regra divergem na primeira mudanca — foi por isso que o
/// `arca resultado` reusa `list::montar` em vez de formatar de novo, e e por
/// isso que a regra que decide o aviso mora aqui, num lugar so.
///
/// O que ela **nao** faz e o texto: `arca status` diz uma coisa e
/// `arca restore` diz outra, porque os dois estao em momentos diferentes. O
/// que se compartilha e o julgamento, e nao a frase.
pub struct LugarNaOrdem {
    /// A posicao da **primeira** entrada da ordem que leva ao `ARCABOOT` desta
    /// mesa. `None` quando nenhuma leva.
    pub posicao: Option<usize>,

    /// Quantas entradas da ordem levam a ele. Desde o marco de 22/08 sao
    /// **duas** nesta maquina — a `{f4057bd0}` do ARCA e a `{687478f2}`
    /// `UEFI OS` que o firmware criou —, e e por isso que a pergunta e sobre o
    /// alvo e nunca sobre o nome.
    pub quantas: usize,

    /// O nome da primeira entrada **a frente** do dispositivo que nao diz para
    /// onde aponta — ou de qualquer uma da ordem, quando ele nao esta nela.
    ///
    /// `None` quando toda entrada a frente declara alvo, que e o caso desta
    /// maquina enquanto o `{bootmgr}` estiver em primeiro. E P-28.
    pub sem_alvo_a_frente: Option<String>,
}

impl LugarNaOrdem {
    /// Se todo reinicio boota no dispositivo. Falso tambem quando ele nao esta
    /// na ordem — que e a resposta certa e a tranquilizadora ao mesmo tempo.
    pub fn em_primeiro(&self) -> bool {
        self.posicao == Some(0)
    }
}

/// Percorre a ordem permanente resolvendo cada identificador na entrada que ele
/// nomeia, e pergunta se o alvo e o `ARCABOOT` que esta na mesa.
///
/// **Quem chama tem de ter conferido `viu_o_gerenciador` antes.** Uma leitura
/// que nao se deixou entender produz ordem vazia, e ordem vazia sai daqui como
/// "o dispositivo esta fora da ordem" — a resposta tranquilizadora. Ver a
/// guarda em `secao_da_ordem_de_boot`.
pub fn lugar_do_dispositivo(leitura: &Leitura, dispositivo: &Dispositivo) -> LugarNaOrdem {
    let julgadas: Vec<Alcance> = leitura
        .ordem_resolvida()
        .map(|(_, entrada)| match entrada {
            Some(entrada) => alcance(entrada, dispositivo),
            // Um identificador da ordem sem bloco na leitura nao diz para onde
            // aponta, e isso e a mesma falta de resposta que P-28 nomeia.
            None => Alcance::NaoSeSabe,
        })
        .collect();

    let posicao = julgadas.iter().position(|a| *a == Alcance::Leva);

    LugarNaOrdem {
        posicao,
        quantas: julgadas.iter().filter(|a| **a == Alcance::Leva).count(),
        // So o que esta **a frente** do dispositivo decide o boot; estando ele
        // fora da ordem, toda a ordem esta a frente. E sem `ARCABOOT` na mesa
        // nao ha duvida a levantar, pelo mesmo motivo que ha em [`alcance`]:
        // nenhum reinicio boota num dispositivo que nao esta conectado.
        sem_alvo_a_frente: dispositivo
            .boot
            .is_some()
            .then(|| leitura.primeira_sem_alvo(posicao.unwrap_or(julgadas.len())))
            .flatten(),
    }
}

/// O aviso de quando religar pode bootar no dispositivo sem ninguem pedir.
///
/// Uma linha so desde a WPC-670 (08/12/2026), a mesma que o fim do
/// `arca prepare` usa. O porque — a entrada que nao diz para onde aponta e
/// que o firmware resolve no POST (P-28), e o ciclo de boot que poe o
/// dispositivo em primeiro (ADR-0009) — mora nos comentarios de
/// [`secao_da_ordem_de_boot`].
///
/// Dizia "o SSD" ate a WPC-694 (09/12/2026), quando o pendrive preparado
/// passou a ser um dispositivo tambem.
const AVISO_DA_ENTRADA_SEM_ALVO: &str =
    "  Ao religar, remova o dispositivo para ter certeza de que o Windows sobe.\n";

/// O aviso de quando o dispositivo esta em primeiro na ordem permanente.
///
/// Ate a WPC-694 (09/12/2026) dizia "Remova o SSD antes de religar: com ele
/// conectado, o computador boota nele." Com "o dispositivo" no lugar de "o
/// SSD" a linha passava de 80 colunas, e o "com ele conectado" virou "senao",
/// na redacao que o usuario aprovou na WPC-692.
const AVISO_DO_DISPOSITIVO_EM_PRIMEIRO: &str =
    "  Remova o dispositivo antes de religar: senao o computador boota nele.\n";

/// Por onde a maquina boota quando ninguem pede nada, e o que isso muda no
/// proximo reinicio.
///
/// **Le, e nunca escreve.** C-5 proibe o ARCA de mexer na ordem permanente, e
/// a proibicao nao tem clausula para o caso de ele achar que esta arrumando. O
/// que o ARCA pode fazer e dizer o que leu — e pedir para tirar o dispositivo.
///
/// A linha existe desde o
/// [ADR-0009](../../docs/adr/0009-a-ordem-permanente-muda-no-ciclo-de-boot.md),
/// e o que a motivou foi uma medicao: **o ciclo de boot pelo dispositivo poe a
/// entrada de volta na ordem**, e depois de um backup ela costuma estar em
/// primeiro. Inerte, o dispositivo para no menu do Clonezilla e espera
/// alguem; armado, a receita roda. Remover o dispositivo antes de religar
/// resolve os dois, e e o que o aviso de C-9 ja pedia.
///
/// # A pergunta e sobre o dispositivo, e nao sobre a entrada do ARCA
///
/// A primeira versao desta funcao procurava **a entrada chamada `ARCA`** na
/// ordem, e a revisao pegou o furo com a captura desta propria maquina: o
/// `bcdedit-enum-firmware-2026-08-22-pos-marco.txt` tem **duas** entradas em
/// `partition=R:` — a `{f4057bd0}` do ARCA e a `{687478f2}` `UEFI OS` que o
/// firmware criou —, e foi pela segunda que a maquina bootou (`Boot0001* UEFI
/// OS`, no `nvram-live-2026-08-22.txt`). Com a `{687478f2}` em primeiro e a do
/// ARCA em segundo, aquela versao diria `2o de 3 · o Windows vem antes` e
/// engoliria o aviso, enquanto todo reinicio com o SSD conectado continuaria
/// bootando no dispositivo.
///
/// O que decide o boot e **para onde a entrada aponta**, e nao como ela se
/// chama — que e a mesma licao de C-4 e de C-6, aplicada a ordem.
///
/// # A entrada sem alvo (P-28)
///
/// Uma entrada que o `bcdedit` imprime so com o nome, sem `device` nem
/// `path`, e resolvida pelo firmware no POST, pelo que estiver conectado. O
/// ARCA nao tem contra o que conferi-la: com uma dessas a frente do
/// dispositivo, a tela **nao afirma** que religar sobe o Windows — ninguem
/// mediu que nao sobe, e ninguem mediu que sobe.
fn secao_da_ordem_de_boot(leitura: &Leitura, dispositivo: &Dispositivo) -> String {
    // Sem o bloco do `{fwbootmgr}`, `ordem_permanente` vem vazia — e vazia e
    // indistinguivel de "o dispositivo esta fora da ordem", que e a resposta
    // tranquilizadora. `firmware::ler` nunca falha, e e para exatamente isto
    // que `viu_o_gerenciador` existe: "nao entendi a resposta" nao pode virar
    // uma afirmacao de seguranca. Mesma guarda que `armar` e `desarme` fazem.
    if !leitura.viu_o_gerenciador {
        return linha("Ordem de boot", "nao deu para ler");
    }

    let LugarNaOrdem {
        posicao,
        sem_alvo_a_frente,
        ..
    } = lugar_do_dispositivo(leitura, dispositivo);

    // "Nao leva ao dispositivo" e uma afirmacao, e ela nao pode ser feita por
    // cima de uma entrada que nao diz para onde aponta — P-28. Isso vale com
    // o dispositivo fora da ordem e com ele atras de outra entrada.
    if sem_alvo_a_frente.is_some() {
        let mut saida = linha("Ordem de boot", "incerta");
        saida.push_str(AVISO_DA_ENTRADA_SEM_ALVO);
        return saida;
    }

    match posicao {
        None => linha("Ordem de boot", "ok · o dispositivo nao esta nela"),
        Some(0) => {
            let mut saida = linha("Ordem de boot", "o dispositivo vem primeiro");
            saida.push_str(AVISO_DO_DISPOSITIVO_EM_PRIMEIRO);
            saida
        }
        // O que vem antes decide, e o nome dele fica porque e o que a pessoa
        // reconhece no menu do firmware.
        Some(_) => {
            let (identificador, entrada) = leitura
                .ordem_resolvida()
                .next()
                .expect("a ordem tem o dispositivo depois do primeiro");
            let nome = firmware::nome_na_ordem(identificador, entrada);
            linha("Ordem de boot", &format!("ok · `{nome}` em primeiro"))
        }
    }
}

/// Se a entrada de firmware aponta para o `ARCABOOT` que esta na mesa.
///
/// Esta e a pergunta que o `status` existe para responder. A entrada guarda uma
/// letra, e letra muda de uma conexao para outra: uma entrada apontando para a
/// letra de ontem manda a maquina bootar em outra coisa — ou em nada. Armar
/// reaponta a entrada (C-6), e por isso a tela so diz o que viu.
fn confere_com_o_arcaboot(alvo: &Alvo, dispositivo: &Dispositivo) -> String {
    let Some(boot) = &dispositivo.boot else {
        return "nao da para conferir sem o ARCABOOT".to_string();
    };

    match (alvo.letra(), boot.letra) {
        (Some(apontada), Some(atual)) if apontada.eq_ignore_ascii_case(&atual) => {
            "aponta para este dispositivo".to_string()
        }
        (Some(_), Some(_)) => "aponta para outro volume".to_string(),
        // Uma entrada por caminho de dispositivo (`\Device\HarddiskVolume1`)
        // nao da para conferir por letra, e inventar uma correspondencia aqui
        // seria pior do que admitir que nao se sabe.
        _ => "nao da para conferir".to_string(),
    }
}

/// Se ha job por colher, pelos dois sinais independentes que existem: a marca
/// de boot unico no firmware e o `estado.json` do `ARCABOOT`.
///
/// # Os dois podem discordar, e discordar nao e contradicao
///
/// Um `arca desarmar` limpa a marca de boot unico e **nao toca no
/// `estado.json`** — desarmar nao consulta estado nenhum (C-1) e nao escreve
/// nele. Depois dele esta secao mostra "Boot unico: nao armado" ao lado de um
/// job por colher, e isso e exatamente o que aconteceu: o dispositivo esta
/// inerte, e o job continua registrado. Quem encerra o job e o
/// `arca resultado`, ao colher o desfecho — e e o que a tela manda rodar.
///
/// # O rotulo e `Ultimo job` em todo caso
///
/// O titulo ja foi `Job pendente` fixo, e um job **colhido** saia debaixo
/// dele — uma versao menor da contradicao que a E8 existia para fechar. Um
/// rotulo so, com a situacao no valor, nao afirma nada que o valor nao diga.
///
/// O estado ilegivel **nunca** vira "nenhum": um dispositivo com job armado e
/// estado corrompido continua armado, e a linha manda desarmar.
fn secao_do_job(leitura: &Leitura, estado: &EstadoDoJob) -> String {
    let mut saida = String::from("Job\n");

    saida.push_str(&linha(
        "Boot unico",
        if leitura.tem_boot_unico() {
            "armado"
        } else {
            "nao armado"
        },
    ));

    match estado {
        EstadoDoJob::Nenhum => saida.push_str(&linha("Ultimo job", "nenhum")),
        EstadoDoJob::Pendente { estado, desfecho } => {
            saida.push_str(&linha(
                "Ultimo job",
                &format!("{} · por colher", estado.descricao()),
            ));
            saida.push_str(&linha("Desfecho", &desfecho.to_string()));
            saida.push_str("  Rode: arca resultado\n");
        }
        EstadoDoJob::Colhido { estado } => saida.push_str(&linha(
            "Ultimo job",
            &format!("{} · ja colhido", estado.descricao()),
        )),
        EstadoDoJob::Ilegivel { .. } => {
            saida.push_str(&linha("Ultimo job", "ilegivel"));
            saida.push_str("  O dispositivo pode estar armado. Rode: arca desarmar\n");
        }
        // O motivo vai junto, e nao uma frase fixa: com o `ARCABOOT` sem
        // letra, dizer "sem ARCABOOT" mandaria alguem procurar um dispositivo
        // que ja esta conectado.
        EstadoDoJob::SemOndeOlhar { motivo } => {
            saida.push_str(&linha("Ultimo job", "nao da para ler"));
            saida.push_str(&format!("  {motivo}\n"));
        }
    }

    saida
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::duplos::{ArquivosEmMemoria, ArquivosQueRecusam, RelogioParado, momento, volume};
    use crate::estado::{MomentoDoArmar, Situacao};
    use crate::imagens::{Especie, Veredito};
    use crate::nome::Nome;
    use crate::receita::{Disco, Operacao, Selo};

    const PT: &str = include_str!("../../recursos/capturas/bcdedit-enum-firmware-pt.txt");
    const LEGADO: &str =
        include_str!("../../recursos/capturas/bcdedit-enum-firmware-legado-pt.txt");
    /// O firmware desta maquina **depois** do primeiro backup do ARCA, com a
    /// entrada de volta na ordem permanente e em primeiro (ADR-0009).
    const POS_MARCO: &str =
        include_str!("../../recursos/capturas/bcdedit-enum-firmware-2026-08-22-pos-marco.txt");

    const DO_JOB: &str = "a3f1c9e07b2d4856";
    const DE_OUTRO: &str = "7e02b4d1af963c85";
    const ESTADO: &str = r"R:\arca\estado.json";

    fn estado_gravado() -> Estado {
        Estado {
            computador: crate::duplos::placa_do_wpc(),
            selo: Selo::novo(DO_JOB).unwrap(),
            comando: Operacao::Backup,
            nome: Some(Nome::novo("2026-08-22_Apps").unwrap()),
            disco: Some(Disco::novo("nvme0n1").unwrap()),
            armado_em: MomentoDoArmar::agora(&RelogioParado::em("2026-08-22T18:14:03")),
            situacao: Situacao::Armado,
        }
    }

    fn job_pendente(desfecho: Encontrado) -> EstadoDoJob {
        EstadoDoJob::Pendente {
            estado: estado_gravado(),
            desfecho,
        }
    }

    /// O diagnostico montado com um estado de job qualquer, e o resto fixo.
    fn com_estado(estado_do_job: EstadoDoJob) -> String {
        montar(&Diagnostico {
            dispositivo: &dispositivo_conectado(),
            pastas: &uma_imagem(),
            firmware: &firmware::ler(PT),
            estado_do_job,
        })
    }

    fn dispositivo_conectado() -> Dispositivo {
        Dispositivo {
            vault: volume(
                dispositivo::ARCAVAULT,
                'E',
                254_000_000_000,
                196_400_000_000,
            ),
            boot: Some(Volume {
                sistema_de_arquivos: "FAT32".to_string(),
                ..volume(dispositivo::ARCABOOT, 'R', 1_700_000_000, 1_070_000_000)
            }),
        }
    }

    fn uma_imagem() -> Vec<Pasta> {
        vec![Pasta {
            nome: "2026-08-21_WindowsCompleto".to_string(),
            tamanho_bytes: 38_823_623_035,
            modificado_em: Some(momento("2026-08-21T12:56:31")),
            especie: Especie::Imagem {
                veredito: Some(Veredito::Aprovada),
            },
            descricao: None,
            placa: None,
        }]
    }

    fn montar_com(dispositivo: &Dispositivo, texto_do_bcdedit: &str) -> String {
        let leitura = firmware::ler(texto_do_bcdedit);
        montar(&Diagnostico {
            dispositivo,
            pastas: &uma_imagem(),
            firmware: &leitura,
            estado_do_job: EstadoDoJob::Nenhum,
        })
    }

    #[test]
    fn o_status_responde_as_quatro_perguntas() {
        // O criterio de aceite da etapa, em texto: dispositivo, imagens,
        // entrada de firmware, job pendente.
        let saida = montar_com(&dispositivo_conectado(), PT);

        assert!(saida.contains("Dispositivo ARCA"), "faltou o dispositivo");
        assert!(
            saida.contains(&linha(dispositivo::ARCABOOT, "R: · FAT32 · 1,6 GB")),
            "faltou o ARCABOOT:\n{saida}"
        );
        assert!(
            saida.contains("2026-08-21_WindowsCompleto"),
            "faltaram as imagens"
        );
        assert!(
            saida.contains("Entrada de boot"),
            "faltou a entrada de firmware:\n{saida}"
        );
        assert!(saida.contains("Boot unico"), "faltou o job:\n{saida}");
        // Sem `estado.json`, a linha diz que nao ha job — e nao afirma que ha
        // um por colher.
        assert!(saida.contains(&linha("Ultimo job", "nenhum")), "{saida}");
        assert!(!saida.contains("por colher"), "{saida}");
    }

    #[test]
    fn a_tela_nao_traz_identificador_nem_passa_de_80_colunas() {
        // WPC-670: nada do funcionamento interno na tela — nem GUID, nem
        // `partition=`, nem ID de regra —, e nenhuma linha passa de 80 colunas.
        // O caso e o mais carregado que ha: o dispositivo em primeiro na
        // ordem e um job por colher.
        let leitura = firmware::ler(POS_MARCO);
        let saida = montar(&Diagnostico {
            dispositivo: &dispositivo_conectado(),
            pastas: &uma_imagem(),
            firmware: &leitura,
            estado_do_job: job_pendente(Encontrado::SemArquivo),
        });

        for proibido in [
            "{f4057bd0",
            "partition=",
            ".efi",
            "(C-",
            "C-5",
            "P-28",
            "ADR-",
            DO_JOB,
        ] {
            assert!(!saida.contains(proibido), "sobrou `{proibido}`:\n{saida}");
        }
        let desfecho = Encontrado::SemArquivo.to_string();
        for linha in saida.lines().filter(|linha| !linha.contains(&desfecho)) {
            assert!(
                linha.chars().count() <= 80,
                "linha com mais de 80 colunas: `{linha}`"
            );
        }
    }

    #[test]
    fn a_entrada_que_aponta_para_o_arcaboot_e_reconhecida() {
        let saida = montar_com(&dispositivo_conectado(), PT);
        assert!(
            saida.contains(&linha(
                "Entrada de boot",
                "ARCA · aponta para este dispositivo"
            )),
            "{saida}"
        );
    }

    #[test]
    fn a_entrada_que_aponta_para_outra_letra_e_denunciada() {
        // Letra muda de uma conexao para outra. Uma entrada apontando para a
        // letra de ontem manda a maquina bootar em outra coisa, e o status
        // existe para dizer isso.
        let dispositivo = Dispositivo {
            boot: Some(volume(
                dispositivo::ARCABOOT,
                'S',
                1_700_000_000,
                1_070_000_000,
            )),
            ..dispositivo_conectado()
        };

        let saida = montar_com(&dispositivo, PT);
        assert!(
            saida.contains(&linha("Entrada de boot", "ARCA · aponta para outro volume")),
            "{saida}"
        );
    }

    #[test]
    fn a_entrada_legada_aparece_pelo_nome_que_tem() {
        // C-4: nao e um problema a resolver a mao, e a entrada certa com o nome
        // antigo, e quem a renomeia e o armar. A tela mostra o nome e nao
        // explica a migracao.
        let saida = montar_com(&dispositivo_conectado(), LEGADO);

        assert!(
            saida.contains(&linha(
                "Entrada de boot",
                "Clonezilla · aponta para este dispositivo"
            )),
            "{saida}"
        );
        assert!(!saida.contains("(C-4)"), "{saida}");
    }

    #[test]
    fn sem_entrada_de_firmware_o_status_diz_o_que_fazer() {
        let saida = montar_com(&dispositivo_conectado(), "");

        assert!(
            saida.contains(&linha("Entrada de boot", "nenhuma · crie com: arca sondar")),
            "{saida}"
        );
    }

    #[test]
    fn o_boot_unico_armado_aparece() {
        // Job armado e a diferenca entre a maquina reiniciar no Windows e
        // reiniciar no Clonezilla com uma receita esperando. A linha diz
        // `armado`; o GUID para onde a marca aponta fica fora da tela.
        let texto = concat!(
            "\r\nGerenciador de Inicialização de Firmware\r\n",
            "----------------------------------------\r\n",
            "identificador           {fwbootmgr}\r\n",
            "displayorder            {bootmgr}\r\n",
            "bootsequence            {f4057bd0-65a4-11f1-b0f1-aa4ed9bd2b34}\r\n"
        );

        let saida = montar_com(&dispositivo_conectado(), texto);
        assert!(saida.contains(&linha("Boot unico", "armado")), "{saida}");
        assert!(!saida.contains("{f4057bd0"), "{saida}");
    }

    #[test]
    fn sem_boot_unico_o_firmware_esta_inerte() {
        let saida = montar_com(&dispositivo_conectado(), PT);
        assert!(
            saida.contains(&linha("Boot unico", "nao armado")),
            "{saida}"
        );
    }

    /// Se a tela pede para tirar o dispositivo antes de religar, por qualquer
    /// dos dois motivos.
    fn pede_para_remover_o_dispositivo(saida: &str) -> bool {
        saida.contains(AVISO_DA_ENTRADA_SEM_ALVO)
            || saida.contains(AVISO_DO_DISPOSITIVO_EM_PRIMEIRO)
    }

    #[test]
    fn sem_entrada_do_dispositivo_na_ordem_nao_ha_o_que_avisar() {
        // A configuracao desta maquina **antes** do marco: `displayorder` com
        // so o `{bootmgr}`. E o caso em que nao ha nada a avisar.
        let saida = montar_com(&dispositivo_conectado(), PT);
        assert!(
            saida.contains(&linha("Ordem de boot", "ok · o dispositivo nao esta nela")),
            "{saida}"
        );
        assert!(
            !pede_para_remover_o_dispositivo(&saida),
            "avisou de um perigo que nao ha:\n{saida}"
        );
    }

    #[test]
    fn o_dispositivo_em_primeiro_na_ordem_pede_para_remover_o_dispositivo() {
        // **O caso que motivou a linha, e ele nao e construido: e a captura do
        // firmware desta maquina depois do primeiro backup** (ADR-0009). Um
        // caso montado a mao aqui provaria que sei montar `displayorder`.
        //
        // Ela tras **duas** entradas em `partition=R:` — a `{f4057bd0}` do
        // ARCA e a `{687478f2}` `UEFI OS` que o firmware criou. O aviso e uma
        // linha so, e nao explica C-5 (WPC-670).
        let saida = montar_com(&dispositivo_conectado(), POS_MARCO);
        assert!(
            saida.contains(&linha("Ordem de boot", "o dispositivo vem primeiro")),
            "{saida}"
        );
        assert!(saida.contains(AVISO_DO_DISPOSITIVO_EM_PRIMEIRO), "{saida}");
        // WPC-694: o texto aprovado em 09/12/2026, e nao "o SSD": o
        // dispositivo pode ser um pendrive.
        assert!(
            saida.contains(
                "  Remova o dispositivo antes de religar: senao o computador boota nele.\n"
            ),
            "{saida}"
        );
        assert!(!saida.contains("SSD"), "{saida}");
        assert!(!saida.contains("C-5"), "{saida}");
    }

    #[test]
    fn o_dispositivo_atras_do_windows_na_ordem_nao_dispara_o_aviso() {
        // A ordem que o `efibootmgr` mediu **durante** o boot do marco:
        // `BootOrder: 0000,0001`, o Windows a frente e o dispositivo atras.
        // Bootar dali exige boot unico — e e o que prova P-18 —, entao nao ha
        // perigo a anunciar.
        //
        // As **duas** entradas do dispositivo vao para tras, e nao so a do
        // ARCA: deixar a `{687478f2}` na frente seria montar o caso facil, e o
        // teste passaria pelo motivo errado.
        let trocado = POS_MARCO.replacen(
            concat!(
                "displayorder            {f4057bd0-65a4-11f1-b0f1-aa4ed9bd2b34}\r\n",
                "                        {bootmgr}\r\n",
                "                        {687478f2-9e87-11f1-8a47-806e6f6e6963}"
            ),
            concat!(
                "displayorder            {bootmgr}\r\n",
                "                        {f4057bd0-65a4-11f1-b0f1-aa4ed9bd2b34}\r\n",
                "                        {687478f2-9e87-11f1-8a47-806e6f6e6963}"
            ),
            1,
        );
        assert_ne!(
            trocado, POS_MARCO,
            "a troca nao pegou; a captura mudou de forma"
        );

        let saida = montar_com(&dispositivo_conectado(), &trocado);
        assert!(
            saida.contains(&linha(
                "Ordem de boot",
                "ok · `Windows Boot Manager` em primeiro"
            )),
            "{saida}"
        );
        assert!(
            !pede_para_remover_o_dispositivo(&saida),
            "avisou de um perigo que nao ha:\n{saida}"
        );
    }

    #[test]
    fn a_entrada_que_o_firmware_criou_sozinho_a_frente_tambem_dispara_o_aviso() {
        // **O furo que a revisao pegou, fixado.** A primeira versao desta
        // secao procurava a entrada chamada `ARCA` na ordem; a captura desta
        // maquina tem uma **segunda** entrada para o mesmo `partition=R:`, a
        // `{687478f2}` `UEFI OS`, criada pelo firmware — e e por ela que o
        // `nvram-live-2026-08-22.txt` mostra a maquina tendo bootado.
        //
        // Com a `{687478f2}` em primeiro e a do ARCA depois do Windows, aquela
        // versao diria "o Windows vem antes" e engoliria o aviso, enquanto todo
        // reinicio com o SSD conectado continuaria bootando no dispositivo. O
        // que decide o boot e para onde a entrada aponta, e nao como se chama.
        let so_a_do_firmware = POS_MARCO.replacen(
            concat!(
                "displayorder            {f4057bd0-65a4-11f1-b0f1-aa4ed9bd2b34}\r\n",
                "                        {bootmgr}\r\n",
                "                        {687478f2-9e87-11f1-8a47-806e6f6e6963}"
            ),
            concat!(
                "displayorder            {687478f2-9e87-11f1-8a47-806e6f6e6963}\r\n",
                "                        {bootmgr}\r\n",
                "                        {f4057bd0-65a4-11f1-b0f1-aa4ed9bd2b34}"
            ),
            1,
        );
        assert_ne!(
            so_a_do_firmware, POS_MARCO,
            "a troca nao pegou; a captura mudou de forma"
        );

        let saida = montar_com(&dispositivo_conectado(), &so_a_do_firmware);
        assert!(
            saida.contains("o dispositivo vem primeiro")
                && saida.contains(AVISO_DO_DISPOSITIVO_EM_PRIMEIRO),
            "a entrada que o firmware criou esta em primeiro e o aviso nao saiu:\n{saida}"
        );
    }

    /// P-28: as tres entradas que o firmware acrescentou no religar de
    /// 24/08/2026, e que nao dizem para onde apontam. Esta captura entrou no
    /// repositorio pelo ADR-0020 e nenhum teste a lia.
    const POS_RELIGAR: &str =
        include_str!("../../recursos/capturas/bcdedit-enum-firmware-2026-08-24-pos-religar.txt");

    /// A `{6cc093dc}` `UEFI:Removable Device` posta em primeiro, e o resto da
    /// ordem como esta na captura.
    fn com_a_sem_alvo_na_frente() -> String {
        let trocada = POS_RELIGAR.replacen(
            concat!(
                "displayorder            {bootmgr}\r\n",
                "                        {f4057bd3-65a4-11f1-b0f1-aa4ed9bd2b34}\r\n",
                "                        {6cc093db-9ff9-11f1-8a4e-806e6f6e6963}\r\n",
                "                        {6cc093dc-9ff9-11f1-8a4e-806e6f6e6963}\r\n",
            ),
            concat!(
                "displayorder            {6cc093dc-9ff9-11f1-8a4e-806e6f6e6963}\r\n",
                "                        {bootmgr}\r\n",
                "                        {f4057bd3-65a4-11f1-b0f1-aa4ed9bd2b34}\r\n",
                "                        {6cc093db-9ff9-11f1-8a4e-806e6f6e6963}\r\n",
            ),
            1,
        );
        assert_ne!(
            trocada, POS_RELIGAR,
            "a troca nao pegou; a captura mudou de forma"
        );
        trocada
    }

    #[test]
    fn a_ordem_desta_maquina_com_as_tres_do_firmware_nao_ganha_aviso_nenhum() {
        // **O caso que decide se a regra de P-28 e util ou ruido.** As tres
        // `UEFI:*` estao na ordem desde o religar de 24/08, atras do Windows e
        // do dispositivo — e um aviso que sai aqui sairia em toda tela, que e
        // o mesmo que nao avisar.
        let saida = montar_com(&dispositivo_conectado(), POS_RELIGAR);

        assert!(
            saida.contains(&linha(
                "Ordem de boot",
                "ok · `Windows Boot Manager` em primeiro"
            )),
            "{saida}"
        );
        assert!(
            !pede_para_remover_o_dispositivo(&saida),
            "o aviso de P-28 saiu com as tres atras do dispositivo:\n{saida}"
        );
    }

    #[test]
    fn a_entrada_sem_alvo_a_frente_do_dispositivo_nao_engole_o_aviso() {
        // **P-28.** `UEFI:Removable Device` nao tem `device` nem `path`, e a
        // versao anterior lia a ausencia de alvo como *nao leva ao
        // dispositivo*. Quem abre a tela para saber se pode religar com o SSD
        // na mesa lia "vem antes" e entendia que estava seguro.
        //
        // Desde a WPC-670 o aviso e uma linha so: o que fazer, sem o nome da
        // entrada nem a explicacao do POST.
        let saida = montar_com(&dispositivo_conectado(), &com_a_sem_alvo_na_frente());

        assert!(
            saida.contains(&linha("Ordem de boot", "incerta")),
            "{saida}"
        );
        assert!(saida.contains(AVISO_DA_ENTRADA_SEM_ALVO), "{saida}");
        assert!(
            saida.contains(
                "  Ao religar, remova o dispositivo para ter certeza de que o Windows sobe.\n"
            ),
            "{saida}"
        );
        assert!(!saida.contains("SSD"), "{saida}");
        assert!(!saida.contains("em primeiro"), "{saida}");
        assert!(!saida.contains("P-28"), "{saida}");
    }

    #[test]
    fn sem_o_dispositivo_na_ordem_a_entrada_sem_alvo_impede_a_afirmacao() {
        // **O ramo que P-28 nao tinha nomeado, e ele e pior do que o outro:
        // aqui a tela nao engole um aviso, ela afirma.** `o dispositivo nao
        // esta nela` e uma afirmacao de seguranca, e ela nao se sustenta sobre
        // uma entrada que nao diz para onde aponta.
        //
        // O estado e o mais banal que existe: e o que o `arca prepare` deixa —
        // a entrada de firmware fora da ordem permanente — depois de um
        // religar, que e o evento que traz as tres.
        let fora_da_ordem = POS_RELIGAR.replacen(
            "                        {f4057bd3-65a4-11f1-b0f1-aa4ed9bd2b34}\r\n",
            "",
            1,
        );
        assert_ne!(
            fora_da_ordem, POS_RELIGAR,
            "a troca nao pegou; a captura mudou de forma"
        );

        let saida = montar_com(&dispositivo_conectado(), &fora_da_ordem);
        assert!(
            saida.contains(&linha("Ordem de boot", "incerta")),
            "{saida}"
        );
        assert!(
            !saida.contains("o dispositivo nao esta nela"),
            "a tela afirmou seguranca por cima de uma entrada opaca:\n{saida}"
        );
        assert!(saida.contains(AVISO_DA_ENTRADA_SEM_ALVO), "{saida}");
    }

    #[test]
    fn o_bootmgr_nao_e_uma_entrada_sem_alvo() {
        // **A distincao de que depende a regra inteira.** O `{bootmgr}` aponta
        // para `partition=\Device\HarddiskVolume1`: uma particao concreta, que
        // so nao da para conferir por letra. Chama-lo de "nao se sabe" faria o
        // aviso sair em toda tela — ele esta em primeiro desde sempre.
        let leitura = firmware::ler(POS_RELIGAR);
        let dispositivo = dispositivo_conectado();

        let julgar = |identificador: &str| {
            let entrada = leitura
                .entradas
                .iter()
                .find(|entrada| entrada.identificador.eq_ignore_ascii_case(identificador))
                .expect("a entrada esta na captura");
            alcance(entrada, &dispositivo)
        };

        assert_eq!(julgar("{bootmgr}"), Alcance::NaoLeva);
        assert_eq!(
            julgar("{6cc093dc-9ff9-11f1-8a4e-806e6f6e6963}"),
            Alcance::NaoSeSabe
        );
        assert_eq!(
            julgar("{f4057bd3-65a4-11f1-b0f1-aa4ed9bd2b34}"),
            Alcance::Leva
        );

        // E a ordem inteira, pela pergunta que a tela faz: so as tres do
        // firmware sao opacas, e nenhuma delas esta a frente do dispositivo.
        assert_eq!(
            leitura.primeira_sem_alvo(2),
            None,
            "o `{{bootmgr}}` e o dispositivo bastam para o aviso sair"
        );
        assert_eq!(
            leitura.primeira_sem_alvo(usize::MAX).as_deref(),
            Some("UEFI:CD/DVD Drive")
        );
    }

    #[test]
    fn sem_arcaboot_conectado_a_entrada_sem_alvo_nao_levanta_duvida() {
        // Nenhum reinicio boota num dispositivo que nao esta na mesa, e um
        // aviso sobre o perigo de religar com ele conectado seria sobre um
        // dispositivo que ninguem conectou.
        let sem_boot = Dispositivo {
            boot: None,
            ..dispositivo_conectado()
        };

        let saida = montar_com(&sem_boot, &com_a_sem_alvo_na_frente());
        assert!(
            !pede_para_remover_o_dispositivo(&saida),
            "avisou de um perigo que precisa do dispositivo na mesa:\n{saida}"
        );
    }

    #[test]
    fn o_bcdedit_que_nao_se_deixou_ler_nao_vira_afirmacao_de_seguranca() {
        // `firmware::ler` nunca falha: texto que ele nao entende vira leitura
        // vazia, e `ordem_permanente` vazia e **indistinguivel** de "o
        // dispositivo esta fora da ordem" — que e a resposta tranquilizadora.
        //
        // O caso dificil e o que **quase** se deixa ler: os blocos das entradas
        // saem certos, e so o do `{fwbootmgr}` falta. Ali `entrada_do_arca()`
        // responde normalmente, e so `viu_o_gerenciador` separa uma coisa da
        // outra. E o mesmo motivo pelo qual `armar` e `desarme` guardam nessa
        // flag, e esta secao nao guardava.
        let sem_gerenciador = POS_MARCO.replacen("{fwbootmgr}", "{outra-coisa}", 1);
        assert_ne!(
            sem_gerenciador, POS_MARCO,
            "a troca nao pegou; a captura mudou de forma"
        );

        let leitura = firmware::ler(&sem_gerenciador);
        assert!(
            !leitura.viu_o_gerenciador,
            "o caso construido nao e o que se queria: o gerenciador ainda foi visto"
        );
        assert!(
            leitura.entrada_do_arca().is_some(),
            "o caso construido nao e o dificil: a entrada do ARCA tambem sumiu"
        );

        let saida = montar_com(&dispositivo_conectado(), &sem_gerenciador);
        assert!(
            saida.contains(&linha("Ordem de boot", "nao deu para ler")),
            "{saida}"
        );
        assert!(
            !saida.contains("o dispositivo nao esta nela"),
            "'nao entendi a resposta' virou uma afirmacao de seguranca:\n{saida}"
        );
    }

    #[test]
    fn o_estado_do_job_tem_uma_linha_para_cada_caso() {
        assert!(com_estado(EstadoDoJob::Nenhum).contains(&linha("Ultimo job", "nenhum")));
        let sem_onde_olhar = com_estado(EstadoDoJob::SemOndeOlhar {
            motivo: "o dispositivo conectado nao tem a particao ARCABOOT".to_string(),
        });
        assert!(
            sem_onde_olhar.contains(&linha("Ultimo job", "nao da para ler")),
            "{sem_onde_olhar}"
        );
        assert!(
            sem_onde_olhar.contains("o dispositivo conectado nao tem a particao ARCABOOT"),
            "{sem_onde_olhar}"
        );
        assert!(
            com_estado(EstadoDoJob::Ilegivel {
                motivo: "o arquivo termina no meio".to_string()
            })
            .contains(&linha("Ultimo job", "ilegivel"))
        );
        assert!(
            com_estado(job_pendente(Encontrado::SemArquivo)).contains(&linha(
                "Ultimo job",
                "backup `2026-08-22_Apps` · por colher"
            ))
        );
        // A E8 acrescentou o caso colhido, e ele e o que fecha o par que a E5
        // deixou aberto: um job colhido nao e um job esperando.
        assert!(
            com_estado(EstadoDoJob::Colhido {
                estado: Estado {
                    situacao: Situacao::Colhido,
                    ..estado_gravado()
                }
            })
            .contains(&linha(
                "Ultimo job",
                "backup `2026-08-22_Apps` · ja colhido"
            ))
        );
    }

    #[test]
    fn um_job_colhido_nao_aparece_como_pendente() {
        // A contradicao que a E5 nomeou e nao fechou: depois de desarmar, o
        // status mostrava "Boot unico: nao armado" ao lado de um job pendente.
        // Colhido o job, as duas linhas passam a dizer a mesma coisa.
        let saida = com_estado(EstadoDoJob::Colhido {
            estado: Estado {
                situacao: Situacao::Colhido,
                ..estado_gravado()
            },
        });

        assert!(saida.contains("ja colhido"), "{saida}");
        assert!(!saida.contains("por colher"), "{saida}");
        assert!(
            !saida.contains("Desfecho"),
            "o status foi procurar desfecho de um job ja colhido:\n{saida}"
        );
        assert!(
            !saida.contains("arca resultado"),
            "mandou colher um job ja colhido:\n{saida}"
        );
    }

    #[test]
    fn o_status_nao_procura_desfecho_de_um_job_ja_colhido() {
        // Ir olhar de novo reabriria uma pergunta que o `arca resultado`
        // fechou — e um `arca-fim.txt` truncado pela operacao seguinte
        // apareceria aqui como "o boot nao aconteceu" para um job que
        // aconteceu.
        let estado = Estado {
            situacao: Situacao::Colhido,
            ..estado_gravado()
        };
        let arquivos = ArquivosEmMemoria::novo()
            .com(ESTADO, &estado.como_json().unwrap())
            .com(
                r"E:\ARCA-LOGS\backup-2026-08-22_Apps\arca-fim.txt",
                "lixo que nao e desfecho",
            );

        let dispositivo =
            crate::dispositivo::encontrar(&crate::duplos::DiscosDeMentira::com_dispositivo())
                .unwrap();

        let colhido = ler_o_job(&arquivos, &dispositivo, std::path::Path::new(r"E:\"));

        assert!(matches!(colhido, EstadoDoJob::Colhido { .. }));
        assert!(
            !arquivos.foi_consultado(r"E:\ARCA-LOGS\backup-2026-08-22_Apps\arca-fim.txt"),
            "foi procurar o desfecho de um job que ja tinha sido colhido"
        );
    }

    // ─────────────────────── o job pendente da E5 ───────────────────────

    #[test]
    fn um_job_de_verificacao_aparece_pelo_nome_da_imagem() {
        // A verificacao armada (E11) nao nomeia disco: o `ocs-chkimg` opera
        // sobre a imagem. Desde a WPC-670 a tela nao tem linha de disco, e o
        // job aparece pelo que ele e.
        let saida = com_estado(EstadoDoJob::Pendente {
            estado: crate::estado::Estado {
                comando: crate::receita::Operacao::Verificacao,
                disco: None,
                ..estado_gravado()
            },
            desfecho: Encontrado::SemArquivo,
        });

        assert!(
            saida.contains(&linha(
                "Ultimo job",
                "verificacao `2026-08-22_Apps` · por colher"
            )),
            "{saida}"
        );
        assert!(!saida.contains("Disco alvo"), "{saida}");
    }

    #[test]
    fn um_job_de_sondagem_aparece_sem_nome_de_imagem() {
        // A sondagem nao opera sobre imagem nenhuma, e o job aparece sem par
        // de crases vazio no lugar do nome.
        let saida = com_estado(EstadoDoJob::Pendente {
            estado: crate::estado::Estado {
                comando: crate::receita::Operacao::Sondagem,
                nome: None,
                disco: None,
                ..estado_gravado()
            },
            desfecho: Encontrado::SemArquivo,
        });

        assert!(saida.contains("sondagem · por colher"), "{saida}");
        assert!(!saida.contains("sondagem `` "), "{saida}");
        assert!(!saida.contains("lê a imagem"), "{saida}");
    }

    #[test]
    fn o_job_pendente_diz_o_que_e_e_manda_colher() {
        // O que a pessoa precisa saber de um job por colher: qual e, o que se
        // achou no lugar do desfecho, e o comando que o colhe. O selo, o disco,
        // o momento e a pasta sairam da tela na WPC-670.
        let saida = com_estado(job_pendente(Encontrado::SemArquivo));

        assert!(
            saida.contains(&linha(
                "Ultimo job",
                "backup `2026-08-22_Apps` · por colher"
            )),
            "{saida}"
        );
        assert!(saida.contains("Rode: arca resultado"), "{saida}");
        for fora in [DO_JOB, "Selo", "Disco alvo", "Pasta do desfecho"] {
            assert!(!saida.contains(fora), "sobrou `{fora}`:\n{saida}");
        }
    }

    #[test]
    fn o_momento_do_armar_nao_aparece_na_tela() {
        // S-6 na tela. Quem lê uma data ao lado de um job pendente vai
        // compara-la com a data de uma imagem, e o deslocamento de 3 h do
        // Clonezilla (P-7) faria a conta dar errado. Ate a WPC-670 a linha
        // saia com "informativo, nunca comparado"; agora nao sai.
        let saida = com_estado(job_pendente(Encontrado::SemArquivo));
        assert!(!saida.contains("Armado em"), "{saida}");
        assert!(!saida.contains("2026-08-22T18:14:03"), "{saida}");
    }

    #[test]
    fn o_selo_divergente_aparece_como_job_fantasma_na_tela() {
        // O criterio de aceite da etapa, pelo comando que o expoe: a linha do
        // desfecho e o que o julgamento diz.
        let desfecho = Encontrado::Arquivo(crate::desfecho::Julgamento::JobFantasma {
            encontrado: Selo::novo(DE_OUTRO).unwrap(),
        });
        let esperado = linha("Desfecho", &desfecho.to_string());

        let saida = com_estado(job_pendente(desfecho));
        assert!(saida.contains(&esperado), "{saida}");
    }

    #[test]
    fn o_estado_ilegivel_manda_desarmar_em_vez_de_dizer_que_nao_ha_job() {
        // "Nao entendi o arquivo" nao pode virar "nao ha nada esperando": o
        // dispositivo pode estar armado e ninguem saber com o que.
        let saida = com_estado(EstadoDoJob::Ilegivel {
            motivo: "o arquivo termina no meio".to_string(),
        });

        assert!(saida.contains("pode estar armado"), "{saida}");
        assert!(saida.contains("Rode: arca desarmar"), "{saida}");
        assert!(!saida.contains(&linha("Ultimo job", "nenhum")), "{saida}");
    }

    #[test]
    fn boot_unico_limpo_ao_lado_de_job_pendente_nao_e_contradicao() {
        // O que se ve depois de um `arca desarmar`: o dispositivo esta inerte
        // e o job continua registrado por colher, porque desarmar nao toca no
        // `estado.json` (C-1). As duas linhas aparecem, e cada uma diz o que e.
        let saida = com_estado(job_pendente(Encontrado::SemArquivo));

        assert!(
            saida.contains(&linha("Boot unico", "nao armado")),
            "{saida}"
        );
        assert!(saida.contains("backup `2026-08-22_Apps`"), "{saida}");
    }

    // ──────────────────── o comando inteiro, lendo o disco ────────────────────

    #[test]
    fn o_comando_lê_o_conteudo_do_estado_e_julga_o_desfecho() {
        // A E4 so perguntava se o arquivo existia. A E5 lê o que ele diz e
        // procura o desfecho no caminho que a **propria receita** escreveria.
        let arquivos = ArquivosEmMemoria::novo()
            .com(r"E:\2026-08-21_WindowsCompleto\MD5SUMS", "abc")
            .com(ESTADO, &estado_gravado().como_json().unwrap())
            .com(
                r"E:\ARCA-LOGS\backup-2026-08-22_Apps\arca-fim.txt",
                &format!("ARCA_SELO={DE_OUTRO}\nARCA_BACKUP=OK\nARCA_FIM\n"),
            );

        let dispositivo = dispositivo_conectado();
        let job = ler_o_job(&arquivos, &dispositivo, std::path::Path::new(r"E:\"));

        match job {
            EstadoDoJob::Pendente { estado, desfecho } => {
                assert_eq!(estado.selo.como_texto(), DO_JOB);
                assert_eq!(
                    desfecho,
                    Encontrado::Arquivo(crate::desfecho::Julgamento::JobFantasma {
                        encontrado: Selo::novo(DE_OUTRO).unwrap()
                    })
                );
            }
            outro => panic!("esperava job pendente, veio {outro:?}"),
        }
    }

    #[test]
    fn o_status_mostra_a_recusa_por_outro_computador_sem_colher() {
        // WPC-675: o mesmo desfecho que o `arca resultado` vai dizer, com os
        // dois nomes, e o job continua armado — o status so lê.
        let arquivos = ArquivosEmMemoria::novo()
            .com(r"E:\2026-08-21_WindowsCompleto\MD5SUMS", "abc")
            .com(ESTADO, &estado_gravado().como_json().unwrap())
            .com(crate::duplos::NOME_DO_WPC_NO_DISPOSITIVO, "WPC\n")
            .com(
                format!(
                    r"E:\ARCA-LOGS\sondagem-{}\computador.txt",
                    crate::duplos::PLACA_DO_NOTE
                ),
                "CARR\n",
            )
            .com(
                r"E:\ARCA-LOGS\backup-2026-08-22_Apps\arca-fim.txt",
                &format!("ARCA_SELO={DO_JOB}\nARCA_COMPUTADOR=OUTRO\nARCA_FIM\n"),
            )
            .com(
                r"E:\ARCA-LOGS\backup-2026-08-22_Apps\arca-placa.txt",
                &format!("{}\n", crate::duplos::PLACA_DO_NOTE.to_ascii_lowercase()),
            );

        let dispositivo = dispositivo_conectado();
        match ler_o_job(&arquivos, &dispositivo, std::path::Path::new(r"E:\")) {
            EstadoDoJob::Pendente { desfecho, .. } => assert_eq!(
                desfecho.to_string(),
                "recusada · o dispositivo deu boot em CARR, e este job foi armado em WPC"
            ),
            outro => panic!("esperava job pendente, veio {outro:?}"),
        }
        assert!(
            arquivos
                .conteudo_de(ESTADO)
                .unwrap()
                .contains("\"situacao\": \"armado\""),
            "o status colheu o job"
        );
    }

    #[test]
    fn sem_arca_fim_no_lugar_do_desfecho_o_comando_diz_que_o_clonezilla_nao_rodou() {
        // C-12: ausencia de desfecho e falha, nunca silencio.
        let arquivos = ArquivosEmMemoria::novo()
            .com(r"E:\2026-08-21_WindowsCompleto\MD5SUMS", "abc")
            .com(ESTADO, &estado_gravado().como_json().unwrap());

        let dispositivo = dispositivo_conectado();
        match ler_o_job(&arquivos, &dispositivo, std::path::Path::new(r"E:\")) {
            EstadoDoJob::Pendente { desfecho, .. } => {
                assert_eq!(desfecho, Encontrado::SemArquivo);
                assert!(desfecho.to_string().contains("o Clonezilla nao rodou"));
            }
            outro => panic!("esperava job pendente, veio {outro:?}"),
        }
    }

    #[test]
    fn o_estado_truncado_no_disco_chega_como_ilegivel_e_nao_como_ausencia() {
        let arquivos = ArquivosEmMemoria::novo()
            .com(r"E:\2026-08-21_WindowsCompleto\MD5SUMS", "abc")
            .com(ESTADO, "{\n  \"selo\": \"a3f1c9e0");

        let dispositivo = dispositivo_conectado();
        assert!(matches!(
            ler_o_job(&arquivos, &dispositivo, std::path::Path::new(r"E:\")),
            EstadoDoJob::Ilegivel { .. }
        ));
    }

    #[test]
    fn sem_estado_json_nao_ha_job_e_nada_e_procurado() {
        let arquivos = ArquivosEmMemoria::novo();
        let dispositivo = dispositivo_conectado();

        assert_eq!(
            ler_o_job(&arquivos, &dispositivo, std::path::Path::new(r"E:\")),
            EstadoDoJob::Nenhum
        );
    }

    // ───── "nao consegui olhar" nunca vira "nao ha nada" (ADR-0005) ─────

    #[test]
    fn o_estado_que_nao_se_deixa_lê_nao_vira_ausencia_de_job() {
        // A revisao desta etapa achou isto: a versao anterior perguntava
        // `arquivos.existe()` antes de lê, e `Path::exists` transforma
        // **qualquer** falha de I/O em `false`. Um `estado.json` presente num
        // volume com problema de leitura sairia como "Estado no ARCABOOT:
        // nenhum", e alguem reiniciaria achando que nao ha nada esperando.
        //
        // A defesa que eu tinha escrito estava construida sobre a funcao que
        // ja confundia os dois casos — o padrao de sempre: peca nova encaixada
        // em peca antiga que ninguem releu.
        let arquivos = ArquivosQueRecusam::com(
            ESTADO,
            std::io::ErrorKind::PermissionDenied,
            "acesso negado",
        );
        let dispositivo = dispositivo_conectado();

        match ler_o_job(&arquivos, &dispositivo, std::path::Path::new(r"E:\")) {
            EstadoDoJob::Ilegivel { motivo } => assert!(motivo.contains("acesso negado")),
            outro => panic!("um estado ilegivel virou {outro:?}"),
        }
    }

    #[test]
    fn o_desfecho_que_nao_se_deixa_lê_nao_vira_boot_que_nao_aconteceu() {
        // Mesmo mecanismo, do outro lado: um `arca-fim.txt` presente e
        // ilegivel saindo como "o boot nao aconteceu" faria alguem concluir
        // que o backup nunca rodou — quando ele pode ter terminado bem.
        let desfecho_em = r"E:\ARCA-LOGS\backup-2026-08-22_Apps\arca-fim.txt";
        let arquivos = ArquivosQueRecusam::com(
            desfecho_em,
            std::io::ErrorKind::PermissionDenied,
            "acesso negado",
        )
        .com_arquivo(ESTADO, &estado_gravado().como_json().unwrap());

        let dispositivo = dispositivo_conectado();
        match ler_o_job(&arquivos, &dispositivo, std::path::Path::new(r"E:\")) {
            EstadoDoJob::Pendente { desfecho, .. } => {
                assert!(
                    matches!(desfecho, Encontrado::NaoDeuParaLer { .. }),
                    "um desfecho ilegivel virou {desfecho:?}"
                );
            }
            outro => panic!("esperava job pendente, veio {outro:?}"),
        }
    }

    #[test]
    fn arcaboot_sem_letra_nao_e_relatado_como_arcaboot_ausente() {
        // Terceiro achado da revisao. `caminho_do_estado` falha por **dois**
        // motivos, e o codigo dizia que so havia um. Com o `ARCABOOT` na mesa
        // e sem letra, "sem ARCABOOT" mandaria alguem procurar um dispositivo
        // que ja esta conectado.
        let dispositivo = Dispositivo {
            boot: Some(Volume {
                letra: None,
                ..volume(dispositivo::ARCABOOT, 'R', 1_700_000_000, 1_070_000_000)
            }),
            ..dispositivo_conectado()
        };

        match ler_o_job(
            &ArquivosEmMemoria::novo(),
            &dispositivo,
            std::path::Path::new(r"E:\"),
        ) {
            EstadoDoJob::SemOndeOlhar { motivo } => {
                assert!(
                    motivo.contains("letra"),
                    "o motivo nao diz que o problema e a letra: {motivo}"
                );
                assert!(
                    !motivo.contains("nao tem a particao"),
                    "a particao esta la; o motivo mente: {motivo}"
                );
            }
            outro => panic!("esperava sem onde olhar, veio {outro:?}"),
        }
    }

    #[test]
    fn sem_arcaboot_o_status_diz_o_que_isso_impede() {
        // `arca list` funciona sem `ARCABOOT`, porque imagem mora no
        // `ARCAVAULT`. Armar, nao: a receita e o estado moram no `ARCABOOT`.
        let dispositivo = Dispositivo {
            boot: None,
            ..dispositivo_conectado()
        };

        let saida = montar_com(&dispositivo, PT);
        assert!(
            saida.contains("ausente · sem ele nao da para armar"),
            "{saida}"
        );
        assert!(
            saida.contains("nao da para conferir sem o ARCABOOT"),
            "{saida}"
        );
    }

    #[test]
    fn midia_removivel_nao_muda_nada_no_status() {
        // Ate 09/12/2026 (WPC-693) este teste se chamava
        // `midia_removivel_leva_o_aviso_de_c6`, e a tela ganhava a linha
        // "Midia removivel: este dispositivo so boota pelo menu do F12." A
        // linha afirmava o que ninguem mediu, e mandava para um modo de uso
        // que ficou fora do mapa. Ela saiu, e nenhuma entrou no lugar: o bloco
        // e o do dispositivo desta mesa, comparado com o literal.
        let removivel = Dispositivo {
            boot: Some(Volume {
                sistema_de_arquivos: "FAT32".to_string(),
                tipo_de_midia: crate::portas::TipoDeMidia::Removivel,
                ..volume(dispositivo::ARCABOOT, 'R', 1_700_000_000, 1_070_000_000)
            }),
            ..dispositivo_conectado()
        };

        assert_eq!(
            secao_do_dispositivo(&removivel),
            "Dispositivo ARCA\n  \
             ARCAVAULT ....................... E: · NTFS · 236,6 GB\n  \
             ARCABOOT ........................ R: · FAT32 · 1,6 GB\n"
        );

        let saida = montar_com(&removivel, PT);
        assert_eq!(saida, montar_com(&dispositivo_conectado(), PT));
        assert!(!saida.contains("removivel"), "{saida}");
        assert!(!saida.contains("F12"), "{saida}");
    }

    #[test]
    fn o_status_mostra_o_nome_do_arcaboot() {
        // C-16: o nome aparece como o Explorer o mostra — o rotulo inteiro, e
        // na caixa em que o Windows o devolve.
        for nome in ["ARCA-CASA", "arca-Casa"] {
            let nomeado = Dispositivo {
                boot: Some(Volume {
                    sistema_de_arquivos: "FAT32".to_string(),
                    ..volume(nome, 'R', 1_700_000_000, 1_070_000_000)
                }),
                ..dispositivo_conectado()
            };

            let saida = montar_com(&nomeado, PT);
            assert!(
                saida.contains(&linha(nome, "R: · FAT32 · 1,6 GB")),
                "faltou `{nome}`:\n{saida}"
            );
            assert!(
                !saida.contains(&linha(dispositivo::ARCABOOT, "R: · FAT32 · 1,6 GB")),
                "o nome nao substituiu `ARCABOOT`:\n{saida}"
            );
        }
    }

    #[test]
    fn sem_nome_o_bloco_do_dispositivo_sai_como_antes() {
        // C-16 (28/09/2026) so muda a segunda linha quando o `ARCABOOT` tem
        // nome. Sem nome — em qualquer caixa — o bloco e o de antes, e a
        // comparacao e com o literal, e nao com `linha()` remontando o texto.
        const ANTES: &str = "Dispositivo ARCA\n  \
            ARCAVAULT ....................... E: · NTFS · 236,6 GB\n  \
            ARCABOOT ........................ R: · FAT32 · 1,6 GB\n";

        assert_eq!(secao_do_dispositivo(&dispositivo_conectado()), ANTES);

        let em_minuscula = Dispositivo {
            boot: Some(Volume {
                sistema_de_arquivos: "FAT32".to_string(),
                ..volume("arcaboot", 'R', 1_700_000_000, 1_070_000_000)
            }),
            ..dispositivo_conectado()
        };
        assert_eq!(secao_do_dispositivo(&em_minuscula), ANTES);
    }

    #[test]
    fn o_dispositivo_normal_nao_leva_aviso_nenhum() {
        let saida = montar_com(&dispositivo_conectado(), PT);
        assert!(!pede_para_remover_o_dispositivo(&saida), "{saida}");
    }

    #[test]
    fn a_listagem_de_imagens_e_a_mesma_do_arca_list() {
        let dispositivo = dispositivo_conectado();
        let pastas = uma_imagem();

        assert!(montar_com(&dispositivo, PT).contains(&list::montar(
            &pastas,
            dispositivo.vault.livre_bytes,
            list::Descricoes::Omitir
        )));
    }
}
