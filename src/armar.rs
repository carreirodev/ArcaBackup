//! Armar: gravar o estado, pôr a receita no `grub.cfg` e marcar o boot unico
//! (C-3, C-4, C-5, C-6, C-11). **E o ponto sem volta.**
//!
//! O inverso de [`crate::desarme`], e escrito depois dele de proposito: a
//! primeira regra do plano e que so se arma o que ja se sabe desarmar.
//!
//! # A ordem das tres gravacoes, e por que e esta
//!
//! Sao tres escritas — `estado.json`, `grub.cfg`, `bootsequence` — e qualquer
//! uma pode falhar com as anteriores ja feitas. As seis ordens possiveis
//! deixam estados diferentes, e so uma delas nao tem estado ruim:
//!
//! 1. **`estado.json` primeiro.** E o unico lugar onde fica escrito **qual**
//!    job foi armado — o selo, o nome, o disco. Falhando aqui, nada foi
//!    armado. A ordem inversa e que e cara: uma receita armada sem estado
//!    gravado faria o computador reiniciar, rodar o backup e escrever um
//!    `arca-fim.txt` com um selo que **ninguem anotou**, e a colheita da E8
//!    nao teria com o que casar. O desfecho existiria e seria inalcancavel.
//!
//! 2. **`grub.cfg` depois.** Feito isto, o dispositivo esta armado no sentido
//!    que importa a quem bootar nele por F12 — e so nesse. O computador continua
//!    bootando no Windows, porque nada no firmware mudou ainda.
//!
//! 3. **`bootsequence` por ultimo.** E a unica das tres que muda o que
//!    acontece no proximo reinicio **sem ninguem pedir**. Deixa-la para o fim
//!    e o que garante que o reinicio so vira automatico depois de tudo de que
//!    ele depende ja estar em disco.
//!
//! Os dois estados intermediarios sao nomeaveis e reversiveis:
//!
//! - estado gravado, `grub.cfg` inerte: `arca status` mostra job pendente com
//!   boot unico nao armado, o dispositivo esta inerte e nada roda. O proximo
//!   `arca backup` sobrescreve o estado.
//! - estado e `grub.cfg` armados, sem marca: o computador reinicia no Windows e
//!   o dispositivo fica com uma receita esperando quem bootar nele por F12.
//!   E o mesmo estado que o [`crate::desarme`] nomeia na direcao inversa, e
//!   `arca desarmar` o resolve.
//!
//! O que **nao** existe em nenhuma ordem intermediaria e a marca de boot
//! unico apontando para um `grub.cfg` que ainda nao tem receita — que seria
//! um reinicio para o menu do Clonezilla, sem aviso.
//!
//! # O reinicio nao mora aqui, e isso importa
//!
//! Esta funcao arma e **confere**; quem reinicia e o comando, depois de
//! receber um [`Armado`] em maos. Um ARCA que reiniciasse antes da releitura
//! de C-3 dispararia o reinicio sem saber se armou — e o `bcdedit` ja
//! respondeu "êxito" sem ter gravado nada, em 25/08/2026.
//!
//! # C-3 aparece tres vezes, e nao por zelo
//!
//! Cada escrita no `bcdedit` e seguida de um `/enum` que a confirma: a
//! migracao da descricao (C-4), o alvo da entrada (C-6) e a marca de boot
//! unico. O sucesso do `bcdedit` nunca e prova em nenhuma das tres.

use crate::computador::NumeroDaPlaca;
use crate::dispositivo::Dispositivo;
use crate::erro::{Erro, EscritaNoFirmware, Resultado};
use crate::estado::{self, Estado, MomentoDoArmar};
use crate::firmware::{self, Alvo, EntradaDeFirmware, Procedencia};
use crate::grub;
use crate::menuentry;
use crate::portas::{Arquivos, Entropia, Firmware, Relogio};
use crate::receita::{Operacao, OperacaoPedida, Pedido, Receita, Selo};
use std::path::PathBuf;

/// O objeto do `bcdedit` que guarda a ordem permanente e a marca de boot unico.
const FWBOOTMGR: &str = "{fwbootmgr}";

/// O elemento que carrega o boot unico.
const BOOTSEQUENCE: &str = "bootsequence";

/// O alvo do `/enum` que traz as entradas de boot do firmware.
const FIRMWARE: &str = "firmware";

/// O que aconteceu com a entrada de firmware (C-4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Entrada {
    /// Ja se chamava `ARCA`. Nada a migrar.
    JaEraDoArca,

    /// Chamava-se `Clonezilla` e foi **renomeada**, nunca duplicada. O parser
    /// da E2 distingue as duas por [`Procedencia`], e criar outra ao lado
    /// deixaria o computador com duas formas de bootar no Clonezilla — uma delas
    /// sem ninguem olhando.
    MigradaDaLegada { de: String },
}

/// O que armar fez, para a tela e para o registro.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Armado {
    pub caminho_do_estado: PathBuf,
    pub caminho_do_grub: PathBuf,

    /// O selo deste job. E ele que a colheita da E8 vai cobrar do
    /// `arca-fim.txt`.
    pub selo: Selo,

    pub entrada: Entrada,

    /// O identificador da entrada de firmware para onde o boot unico aponta.
    pub identificador: String,

    /// Para onde a entrada aponta, **relido** depois de escrever (C-3, C-6).
    pub alvo: Alvo,

    /// Onde o desfecho deste job vai aparecer, do lado Windows.
    pub caminho_do_desfecho: PathBuf,

    /// A pasta do log, como a receita a nomeia dos dois lados do reinicio.
    pub pasta_do_desfecho: String,
}

/// O pedido de armar, ja com tudo julgado pelo pre-voo.
pub struct Pedir<'a> {
    pub dispositivo: &'a Dispositivo,

    /// A operacao, com a imagem e o disco que ela nomeia. Atravessa ate a
    /// receita e o `estado.json` sem que nada aqui a confira: desde a WPC-656
    /// nao ha o que conferir.
    pub operacao: OperacaoPedida,

    /// O numero da placa do computador que arma.
    ///
    /// Vai para o `estado.json`, que diz de quem e o job (WPC-668), e para a
    /// receita, que desde a WPC-675 se recusa a rodar noutro computador (S-7).
    /// Na sondagem ele da nome tambem a pasta do desfecho (WPC-663). Um campo
    /// so, em vez de dois que pudessem discordar sobre quem armou.
    pub computador: &'a NumeroDaPlaca,
}

/// Arma o dispositivo e confere que armou.
///
/// Nao desarma antes: quem chama ja desarmou como primeiro passo (C-1), e um
/// desarmar aqui seria o segundo. O `grub::armar` recusa um `grub.cfg` que ja
/// tenha bloco do ARCA, que e a rede embaixo dessa suposicao.
pub fn executar(
    arquivos: &dyn Arquivos,
    ferramenta: &dyn Firmware,
    entropia: &dyn Entropia,
    relogio: &dyn Relogio,
    pedido: &Pedir,
) -> Resultado<Armado> {
    let caminho_do_grub = pedido.dispositivo.caminho_do_grub()?;
    let caminho_do_estado = pedido.dispositivo.caminho_do_estado()?;
    let raiz_do_vault = pedido.dispositivo.raiz_do_vault()?;

    // O `ARCABOOT` tem letra — `caminho_do_grub` acabou de exigi-la —, e e
    // para ela que a entrada de firmware tem de apontar.
    let letra_do_boot = pedido.dispositivo.letra_do_boot()?;

    // Em maiuscula, e nao por estetica: [`Alvo::ler`] normaliza para maiuscula
    // o que vem do `bcdedit`, e a comparacao de [`EntradaDeFirmware::aponta_para`]
    // e por igualdade de `Alvo`. Um `r` minusculo vindo da enumeracao de
    // volumes nunca casaria com o `R` relido, e o ARCA diria que o `bcdedit`
    // recusou o alvo em silencio quando ele o aceitou. As duas pontas sao
    // maiusculas hoje — a enumeracao monta as letras de `b'A'` —, e e
    // exatamente por isso que depender disso sem dizer seria caro de descobrir.
    let alvo_desejado = Alvo::ParticaoComLetra(letra_do_boot.to_ascii_uppercase());

    // Antes de qualquer escrita: sem privilegio, o `bcdedit` recusa aqui e
    // nada foi tocado. E e daqui que sai a ordem permanente que C-5 protege.
    //
    // Ela e lida **antes das tres escritas no firmware**, e nao so antes da
    // ultima. As duas primeiras — a descricao de C-4 e o `device` de C-6 —
    // nao deveriam mexer na ordem permanente, e "nao deveria" e exatamente o que
    // C-3 manda desconfiar: a comparacao do fim pega qualquer uma das tres que
    // tenha mexido.
    let gerenciador_antes = firmware::enumerar(ferramenta, FWBOOTMGR)?;
    if !gerenciador_antes.viu_o_gerenciador {
        return Err(Erro::FirmwareIlegivel { alvo: FWBOOTMGR });
    }

    // C-4 e C-6, nesta ordem, antes das tres gravacoes. Nenhuma das duas arma
    // coisa alguma — renomear uma descricao e acertar para onde uma entrada
    // aponta nao mudam o que o computador faz no proximo reinicio —, e falhar
    // aqui deixa o dispositivo como estava.
    let (identificador, entrada) = migrar_a_entrada(ferramenta)?;
    let alvo = apontar_para_o_arcaboot(ferramenta, &identificador, &alvo_desejado)?;

    // A receita e montada com o selo dentro, e ja sai validada por C-2.
    let selo = estado::gerar_selo(entropia)?;
    let receita = Receita::montar(&Pedido {
        operacao: pedido.operacao.clone(),
        computador: pedido.computador.clone(),
        selo: selo.clone(),
    })
    .map_err(Erro::ReceitaRecusada)?;

    // O bloco deriva do `grub.cfg` que esta no dispositivo, e nao de uma copia
    // guardada: e ali que mora a configuracao daquele hardware.
    let inerte = arquivos.ler_texto(&caminho_do_grub)?;
    let bloco =
        menuentry::derivar(&inerte, receita.parametros()).map_err(Erro::MenuentryRecusado)?;
    let armado = grub::armar(&inerte, &bloco).map_err(Erro::GrubRecusado)?;

    // ---- as tres gravacoes, na ordem que o cabecalho deste modulo explica ----

    // 1. Quem e este job.
    let estado_do_job = Estado {
        selo: selo.clone(),
        operacao: pedido.operacao.clone(),
        computador: pedido.computador.clone(),
        armado_em: MomentoDoArmar::agora(relogio),
        situacao: estado::Situacao::Armado,
    };
    estado::gravar(arquivos, &caminho_do_estado, &estado_do_job)?;

    // 2. O que o computador executa se bootar no dispositivo.
    arquivos.escrever_atomico(&caminho_do_grub, &armado)?;

    // 3. O que faz o computador bootar no dispositivo sozinho.
    marcar_o_boot_unico(ferramenta, &identificador, &gerenciador_antes)?;

    Ok(Armado {
        caminho_do_estado,
        caminho_do_grub,
        selo,
        entrada,
        identificador,
        alvo,
        caminho_do_desfecho: estado::caminho_do_desfecho(&raiz_do_vault, receita.pasta_do_log()),
        pasta_do_desfecho: receita.pasta_do_log().to_string(),
    })
}

/// O que vai aparecer na tela depois do reinício, e por quanto tempo.
///
/// # Isto nasceu de uma operação que foi desligada no meio
///
/// Em 23/08/2026, na E11, uma verificação armada foi disparada e **não
/// aconteceu**: o computador reiniciou, o menu do Clonezilla apareceu, e quem
/// estava na frente da tela viu que não era o Windows e desligou. Não havia
/// defeito nenhum — era o funcionamento normal, e a tela do ARCA não dizia
/// isso.
///
/// O `grub.cfg` deste dispositivo tem `set timeout="30"`. O `set default`
/// escolhe **qual** entrada boota sozinha; ele **não** tira a espera. Então
/// todo boot armado passa por:
///
/// 1. o menu do Clonezilla, com onze entradas, **parado por trinta segundos**;
/// 2. o live system carregando para a memória — `toram` copia centenas de
///    megabytes, e isso não é instantâneo;
/// 3. só então a receita roda, e o primeiro passo dela é o `mkdir -p` que cria
///    a pasta do desfecho.
///
/// Antes do passo 3 **não há nada a colher**: o `arca-fim.txt` nem existe.
/// Desligar nessa janela deixa o job pendente sem desfecho, que é o caso do
/// §5.5 que C-12 atende — e o rastro de "desliguei durante o menu" é
/// **idêntico** ao de "o Clonezilla descartou a receita". Foi preciso ir ao
/// dispositivo procurar a pasta do log para separar os dois.
///
/// O aviso é comum a **todo** comando que arma, e por isso mora aqui: o que se
/// vê na tela do outro lado do reinício é o mesmo em todos, e uma cópia por
/// comando divergiria.
///
/// # Uma linha, desde a WPC-670
///
/// WPC-670, 08/12/2026: a tela diz só o que aconteceu e o que fazer; o porquê
/// mora aqui. Até então eram dez linhas: as três fases numeradas e o rastro
/// que o desligamento deixa (C-12). O que protege o job cabe numa linha — o
/// menu espera, é normal, e não se desliga —, e o número continua sendo o do
/// `set timeout`, que o teste ao lado confere contra o `grub.cfg`.
pub fn montar_o_que_vem_pela_frente() -> &'static str {
    // O que acontece ao terminar saiu daqui na WPC-671: deixou de ser igual
    // nos quatro, e mora em [`montar_o_fim`].
    concat!(
        "\nO computador vai reiniciar agora.\n",
        "O menu do Clonezilla espera 30 segundos e depois carrega: NAO DESLIGUE.\n",
    )
}

/// O aviso de C-9: o que acontece quando a operacao termina, e o que fazer.
///
/// # Dois textos, e quem escolhe e a receita
///
/// Ate a WPC-671 toda receita desligava, e o aviso era um so: remover o SSD
/// antes de religar. Desde 08/12/2026 a sondagem, a verificacao e a
/// restauracao reiniciam, e ninguem tem como tirar o dispositivo antes de um
/// reinicio que o computador faz sozinho. O que se escolhe aqui e
/// [`Operacao::reinicia_ao_terminar`], a mesma pergunta que a receita faz: a
/// tela e a receita nao tem como discordar.
///
/// O texto de quem reinicia diz o que fazer se o firmware bootar o
/// dispositivo em vez do Windows — o que aconteceu uma vez, em 22/08/2026,
/// sem causa achada (§5.2). A trava 1 de S-7 recusa, e a recusa desliga: e
/// dali que a pessoa sai removendo o dispositivo, como antes.
///
/// WPC-670, 08/12/2026: a tela diz só o que aconteceu e o que fazer; o porquê
/// mora aqui. "Desliga sem refazer nada" é a trava 1 de S-7 dita do lado de
/// quem olha — a receita vê o `arca-fim.txt` deste selo e não roda de novo —,
/// e a tela não explica como ela sabe. A primeira linha diz "reinicia", e não
/// "volta ao Windows": uma entrada sem alvo à frente da ordem permanente decide
/// no POST para onde o reinício vai (P-28, ADR-0021), e a tela não promete o
/// que o ARCA não tem como mostrar — a segunda linha é o caminho quando não vai.
///
/// WPC-694, 09/12/2026: "o SSD" virou "o dispositivo", porque um pendrive
/// preparado tambem e um, e com ele na mao a palavra estava errada. A palavra
/// tem oito letras a mais, e duas linhas deixaram de caber em 80 colunas: a do
/// backup perdeu o "sozinho", que o "AO TERMINAR" ja dizia, e a segunda linha
/// de quem reinicia, o caminho de quando o reinicio nao vai ao Windows, virou
/// duas. As redacoes foram aprovadas pelo usuario palavra por palavra, na
/// WPC-692.
///
/// [`Operacao::reinicia_ao_terminar`]: crate::receita::Operacao::reinicia_ao_terminar
pub fn montar_o_fim(operacao: Operacao) -> &'static str {
    if operacao.reinicia_ao_terminar() {
        concat!(
            "\nAO TERMINAR, o computador reinicia sozinho. No Windows, rode: arca resultado\n",
            "Se o Clonezilla voltar, ele desliga sem refazer nada.\n",
            "Nesse caso, remova o dispositivo e religue.\n",
        )
    } else {
        "\nAO TERMINAR, o computador desliga: remova o dispositivo antes de religar.\n"
    }
}

/// O que o armar fez com a entrada `ARCA`, na forma que o `arca.log` guarda.
///
/// Todo comando que arma escreve a mesma frase, e por isso ela mora aqui. Até 10/12/2026 (WPC-656) só o `arca backup` a escrevia, e na sondagem
/// de 09/12/2026 (WPC-690) a entrada do HD da manhã foi reapontada para o
/// pendrive sem que o `arca.log` registrasse nada: quem mostrava era o
/// `bcdedit`. Quem lê o log procurando `ja era do ARCA` ou `migrada de` conta
/// com este texto, e mudá-lo quebra essa busca.
pub fn montar_a_entrada_para_o_registro(armado: &Armado) -> String {
    let que_fez = match &armado.entrada {
        Entrada::JaEraDoArca => "ja era do ARCA".to_string(),
        Entrada::MigradaDaLegada { de } => format!("migrada de `{de}`"),
    };
    format!("entrada {} ({que_fez})", armado.identificador)
}

/// As três linhas que contam o que armar fez, para a tela.
///
/// # Elas moram aqui, e não em cada comando
///
/// São a **releitura de C-3 impressa**: cada uma é algo que o ARCA mandou fazer
/// e conferiu perguntando de novo, porque o sucesso do `bcdedit` nunca é prova.
/// Todo comando que arma mostra as mesmas três, e é isso que justifica
/// elas serem uma função só: cópias divergiriam na primeira mudança, e uma
/// delas passaria a dizer sobre a releitura algo que não é verdade.
///
/// O que **não** vem daqui é o que vem depois — o aviso de C-9 e o reinício.
/// Ali os comandos são diferentes de propósito: um perde um backup, o outro
/// apaga um disco. Ver
/// [`crate::comandos::backup::montar_o_armado`] e
/// [`crate::comandos::restore::montar_o_armado`].
///
/// # Três `ok`, desde a WPC-670
///
/// WPC-670, 08/12/2026: a tela diz só o que aconteceu e o que fazer; o porquê
/// mora aqui. Até então eram cinco linhas com o GUID da entrada, o
/// `partition=`, o caminho do `grub.cfg`, o selo e o caminho do desfecho — nada
/// que quem está na frente da tela reconheça ou use. O selo e a pasta do
/// desfecho continuam no `arca.log`, que cada comando escreve logo antes desta
/// tela. A migração da
/// entrada legada (C-4) fica dita, porque é a única destas três coisas que
/// muda algo que a pessoa vê fora do ARCA: o nome no menu de boot do firmware.
pub fn montar_as_linhas(armado: &Armado) -> String {
    use crate::formato::linha;

    let mut saida = String::new();

    saida.push_str(&linha(
        "Entrada de boot",
        &match &armado.entrada {
            Entrada::JaEraDoArca => "ok".to_string(),
            Entrada::MigradaDaLegada { de } => {
                format!("ok · renomeada de {de} para {}", firmware::ARCA)
            }
        },
    ));
    saida.push_str(&linha("Receita armada", "ok"));
    saida.push_str(&linha("Boot unico", "ok"));

    saida
}

/// C-4: acha a entrada do ARCA e, sendo a legada, renomeia-a.
///
/// Renomeia, e nao cria outra. A entrada deste computador ja tem o `.efi` certo,
/// o `device` certo e um GUID que o firmware conhece; o que ela nao tinha era
/// o nome. Criar uma segunda deixaria duas entradas apontando para o mesmo
/// lugar, e a ordem permanente passaria a ter uma que o ARCA nao gerencia.
///
/// **Nao havendo entrada nenhuma, recusa.** Quando isto foi escrito, criar uma
/// do zero era codigo sem original, e o lugar disso ficou sendo o `arca
/// prepare` da E10. Desde a WPC-664 o `arca sondar` tambem cria, antes de
/// armar, pelo mesmo codigo ([`crate::entrada_de_firmware`]). Armar continua
/// sem criar: chegar aqui sem entrada quer dizer que o computador nao foi
/// apresentado ao dispositivo, e a recusa manda rodar o `sondar`.
fn migrar_a_entrada(ferramenta: &dyn Firmware) -> Resultado<(String, Entrada)> {
    let leitura = firmware::enumerar(ferramenta, FIRMWARE)?;
    let achado = leitura
        .entrada_do_arca()
        .ok_or(Erro::SemEntradaDeFirmware)?;

    let identificador = achado.entrada.identificador.clone();
    if achado.procedencia == Procedencia::Propria {
        return Ok((identificador, Entrada::JaEraDoArca));
    }

    let de = achado.descricao.to_string();
    let _ = ferramenta.executar(&["/set", &identificador, "description", firmware::ARCA]);

    // C-3: o sucesso do `bcdedit` nao e prova. E aqui a releitura tem um
    // segundo emprego — ela e a **unica** forma de a migracao ser idempotente:
    // rodada de novo, a entrada ja se chama `ARCA` e o caminho acima nem e
    // tomado.
    let depois = releitura(ferramenta, &identificador)?;
    if !depois
        .descricao
        .as_deref()
        .is_some_and(|nome| nome.eq_ignore_ascii_case(firmware::ARCA))
    {
        return Err(Erro::EntradaNaoMigrou {
            identificador,
            de,
            tem: depois.descricao.unwrap_or_else(|| "nada".to_string()),
        });
    }

    Ok((identificador, Entrada::MigradaDaLegada { de }))
}

/// C-6: garante que a entrada aponta para o `ARCABOOT` que esta na mesa.
///
/// # Escreve sempre, e confere sempre
///
/// Comparar antes e so escrever quando difere pareceria economia e nao e. A
/// releitura teria de acontecer de qualquer jeito, e e **ela** que revela a
/// rejeicao silenciosa do §3.1: o `bcdedit` responde "êxito" e mantem o valor
/// antigo. Uma escrita que nao muda nada custa uma chamada de processo; um
/// `if` que a pula em troca de nada custa um caminho a menos exercitado
/// justamente no caso normal — que e o mesmo raciocinio que
/// [`crate::desarme`] faz sobre o `deletevalue`.
///
/// # Desde 09/12/2026 esta releitura e o unico juiz (WPC-693)
///
/// Ate ali o pre-voo recusava antes, pela etiqueta: o disco que o `MediaType`
/// do WMI chama de `Removable Media` nem chegava aqui. A etiqueta nao tinha
/// medicao por tras. A rejeicao foi vista uma vez, em 25/08/2026, num Kingston
/// DataTraveler Max que o Windows chama de `External hard disk media`, e o
/// mesmo pendrive foi aceito em 09/12/2026, no mesmo `WPC` (WPC-684). **Por que
/// o `bcdedit` deixa de gravar nao se sabe**, e por isso este comentario nao
/// da causa nenhuma: o que se sabe e como ela aparece, e e aqui.
///
/// O custo e conhecido e foi aceito: num computador que nao grave, o "nao"
/// chega depois da confirmacao digitada. Nada fica armado — esta funcao roda
/// antes das tres gravacoes de [`armar`].
fn apontar_para_o_arcaboot(
    ferramenta: &dyn Firmware,
    identificador: &str,
    desejado: &Alvo,
) -> Resultado<Alvo> {
    let escrito = desejado.como_bcdedit_escreve();
    let _ = ferramenta.executar(&["/set", identificador, "device", &escrito]);

    let depois = releitura(ferramenta, identificador)?;
    if !depois.aponta_para(desejado) {
        return Err(Erro::AlvoDoFirmwareRecusado {
            identificador: identificador.to_string(),
            esperado: escrito,
            tem: depois
                .alvo
                .as_ref()
                .map(Alvo::como_bcdedit_escreve)
                .unwrap_or_else(|| "nada".to_string()),
        });
    }

    Ok(desejado.clone())
}

/// Marca o boot unico e confere que ele pegou, sem tocar na ordem permanente.
///
/// # O ARCA nao poe a entrada na ordem permanente, e isso e C-5
///
/// Medido em 22/08/2026, neste computador, com o `displayorder` do `{fwbootmgr}`
/// trazendo **so** o `{bootmgr}`: o `bcdedit` aceita `bootsequence` para uma
/// entrada que nao esta nele — set, releitura, e la esta ela. Pôr a entrada na
/// ordem para "garantir" que o boot funcione seria exatamente o que C-5
/// proibe, e e permanente: desfeito o job, o computador continuaria com um
/// caminho a mais para bootar no dispositivo.
///
/// **E o firmware honra a marca assim**, o que aquela medicao nao alcancava. O
/// marco em hardware da mesma noite bootou pela entrada do dispositivo com o
/// Windows a frente da ordem — `BootCurrent: 0001` com `BootOrder: 0000,0001`,
/// lido de dentro do live. Nao ha troca a fazer entre armar e respeitar C-5.
///
/// **O que mudou desde entao e a configuracao, nao a regra.** Depois daquele
/// backup a entrada do ARCA voltou para o `displayorder`, posta pelo ciclo de
/// boot e nao por este codigo. C-5 nao tem clausula para desfazer isso: o ARCA
/// le, relata pelo `arca status`, e nao mexe. Ver
/// `docs/adr/0009-a-ordem-permanente-muda-no-ciclo-de-boot.md`.
///
/// A comparacao com `antes` e o que pega um `bcdedit` que mexeu no que nao
/// devia. Ela custa nada: a leitura ja aconteceu. E ela compara atraves da
/// **propria escrita** — uma mudanca que acontece no reinicio, entre um comando
/// e o seguinte, esta fora do que ela pode ver, e e por isso que a de 22/08
/// passou sem acusar nada.
fn marcar_o_boot_unico(
    ferramenta: &dyn Firmware,
    identificador: &str,
    antes: &firmware::Leitura,
) -> Resultado<()> {
    let _ = ferramenta.executar(&["/set", FWBOOTMGR, BOOTSEQUENCE, identificador]);

    let depois = firmware::enumerar(ferramenta, FWBOOTMGR)?;

    // O parser nunca falha por desenho: texto irreconhecivel vira leitura
    // vazia, e leitura vazia tem `boot_unico` vazio. Aqui isso seria pior do
    // que no desarmar — la o ARCA diria "nao havia" com a marca armada; aqui
    // ele diria "nao armou" com a marca armada, e o reinicio nao aconteceria
    // com o dispositivo pronto para bootar. Nas duas pontas, a saida e a
    // mesma: nao entendi nao vira resposta.
    if !depois.viu_o_gerenciador {
        return Err(Erro::FirmwareIlegivel { alvo: FWBOOTMGR });
    }

    // C-5 antes do resto: uma ordem permanente alterada e falha mesmo que o
    // boot unico tenha pegado. Conferir depois deixaria o ARCA relatar exito
    // sobre um computador cuja configuracao de boot ele mudou para sempre.
    if depois.ordem_permanente != antes.ordem_permanente {
        return Err(Erro::OrdemPermanenteAlterada {
            durante: EscritaNoFirmware::Armar,
            antes: antes.ordem_permanente.join(", "),
            depois: depois.ordem_permanente.join(", "),
        });
    }

    // A marca tem de existir **e** apontar para esta entrada. "Ha algum boot
    // unico" nao basta: um `bootsequence` deixado por outra coisa faria o ARCA
    // dizer que armou enquanto o computador bootaria noutro lugar.
    if !depois
        .boot_unico
        .iter()
        .any(|entrada| entrada.eq_ignore_ascii_case(identificador))
    {
        return Err(Erro::BootUnicoNaoArmou {
            identificador: identificador.to_string(),
            tem: if depois.boot_unico.is_empty() {
                "nenhuma marca".to_string()
            } else {
                depois.boot_unico.join(", ")
            },
        });
    }

    // **E o identificador tem de continuar sendo o da entrada do ARCA.**
    //
    // A conferencia de cima compara o GUID armado com o GUID lido, e as duas
    // pontas sao o mesmo texto — ela nao pode pegar o caso em que o texto
    // continua igual e a entrada por tras dele virou outra. O marco em GPT de
    // 25/08/2026 mediu que isso acontece: o
    // `{31cc955f-a0ae-11f1-8a54-806e6f6e6963}` era `UEFI:CD/DVD Drive` antes
    // de um boot e outra entrada depois dele. O identificador nomeia o slot
    // `Boot####` da NVRAM, e o firmware reescreve os slots.
    //
    // Aqui isso importa porque entre `migrar_a_entrada`, que descobre o
    // identificador, e esta funcao, que o arma, ha tres escritas no firmware e
    // duas em disco. **Que o slot troque de dono nesse intervalo, sem
    // reinicio, nao foi medido** — nas seis releituras do marco nada mudou. A
    // defesa esta aqui porque custa uma leitura que a funcao vizinha ja sabe
    // fazer, e porque o modo de falha e o pior deste comando: reiniciar o
    // computador para uma entrada que nao e a do ARCA, tendo dito que armou.
    //
    // A identidade e a **descricao**, que e por onde `Leitura::entrada_do_arca`
    // sempre achou a entrada. Ver `firmware::e_descricao_do_arca`.
    let apontada = releitura(ferramenta, identificador)?;
    let descricao = apontada.descricao.as_deref().unwrap_or_default();
    if !firmware::e_descricao_do_arca(descricao) {
        return Err(Erro::BootUnicoApontaParaOutra {
            identificador: identificador.to_string(),
            descricao: if descricao.is_empty() {
                "(sem descricao)".to_string()
            } else {
                descricao.to_string()
            },
        });
    }

    Ok(())
}

/// Relê uma entrada especifica depois de escrever nela (C-3).
///
/// Pelo `/enum firmware`, e por isso a recusa nomeia `firmware`. A revisao da
/// WPC-664 (06/12/2026) pediu outro `alvo` para esta e para a de
/// [`crate::entrada_de_firmware`]; conferido em 10/12/2026, so a de la le o
/// `/enum {guid}`, e so ela mudou (WPC-656).
fn releitura(ferramenta: &dyn Firmware, identificador: &str) -> Resultado<EntradaDeFirmware> {
    firmware::enumerar(ferramenta, FIRMWARE)?
        .entradas
        .into_iter()
        .find(|entrada| entrada.identificador.eq_ignore_ascii_case(identificador))
        .ok_or(Erro::FirmwareIlegivel { alvo: FIRMWARE })
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::dispositivo;
    use crate::duplos::{
        ArquivosEmMemoria, DiscosDeMentira, EntropiaDeMentira, FirmwareDeMentira, RelogioParado,
    };
    use crate::grub::ID_DO_ARCA;
    use crate::nome::Nome;
    use crate::receita::Disco;

    const INERTE: &str = include_str!("../recursos/capturas/grub-inerte-arcaboot.cfg");
    const PT: &str = include_str!("../recursos/capturas/bcdedit-enum-firmware-pt.txt");

    #[test]
    fn o_aviso_da_espera_diz_o_tempo_do_timeout_do_grub_deste_dispositivo() {
        // O número não é escolhido: é o `set timeout` do `grub.cfg` que está no
        // dispositivo. Se ele mudar, o aviso passa a mentir — e o modo de falha
        // é alguém desligar o computador durante uma espera que a tela disse ser
        // mais curta do que é.
        let timeout = INERTE
            .lines()
            .find_map(|linha| linha.trim().strip_prefix("set timeout="))
            .map(|valor| valor.trim().trim_matches('"').to_string())
            .expect("o grub.cfg inerte declara um timeout");

        assert_eq!(timeout, "30", "o timeout do dispositivo mudou");
        assert!(
            montar_o_que_vem_pela_frente().contains(&format!("espera {timeout} segundos")),
            "o aviso nao diz o timeout de verdade:\n{}",
            montar_o_que_vem_pela_frente()
        );
    }

    #[test]
    fn o_aviso_do_fim_diz_o_que_a_receita_faz_ao_terminar() {
        // C-9, na forma da WPC-671: a tela nao pode mandar tirar o dispositivo
        // antes de religar um computador que vai reiniciar sozinho, nem
        // prometer o Windows depois de um backup que desliga. A pergunta e a
        // mesma que a receita faz.
        //
        // WPC-694: os textos sao os aprovados palavra por palavra em
        // 09/12/2026, e nenhum diz "SSD" — o dispositivo pode ser um pendrive.
        let backup = montar_o_fim(Operacao::Backup);
        assert!(
            backup.contains(
                "AO TERMINAR, o computador desliga: remova o dispositivo antes de religar.\n"
            ),
            "{backup}"
        );
        assert!(!backup.contains("Windows"), "{backup}");
        assert!(!backup.contains("SSD"), "{backup}");

        for operacao in Operacao::TODAS
            .into_iter()
            .filter(|operacao| operacao.reinicia_ao_terminar())
        {
            let aviso = montar_o_fim(operacao);
            // Ele nao afirma que o reinicio vai para o Windows: uma entrada
            // sem alvo a frente da ordem decide no POST (P-28), e a linha de
            // baixo e o que fazer quando nao vai.
            assert!(aviso.contains("reinicia sozinho"), "{aviso}");
            assert!(!aviso.contains("volta ao Windows"), "{aviso}");
            assert!(aviso.contains("arca resultado"), "{aviso}");
            // O caminho de quando o firmware escolhe o HD: a trava 1 de S-7
            // recusa e desliga, e dali a pessoa sai removendo o dispositivo.
            assert!(
                aviso.contains("Se o Clonezilla voltar, ele desliga sem refazer nada.\n"),
                "{aviso}"
            );
            assert!(
                aviso.contains("Nesse caso, remova o dispositivo e religue.\n"),
                "{aviso}"
            );
            assert!(!aviso.contains("antes de religar"), "{aviso}");
            assert!(!aviso.contains("SSD"), "{aviso}");
        }
    }

    #[test]
    fn o_aviso_da_espera_nao_diz_como_a_operacao_termina() {
        // Desde a WPC-671 o fim depende da operacao, e o aviso da espera e
        // comum a todo comando que arma: so o backup desliga, e dizer
        // "desliga" ali mentiria para os outros.
        let aviso = montar_o_que_vem_pela_frente();
        assert!(!aviso.contains("o computador desliga"), "{aviso}");
        assert!(!aviso.contains("AO TERMINAR"), "{aviso}");
    }

    #[test]
    fn o_aviso_da_espera_nomeia_o_menu_e_manda_nao_desligar() {
        // Nasceu de uma operação real que foi desligada no meio, em 23/08/2026:
        // o menu apareceu, quem estava na frente viu que não era o Windows e
        // desligou. Não havia defeito — a tela é que não dizia o que ia
        // aparecer.
        let aviso = montar_o_que_vem_pela_frente();

        assert!(aviso.contains("menu do Clonezilla"), "{aviso}");
        assert!(aviso.contains("NAO DESLIGUE"), "{aviso}");
    }

    #[test]
    fn as_telas_de_armar_sao_curtas_e_sem_id_de_regra() {
        // WPC-670: nenhuma linha passa de 80 colunas, e nenhum identificador
        // de regra, GUID, `partition=` ou caminho chega a quem está na frente.
        let armado = Armado {
            caminho_do_estado: PathBuf::from(ESTADO),
            caminho_do_grub: PathBuf::from(GRUB),
            selo: Selo::novo(SELO).unwrap(),
            entrada: Entrada::MigradaDaLegada {
                de: firmware::LEGADA.to_string(),
            },
            identificador: GUID.to_string(),
            alvo: Alvo::ParticaoComLetra('R'),
            caminho_do_desfecho: PathBuf::from(r"E:\ARCA-LOGS\backup-x\arca-fim.txt"),
            pasta_do_desfecho: "backup-x".to_string(),
        };

        let mut telas = vec![
            montar_as_linhas(&armado),
            montar_o_que_vem_pela_frente().to_string(),
        ];
        for operacao in Operacao::TODAS {
            telas.push(montar_o_fim(operacao).to_string());
        }

        for tela in telas {
            for proibido in ["(C-", "(S-", "{", "partition=", "grub.cfg", "bcdedit", SELO] {
                assert!(!tela.contains(proibido), "`{proibido}` na tela:\n{tela}");
            }
            for linha in tela.lines() {
                assert!(linha.chars().count() <= 80, "linha longa: {linha}");
            }
        }
    }

    #[test]
    fn as_linhas_de_armar_dizem_ok_e_a_migracao_quando_houve() {
        let mut armado = Armado {
            caminho_do_estado: PathBuf::from(ESTADO),
            caminho_do_grub: PathBuf::from(GRUB),
            selo: Selo::novo(SELO).unwrap(),
            entrada: Entrada::JaEraDoArca,
            identificador: GUID.to_string(),
            alvo: Alvo::ParticaoComLetra('R'),
            caminho_do_desfecho: PathBuf::from(r"E:\ARCA-LOGS\backup-x\arca-fim.txt"),
            pasta_do_desfecho: "backup-x".to_string(),
        };

        let linhas = montar_as_linhas(&armado);
        assert!(
            linhas.contains(&crate::formato::linha("Entrada de boot", "ok")),
            "{linhas}"
        );
        assert!(
            linhas.contains(&crate::formato::linha("Boot unico", "ok")),
            "{linhas}"
        );

        armado.entrada = Entrada::MigradaDaLegada {
            de: "Clonezilla".to_string(),
        };
        let migrada = montar_as_linhas(&armado);
        assert!(
            migrada.contains("renomeada de Clonezilla para ARCA"),
            "{migrada}"
        );
    }

    #[test]
    fn o_registro_diz_a_entrada_e_o_que_o_armar_fez_com_ela() {
        let mut armado = Armado {
            caminho_do_estado: PathBuf::from(ESTADO),
            caminho_do_grub: PathBuf::from(GRUB),
            selo: Selo::novo(SELO).unwrap(),
            entrada: Entrada::JaEraDoArca,
            identificador: GUID.to_string(),
            alvo: Alvo::ParticaoComLetra('R'),
            caminho_do_desfecho: PathBuf::from(r"E:\ARCA-LOGS\backup-x\arca-fim.txt"),
            pasta_do_desfecho: "backup-x".to_string(),
        };

        assert_eq!(
            montar_a_entrada_para_o_registro(&armado),
            format!("entrada {GUID} (ja era do ARCA)")
        );

        armado.entrada = Entrada::MigradaDaLegada {
            de: "Clonezilla".to_string(),
        };
        assert_eq!(
            montar_a_entrada_para_o_registro(&armado),
            format!("entrada {GUID} (migrada de `Clonezilla`)")
        );
    }

    const LEGADO: &str = include_str!("../recursos/capturas/bcdedit-enum-firmware-legado-pt.txt");

    const GRUB: &str = r"R:\boot\grub\grub.cfg";
    const ESTADO: &str = r"R:\arca\estado.json";
    const GUID: &str = "{f4057bd0-65a4-11f1-b0f1-aa4ed9bd2b34}";

    /// Os oito bytes de que o selo de teste nasce.
    const BYTES: [u8; 8] = [0xa3, 0xf1, 0xc9, 0xe0, 0x7b, 0x2d, 0x48, 0x56];
    const SELO: &str = "a3f1c9e07b2d4856";

    /// Um `{fwbootmgr}` como o `bcdedit` deste computador o enumera.
    ///
    /// A ordem permanente e a **medida**: so o `{bootmgr}`. A entrada do ARCA
    /// nao esta nela, e e sobre essa configuracao que o boot unico tem de
    /// funcionar (C-5).
    fn fwbootmgr(boot_unico: Option<&str>) -> String {
        let sequencia = match boot_unico {
            Some(alvo) => format!("bootsequence            {alvo}\r\n"),
            None => String::new(),
        };
        format!(
            "\r\nGerenciador de Inicialização de Firmware\r\n\
             ----------------------------------------\r\n\
             identificador           {FWBOOTMGR}\r\n\
             displayorder            {{bootmgr}}\r\n\
             {sequencia}timeout                 1\r\n"
        )
    }

    fn dispositivo() -> Dispositivo {
        dispositivo::encontrar(&DiscosDeMentira::com_dispositivo()).unwrap()
    }

    /// O firmware deste computador: entrada `ARCA`, sem boot unico.
    fn firmware_deste_computador() -> FirmwareDeMentira {
        FirmwareDeMentira::novo()
            .respondendo(FIRMWARE, PT)
            .respondendo(FWBOOTMGR, &fwbootmgr(None))
            .respondendo_depois(FWBOOTMGR, &fwbootmgr(Some(GUID)))
    }

    fn arquivos() -> ArquivosEmMemoria {
        ArquivosEmMemoria::novo().com(GRUB, INERTE)
    }

    fn armar_com(
        arquivos: &ArquivosEmMemoria,
        ferramenta: &FirmwareDeMentira,
    ) -> Resultado<Armado> {
        let dispositivo = dispositivo();
        executar(
            arquivos,
            ferramenta,
            &EntropiaDeMentira::com(&BYTES),
            &RelogioParado::em("2026-08-22T19:14:03"),
            &Pedir {
                computador: &crate::duplos::placa_do_wpc(),
                dispositivo: &dispositivo,
                operacao: crate::duplos::operacao_de_exemplo(Operacao::Backup),
            },
        )
    }

    #[test]
    fn o_estado_e_a_receita_dizem_a_mesma_placa_de_quem_armou() {
        // WPC-668: o backup da noite no `WPC` vai ser colhido de manha noutro
        // computador, e e pelo `estado.json` que o outro sabe de quem era.
        //
        // Ate a WPC-675 este teste cobrava o contrario no `grub.cfg`: a
        // receita do backup nao levava a placa, porque nenhum lado do reinicio
        // a usava. Agora a trava 2 de S-7 a compara com a do computador em que
        // deu boot, e ela tem de ser a mesma do `estado.json` — e a que o
        // `arca resultado` nomeia como quem armou.
        let arquivos = arquivos();
        armar_com(&arquivos, &firmware_deste_computador()).expect("arma");

        let estado = arquivos.conteudo_de(ESTADO).expect("estado gravado");
        assert!(
            estado.contains(&format!(
                "\"computador\": \"{}\"",
                crate::duplos::PLACA_DO_WPC
            )),
            "{estado}"
        );

        let grub = arquivos.conteudo_de(GRUB).expect("grub gravado");
        assert!(
            grub.contains(&format!(
                "if grep -qi {} arca-placa.txt;",
                crate::duplos::PLACA_DO_WPC
            )),
            "{grub}"
        );
    }

    #[test]
    fn armar_grava_as_tres_coisas_e_confere_o_boot_unico() {
        let arquivos = arquivos();
        let ferramenta = firmware_deste_computador();

        let armado = armar_com(&arquivos, &ferramenta).expect("arma");

        // 1. O estado, com o selo que a colheita vai cobrar.
        let estado = arquivos.conteudo_de(ESTADO).expect("estado gravado");
        assert!(estado.contains(&format!("\"selo\": \"{SELO}\"")));
        assert!(estado.contains("\"situacao\": \"armado\""));
        assert_eq!(armado.selo.como_texto(), SELO);

        // 2. O `grub.cfg`, com o bloco e o `set default` apontando para ele.
        let grub = arquivos.conteudo_de(GRUB).expect("grub gravado");
        assert!(grub.contains(&format!("set default=\"{ID_DO_ARCA}\"")));
        assert!(grub.contains(&format!("ARCA_SELO={SELO}")));
        // A configuracao deste dispositivo atravessou (ver `crate::menuentry`).
        assert!(grub.contains("nvme.poll_queues=1"));

        // 3. A marca de boot unico, mandada e conferida — e nada alem disso
        //    escrito no firmware. A entrada ja se chamava `ARCA`, entao nao ha
        //    migracao; o alvo e escrito sempre, pelo motivo em
        //    `apontar_para_o_arcaboot`.
        assert_eq!(
            *ferramenta.executados.borrow(),
            vec![
                vec!["/set", GUID, "device", "partition=R:"],
                vec!["/set", FWBOOTMGR, BOOTSEQUENCE, GUID],
            ]
            .into_iter()
            .map(|argumentos| argumentos.into_iter().map(String::from).collect::<Vec<_>>())
            .collect::<Vec<_>>(),
            "as escritas no bcdedit, na ordem"
        );
        assert_eq!(armado.entrada, Entrada::JaEraDoArca);
        assert_eq!(armado.alvo, Alvo::ParticaoComLetra('R'));
    }

    // ────────── o identificador nao e identidade (ADR-0025) ──────────

    /// Um `bcdedit /enum firmware` com **uma** entrada, com a descrição dada.
    ///
    /// O GUID é sempre o mesmo — [`GUID`] —, e é esse o ponto: o que muda de um
    /// texto para o outro é **quem está naquele slot**.
    fn firmware_com_a_entrada_chamada(descricao: &str) -> String {
        format!(
            "\r\nGerenciador de Inicialização do Windows\r\n\
             ---------------------------------------\r\n\
             identificador           {GUID}\r\n\
             device                  partition=R:\r\n\
             path                    \\EFI\\boot\\bootx64.efi\r\n\
             description             {descricao}\r\n"
        )
    }

    #[test]
    fn armar_recusa_quando_o_identificador_deixou_de_ser_a_entrada_do_arca() {
        // **Medido em 25/08/2026, no marco em GPT.** O
        // `{31cc955f-a0ae-11f1-8a54-806e6f6e6963}` era `UEFI:CD/DVD Drive`,
        // sem `device`, antes de um boot; depois dele, o **mesmo GUID** era
        // outra entrada, com `device partition=E:`. O identificador nomeia o
        // slot `Boot####` da NVRAM, e o firmware reescreve os slots.
        //
        // Sem esta conferencia o ARCA armaria o slot, veria o proprio GUID no
        // `bootsequence`, e relataria exito — com o computador reiniciando para
        // uma entrada que nao e a dele. A marca esta la; o dono e outro.
        let ferramenta = FirmwareDeMentira::novo()
            .respondendo(FWBOOTMGR, &fwbootmgr(Some(GUID)))
            .respondendo(
                FIRMWARE,
                &firmware_com_a_entrada_chamada("UEFI:CD/DVD Drive"),
            );

        let erro = marcar_o_boot_unico(&ferramenta, GUID, &firmware::ler(&fwbootmgr(None)))
            .expect_err("o slot trocou de dono, e armar tem de recusar");

        assert!(
            matches!(erro, Erro::BootUnicoApontaParaOutra { .. }),
            "{erro:?}"
        );
        assert!(erro.to_string().contains("UEFI:CD/DVD Drive"), "{erro}");
        assert!(
            erro.to_string().contains("arca desarmar"),
            "a mensagem tem de dizer como voltar, porque o grub.cfg ja foi gravado: {erro}"
        );
    }

    #[test]
    fn armar_aceita_a_entrada_legada_porque_a_identidade_e_a_descricao() {
        // A defesa confere **identidade**, e a identidade deste projeto são os
        // dois nomes de C-4. Recusar a legada aqui quebraria a migração do
        // ADR-0017 no último passo, depois de o `grub.cfg` já ter sido gravado.
        for descricao in [firmware::ARCA, firmware::LEGADA, "clonezilla"] {
            let ferramenta = FirmwareDeMentira::novo()
                .respondendo(FWBOOTMGR, &fwbootmgr(Some(GUID)))
                .respondendo(FIRMWARE, &firmware_com_a_entrada_chamada(descricao));

            assert!(
                marcar_o_boot_unico(&ferramenta, GUID, &firmware::ler(&fwbootmgr(None))).is_ok(),
                "a entrada `{descricao}` e do ARCA e tem de passar"
            );
        }
    }

    #[test]
    fn uma_entrada_sem_descricao_nao_passa_por_ser_do_arca() {
        // Um slot sem `description` não é a entrada do ARCA — é um slot sobre
        // o qual não se pode afirmar nada. É o mesmo raciocínio de
        // `Leitura::viu_o_gerenciador`: **não entendi** não vira resposta
        // tranquilizadora. A tela diz `(sem descricao)` em vez de vazio, para
        // quem lê não achar que o ARCA perdeu a palavra.
        let sem_descricao = format!(
            "\r\nGerenciador de Inicialização do Windows\r\n\
             ---------------------------------------\r\n\
             identificador           {GUID}\r\n\
             device                  partition=R:\r\n"
        );
        let ferramenta = FirmwareDeMentira::novo()
            .respondendo(FWBOOTMGR, &fwbootmgr(Some(GUID)))
            .respondendo(FIRMWARE, &sem_descricao);

        let erro = marcar_o_boot_unico(&ferramenta, GUID, &firmware::ler(&fwbootmgr(None)))
            .expect_err("sem descricao nao da para afirmar que e a entrada do ARCA");

        assert!(erro.to_string().contains("(sem descricao)"), "{erro}");
    }

    #[test]
    fn a_conferencia_do_dono_vem_depois_da_do_guid_e_da_ordem_permanente() {
        // A ordem das três recusas importa para quem lê a tela: C-5 primeiro,
        // porque uma ordem permanente alterada é falha mesmo que o resto tenha
        // dado certo; depois a marca; e só então de quem é o slot. Um firmware
        // que falhasse nas três tem de relatar a primeira.
        let ferramenta = FirmwareDeMentira::novo()
            .respondendo(FWBOOTMGR, &fwbootmgr(Some(GUID)))
            .respondendo(
                FIRMWARE,
                &firmware_com_a_entrada_chamada("UEFI:CD/DVD Drive"),
            );

        // Uma ordem permanente diferente da lida antes: C-5 tem de vencer.
        let outra_ordem = firmware::Leitura {
            ordem_permanente: vec!["{outra}".to_string()],
            viu_o_gerenciador: true,
            ..Default::default()
        };

        let erro = marcar_o_boot_unico(&ferramenta, GUID, &outra_ordem)
            .expect_err("a ordem permanente mudou");
        assert!(
            matches!(
                erro,
                Erro::OrdemPermanenteAlterada {
                    durante: EscritaNoFirmware::Armar,
                    ..
                }
            ),
            "C-5 vem antes de saber de quem e o slot: {erro:?}"
        );
    }

    #[test]
    fn o_grub_cfg_armado_desarma_de_volta_para_o_inerte() {
        // O que a E7 escreve, a E4 desfaz. Se algum dia o bloco derivado
        // deixar de ser removivel, e aqui que aparece.
        let arquivos = arquivos();
        armar_com(&arquivos, &firmware_deste_computador()).expect("arma");

        let armado = arquivos.conteudo_de(GRUB).unwrap();
        assert_eq!(grub::desarmar(&armado).expect("desarma").texto, INERTE);
    }

    #[test]
    fn a_entrada_legada_e_renomeada_e_nao_duplicada() {
        // C-4. A captura de 20/08 e a unica evidencia real do caso "nao ha
        // entrada ARCA, ha a legada Clonezilla", e o alvo e o mesmo GUID.
        let arquivos = arquivos();
        let ferramenta = FirmwareDeMentira::novo()
            .respondendo(FIRMWARE, LEGADO)
            .respondendo_depois(FIRMWARE, PT)
            .respondendo(FWBOOTMGR, &fwbootmgr(None))
            .respondendo_depois(FWBOOTMGR, &fwbootmgr(Some(GUID)));

        let armado = armar_com(&arquivos, &ferramenta).expect("arma");

        assert_eq!(
            armado.entrada,
            Entrada::MigradaDaLegada {
                de: "Clonezilla".to_string()
            }
        );
        assert_eq!(armado.identificador, GUID);

        let escritas = ferramenta.executados.borrow();
        assert!(
            escritas.contains(&vec![
                "/set".to_string(),
                GUID.to_string(),
                "description".to_string(),
                "ARCA".to_string(),
            ]),
            "a descricao nao foi migrada: {escritas:?}"
        );
        assert!(
            !escritas
                .iter()
                .any(|argumentos| argumentos.contains(&"/create".to_string())),
            "criou uma entrada em vez de migrar: {escritas:?}"
        );
    }

    #[test]
    fn uma_migracao_que_o_bcdedit_recusa_nao_passa_por_migrada() {
        // C-4 com C-3. O `bcdedit` recusa a escrita — sem privilegio, por
        // exemplo — e a releitura mostra a entrada ainda chamada `Clonezilla`.
        // O ARCA nao arma sobre uma entrada que nao sabe se mexeu.
        //
        // **Este teste so passou a provar alguma coisa depois da revisao desta
        // etapa.** O duplo tinha dois construtores que pareciam compor e nao
        // compunham: com o `{fwbootmgr}` modelado, a recusa injetada nunca
        // disparava, e um teste escrito assim passava verde sem exercitar
        // caminho nenhum.
        let arquivos = arquivos();
        let ferramenta = FirmwareDeMentira::novo()
            .respondendo(FIRMWARE, LEGADO)
            .modelando_o_fwbootmgr(&["{bootmgr}"])
            .recusando_o_executar(Erro::FerramentaRecusou {
                ferramenta: "bcdedit",
                codigo: 1,
                saida: "Acesso negado.".to_string(),
            });

        match armar_com(&arquivos, &ferramenta).unwrap_err() {
            Erro::EntradaNaoMigrou { de, tem, .. } => {
                assert_eq!(de, "Clonezilla");
                assert_eq!(tem, "Clonezilla");
            }
            outro => panic!("esperava a migracao que nao pegou, veio {outro}"),
        }

        assert!(arquivos.conteudo_de(ESTADO).is_none(), "gravou estado");
        assert_eq!(arquivos.conteudo_de(GRUB).as_deref(), Some(INERTE));
    }

    #[test]
    fn sem_entrada_de_firmware_o_arca_recusa_em_vez_de_criar_uma() {
        // Criar uma entrada do zero e codigo sem original, e o lugar disso e o
        // `arca prepare` da E10. Armar nao e a hora de estrear.
        let arquivos = arquivos();
        let sem_entrada = format!(
            "\r\nGerenciador de Inicialização de Firmware\r\n\
             ----------------------------------------\r\n\
             identificador           {FWBOOTMGR}\r\n\
             displayorder            {{bootmgr}}\r\n\
             timeout                 1\r\n"
        );
        let ferramenta = FirmwareDeMentira::novo()
            .respondendo(FIRMWARE, &sem_entrada)
            .respondendo(FWBOOTMGR, &fwbootmgr(None));

        assert!(matches!(
            armar_com(&arquivos, &ferramenta).unwrap_err(),
            Erro::SemEntradaDeFirmware
        ));
        assert!(arquivos.conteudo_de(ESTADO).is_none(), "gravou estado");
        assert_eq!(arquivos.conteudo_de(GRUB).as_deref(), Some(INERTE));
    }

    #[test]
    fn a_rejeicao_silenciosa_do_bcdedit_e_pega_pela_releitura() {
        // C-6 e §3.1: o `bcdedit` responde "êxito" e **mantem o valor
        // antigo**. Nao ha etiqueta a lê — quem revela e o `device` que nao
        // mudou. A causa nao se sabe (visto em 25/08/2026; o mesmo pendrive
        // foi aceito em 09/12/2026), e o texto da recusa nao a inventa.
        let arquivos = arquivos();
        let apontando_para_outro = PT.replace("partition=R:", "partition=Z:");
        let ferramenta = FirmwareDeMentira::novo()
            .respondendo(FIRMWARE, &apontando_para_outro)
            .respondendo(FWBOOTMGR, &fwbootmgr(None));

        let erro = armar_com(&arquivos, &ferramenta).unwrap_err();
        match &erro {
            Erro::AlvoDoFirmwareRecusado { esperado, tem, .. } => {
                assert_eq!(esperado, "partition=R:");
                assert_eq!(tem, "partition=Z:");
            }
            outro => panic!("esperava o alvo recusado, veio {outro}"),
        }
        assert_eq!(
            erro.to_string(),
            "a entrada de boot deste computador nao aceitou apontar para o dispositivo. \
             Nada foi armado. Use outro dispositivo"
        );

        assert!(arquivos.conteudo_de(ESTADO).is_none(), "gravou estado");
        assert_eq!(
            arquivos.conteudo_de(GRUB).as_deref(),
            Some(INERTE),
            "armou o grub.cfg com a entrada apontando para o lugar errado"
        );
    }

    #[test]
    fn a_marca_que_nao_pega_e_falha_com_o_grub_ja_armado() {
        // O terceiro dos tres estados intermediarios, e o que o cabecalho
        // deste modulo descreve: estado e receita gravados, marca nao. O
        // computador reinicia no Windows, e `arca desarmar` resolve. O que **nao**
        // pode acontecer e o comando seguir para o reinicio.
        let arquivos = arquivos();
        let ferramenta = FirmwareDeMentira::novo()
            .respondendo(FIRMWARE, PT)
            .respondendo(FWBOOTMGR, &fwbootmgr(None));

        match armar_com(&arquivos, &ferramenta).unwrap_err() {
            Erro::BootUnicoNaoArmou { identificador, tem } => {
                assert_eq!(identificador, GUID);
                assert_eq!(tem, "nenhuma marca");
            }
            outro => panic!("esperava a marca que nao pegou, veio {outro}"),
        }

        assert!(
            arquivos.conteudo_de(ESTADO).is_some(),
            "o job foi registrado"
        );
        assert!(
            arquivos.conteudo_de(GRUB).unwrap().contains(ID_DO_ARCA),
            "o grub.cfg ficou armado, que e o estado nomeado"
        );
    }

    #[test]
    fn uma_marca_apontando_para_outra_entrada_nao_passa_por_armada() {
        // "Ha algum boot unico" nao basta. Um `bootsequence` deixado por outra
        // coisa faria o ARCA dizer que armou enquanto o computador bootaria em
        // outro lugar — e o reinicio viria logo depois.
        let arquivos = arquivos();
        let ferramenta = FirmwareDeMentira::novo()
            .respondendo(FIRMWARE, PT)
            .respondendo(FWBOOTMGR, &fwbootmgr(None))
            .respondendo_depois(FWBOOTMGR, &fwbootmgr(Some("{outra-entrada}")));

        match armar_com(&arquivos, &ferramenta).unwrap_err() {
            Erro::BootUnicoNaoArmou { tem, .. } => assert_eq!(tem, "{outra-entrada}"),
            outro => panic!("esperava a marca de outra entrada, veio {outro}"),
        }
    }

    #[test]
    fn mexer_na_ordem_permanente_e_falha_mesmo_com_o_boot_unico_armado() {
        // C-5. A conferencia vem **antes** da do boot unico de proposito: uma
        // ordem permanente alterada e falha ainda que a marca tenha pegado, e
        // relatar exito ali seria o ARCA dizer que fez o certo depois de mudar
        // para sempre a configuracao de boot do computador.
        let arquivos = arquivos();
        let ferramenta = FirmwareDeMentira::novo()
            .respondendo(FIRMWARE, PT)
            .respondendo(FWBOOTMGR, &fwbootmgr(None))
            .respondendo_depois(
                FWBOOTMGR,
                &fwbootmgr(Some(GUID)).replace(
                    "{bootmgr}",
                    "{bootmgr}\r\n                        {f4057bd0-65a4-11f1-b0f1-aa4ed9bd2b34}",
                ),
            );

        match armar_com(&arquivos, &ferramenta).unwrap_err() {
            Erro::OrdemPermanenteAlterada {
                durante,
                antes,
                depois,
            } => {
                // WPC-698: a tela diz que o dispositivo ficou armado, e nao
                // "durante o desarmar" — o `grub.cfg` ja esta gravado aqui.
                assert_eq!(durante, EscritaNoFirmware::Armar);
                assert_eq!(antes, "{bootmgr}");
                assert!(depois.contains("f4057bd0"), "veio {depois}");
            }
            outro => panic!("esperava a ordem permanente alterada, veio {outro}"),
        }
    }

    #[test]
    fn uma_releitura_ilegivel_nao_vira_armado() {
        let arquivos = arquivos();
        let ferramenta = FirmwareDeMentira::novo()
            .respondendo(FIRMWARE, PT)
            .respondendo(FWBOOTMGR, &fwbootmgr(None))
            .respondendo_depois(FWBOOTMGR, "isto nao e uma enumeracao\r\n");

        assert!(matches!(
            armar_com(&arquivos, &ferramenta).unwrap_err(),
            Erro::FirmwareIlegivel { alvo: FWBOOTMGR }
        ));
    }

    #[test]
    fn sem_privilegio_nada_e_gravado() {
        let arquivos = arquivos();
        let ferramenta = FirmwareDeMentira::novo().recusando_o_enumerar(Erro::FerramentaRecusou {
            ferramenta: "bcdedit",
            codigo: 1,
            saida: "Acesso negado.".to_string(),
        });

        assert!(armar_com(&arquivos, &ferramenta).is_err());
        assert_eq!(arquivos.conteudo_de(GRUB).as_deref(), Some(INERTE));
        assert!(arquivos.conteudo_de(ESTADO).is_none());
        assert!(ferramenta.executados.borrow().is_empty());
    }

    #[test]
    fn o_bcdedit_que_lista_e_recusa_no_fim_ainda_arma() {
        // **C-15, medido em 27/08/2026.** O `arca sondar` morreu em 27 ms na
        // primeira leitura do `{fwbootmgr}`: o `bcdedit` listava tudo e saia
        // com codigo 1, porque a entrada `ARCA` apontava para uma particao que
        // o `arca prepare` tinha apagado. As quatro leituras do armar — o
        // gerenciador antes, a busca da entrada, a releitura do `device` e o
        // gerenciador depois — vieram inteiras nesse estado, e o `/set device`
        // que este mesmo comando faz e o que conserta a NVRAM.
        //
        // O "Acesso negado" do teste acima continua sendo recusa: la nao ha
        // listagem nenhuma. Aqui ha, e ela responde.
        let arquivos = arquivos();
        let ferramenta = firmware_deste_computador()
            .listando_e_recusando_no_fim(1, "Foi especificado um dispositivo inexistente.");

        let armado = armar_com(&arquivos, &ferramenta).expect("a listagem veio inteira");

        assert_eq!(armado.identificador, GUID);
        assert!(arquivos.conteudo_de(ESTADO).is_some(), "nao gravou estado");
        assert!(
            ferramenta.executados().iter().any(|argumentos| {
                argumentos.len() == 4 && argumentos[2] == "device" && argumentos[1] == GUID
            }),
            "o `/set device` nao aconteceu: {:?}",
            ferramenta.executados()
        );
    }

    #[test]
    fn armar_um_grub_cfg_ja_armado_e_recusado() {
        // C-1 diz que quem arma desarma antes. Se isso falhar em algum
        // chamador futuro, o `grub::armar` recusa em vez de deixar dois blocos
        // com o mesmo `--id` gravados em disco.
        let armada = include_str!("../recursos/capturas/grub-backup-arca-teste-03.cfg");
        let arquivos = ArquivosEmMemoria::novo().com(GRUB, armada);

        assert!(matches!(
            armar_com(&arquivos, &firmware_deste_computador()).unwrap_err(),
            Erro::GrubRecusado(grub::RecusaDoGrub::JaArmado)
        ));
        assert_eq!(arquivos.conteudo_de(GRUB).as_deref(), Some(armada));
    }

    #[test]
    fn sem_selo_nao_se_arma() {
        // C-11: um job sem selo e um job cujo desfecho ninguem consegue
        // reclamar. A recusa acontece **antes** das tres gravacoes.
        let arquivos = arquivos();
        let dispositivo = dispositivo();

        let erro = executar(
            &arquivos,
            &firmware_deste_computador(),
            &EntropiaDeMentira::recusando(),
            &RelogioParado::em("2026-08-22T19:14:03"),
            &Pedir {
                computador: &crate::duplos::placa_do_wpc(),
                dispositivo: &dispositivo,
                operacao: crate::duplos::operacao_de_exemplo(Operacao::Backup),
            },
        )
        .unwrap_err();

        assert!(matches!(erro, Erro::EntropiaIndisponivel { .. }));
        assert_eq!(arquivos.conteudo_de(GRUB).as_deref(), Some(INERTE));
        assert!(arquivos.conteudo_de(ESTADO).is_none());
    }

    #[test]
    fn o_estado_gravado_e_relido_pelo_leitor_da_e5() {
        // A ida e a volta do `estado.json` atravessando o que a E7 escreve de
        // verdade — e nao um `Estado` montado por teste. E o unico jeito de o
        // campo novo da E8 nao passar despercebido aqui.
        let arquivos = arquivos();
        let armado = armar_com(&arquivos, &firmware_deste_computador()).expect("arma");

        let lido = estado::ler(&arquivos, &armado.caminho_do_estado).expect("relê");
        assert_eq!(lido.selo, armado.selo);
        assert_eq!(lido.operacao.tipo(), Operacao::Backup);
        assert_eq!(
            lido.operacao.imagem().map(Nome::como_texto),
            Some("2026-08-22_Apps")
        );
        assert_eq!(
            lido.operacao.disco().map(Disco::como_texto),
            Some("nvme0n1")
        );
        assert_eq!(lido.situacao, estado::Situacao::Armado);
    }
}
