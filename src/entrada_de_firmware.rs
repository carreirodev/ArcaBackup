//! Criar a entrada de firmware `ARCA`: a cópia do `{bootmgr}`, apontada para o
//! `ARCABOOT` e tirada da ordem permanente (C-3, C-4, C-5, ADR-0017).
//!
//! # Por que isto saiu do `arca prepare`, e quando
//!
//! Até 06/12/2026 este código morava em `comandos/prepare.rs`, e o `prepare`
//! era o único comando que criava a entrada. Desde a WPC-664 o `arca sondar`
//! também cria: o dispositivo serve a vários computadores (ADR-0030), e a
//! entrada mora na NVRAM de **um** computador. Num segundo computador ela não
//! existe, e o único caminho que havia para criá-la começava apagando o disco
//! com as imagens do primeiro.
//!
//! Os dois comandos chamam as mesmas duas funções, e não duas cópias delas: a
//! criação tem um original medido em 23/08/2026, e uma segunda cópia
//! divergiria dele na primeira mudança.
//!
//! # O que cada comando faz com elas
//!
//! O `prepare` chama [`criar_a_entrada`] sempre: havendo entrada, ela é
//! **reusada** — reapontada e tirada da ordem —, porque o `prepare` acabou de
//! apagar o disco para onde ela apontava. O `sondar` só chama quando a leitura
//! de [`ler_o_firmware_antes`] não traz entrada nenhuma: uma entrada que já
//! existe é do `armar`, que a migra (C-4) e a reaponta (C-6) como em todo
//! comando que arma, e que não a tira da ordem — uma entrada que o ciclo de
//! boot pôs lá fica onde está (ADR-0009).
//!
//! ## A medição de 23/08/2026, que é o original
//!
//! A entrada `ARCA` deste computador é, campo a campo, uma cópia do `{bootmgr}`
//! com `device`, `path` e `description` trocados. Criá-la é `bcdedit /copy
//! {bootmgr} /d ARCA` seguido de dois `/set`, e o resultado sai **idêntico** à
//! que já existia — conferido lado a lado, com a entrada de medição apagada no
//! fim e o firmware voltando byte a byte ao que era.
//!
//! E a medição trouxe o que ninguém tinha previsto: **`bcdedit /copy` põe a
//! entrada nova no `displayorder` sozinho.** É o perigo que C-5 nomeia, e por
//! isso a criação termina tirando a entrada da ordem com `/set {fwbootmgr}
//! displayorder {novo} /remove`, conferido por releitura. Tirar não quebra o
//! armar: o `bootsequence` funciona sobre uma entrada fora da ordem (ADR-0007).

use crate::erro::{Erro, EscritaNoFirmware, Resultado};
use crate::firmware::{self, Alvo};
use crate::portas::Firmware;
use crate::registro::Registro;

/// O `.efi` para onde a entrada de firmware aponta, dentro do `ARCABOOT`.
///
/// Transcrito da entrada `ARCA` deste computador, que o `bcdedit` mostra como
/// `path \EFI\boot\bootx64.efi` — e do pacote, onde o arquivo está em
/// `EFI/boot/bootx64.efi`. É o mesmo caminho nas duas pontas.
pub const CAMINHO_DO_EFI: &str = r"\EFI\boot\bootx64.efi";

/// O objeto do `bcdedit` que guarda a ordem permanente.
const FWBOOTMGR: &str = "{fwbootmgr}";

/// De onde a entrada nova é copiada.
const BOOTMGR: &str = "{bootmgr}";

/// O alvo do `/enum` que traz as entradas de firmware.
const FIRMWARE: &str = "firmware";

/// O `/enum` da releitura, como o `alvo` de [`Erro::FirmwareIlegivel`] o
/// nomeia.
///
/// A forma, e nao o identificador lido: o `alvo` e `&'static str`. Ate a
/// revisao da WPC-664 (06/12/2026) a recusa dizia `firmware`, que e o `/enum`
/// de todas as entradas, e mandava quem investiga o `arca.log` olhar a leitura
/// errada.
const A_ENTRADA: &str = "{guid}";

/// O que a criação da entrada de firmware deixou.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntradaCriada {
    pub identificador: String,

    /// Se ela já existia — o comando rodado duas vezes não cria uma segunda.
    pub ja_existia: bool,

    pub alvo: Alvo,

    /// Se ela precisou sair da ordem permanente. `bcdedit /copy` a põe lá
    /// sozinho, e é isso que C-5 nomeia como perigo.
    pub saiu_da_ordem: bool,

    /// O nome da primeira entrada que **sobrou** na ordem permanente sem dizer
    /// para onde aponta — as `UEFI:*` que o firmware acrescenta no POST.
    ///
    /// Tirar a entrada do ARCA da ordem não é, sozinho, o que autoriza a
    /// promessa da tela de fim do `prepare` (*"ligar o computador continua subindo
    /// o Windows"*): ela vale sobre o que **restou** na ordem, e não sobre o
    /// que saiu. É P-28, e o [ADR-0021].
    ///
    /// [ADR-0021]: ../../docs/adr/0021-uma-entrada-sem-alvo-na-ordem-nao-e-seguranca.md
    pub ordem_sem_alvo: Option<String>,
}

/// Cria a entrada de firmware, aponta-a para o `ARCABOOT` e a tira da ordem.
///
/// # C-4 pelo outro lado
///
/// C-4 manda **migrar** a entrada legada em vez de criar outra, e o motivo é
/// não deixar o computador com duas formas de bootar no Clonezilla. Aqui vale o
/// mesmo, e por isso a primeira coisa que esta função faz é procurar: havendo
/// `ARCA` ou `Clonezilla` em `antes`, ela **reusa** em vez de criar.
///
/// Isso é o que torna o `arca prepare` rodável duas vezes sem sujar o firmware
/// — e é a mesma idempotência que o desarmar ganhou de graça no ADR-0005.
///
/// # A leitura vem de antes, e o `device` é a primeira escrita
///
/// **Medido em 27/08/2026.** O `prepare` apagou um dispositivo ARCA existente
/// e morreu aqui, no primeiro `/enum`: a entrada `ARCA` apontava para o GUID
/// da `ARCABOOT` que o passo 5 tinha acabado de apagar, e nesse estado
/// **todo** `bcdedit /enum` deste computador lista tudo e sai com código 1 —
/// *"Foi especificado um dispositivo inexistente."*. O comando que conserta o
/// estado é o `/set device` três linhas abaixo, e ele nunca era alcançado. O
/// `arca sondar` morria na mesma leitura.
///
/// Duas coisas mudaram por isso. A entrada a reusar e a ordem permanente são
/// **lidas antes** ([`ler_o_firmware_antes`]), quando o firmware ainda está
/// coerente — e é lá que C-4 decide se pode haver `/copy`. E o primeiro
/// `bcdedit` desta função é o **`/set device`** para a partição nova, que é o
/// que devolve o código 0 aos `/enum` seguintes (medido à mão no mesmo dia,
/// sobre o estado quebrado). Os `/enum` daqui em diante passam por
/// [`firmware::enumerar`], que aceita a listagem mesmo com código (C-15) — mas
/// com o `device` já apontado eles nem precisam disso.
pub fn criar_a_entrada(
    ferramenta: &dyn Firmware,
    letra_do_boot: char,
    antes: &firmware::Leitura,
) -> Resultado<EntradaCriada> {
    let desejado = Alvo::ParticaoComLetra(letra_do_boot.to_ascii_uppercase());

    let existente = antes
        .entrada_do_arca()
        .map(|achada| achada.entrada.identificador.clone());

    // C-15 com C-4 já foi decidido em `ler_o_firmware_antes`: chegar aqui sem
    // entrada é chegar com uma leitura limpa, e o `/copy` pode acontecer.
    let (identificador, ja_existia) = match existente {
        Some(identificador) => (identificador, true),
        None => (copiar_do_bootmgr(ferramenta)?, false),
    };

    // **A entrada recém-copiada sai da ordem já, e não no fim.** O `/copy` a
    // pôs lá, e qualquer recusa das releituras abaixo devolveria o erro com
    // ela ainda na ordem permanente. No `prepare` isso se desfazia rodando de
    // novo; no `sondar` não: na segunda vez a entrada existe, é do `armar`, e
    // o `armar` não mexe na ordem (ADR-0009). Pego na revisão da WPC-664, em
    // 06/12/2026. A entrada reusada continua saindo no fim, porque ali o
    // `/set device` tem de ser a primeira escrita (ver acima).
    let saiu_logo = if ja_existia {
        None
    } else {
        Some(tirar_da_ordem(ferramenta, &identificador, antes)?)
    };

    // O `device`, a descrição e o `path` — **o `device` primeiro**, ver acima.
    // As três com releitura de C-3: o sucesso do `bcdedit` nunca é prova, e
    // ele já respondeu "êxito" mantendo o valor antigo (C-6; visto em
    // 25/08/2026, e a causa não foi determinada).
    let _ = ferramenta.executar(&[
        "/set",
        &identificador,
        "device",
        &desejado.como_bcdedit_escreve(),
    ]);
    let _ = ferramenta.executar(&["/set", &identificador, "description", firmware::ARCA]);
    let _ = ferramenta.executar(&["/set", &identificador, "path", CAMINHO_DO_EFI]);

    let relida = releitura(ferramenta, &identificador)?;

    if !relida.aponta_para(&desejado) {
        return Err(Erro::AlvoDoFirmwareRecusado {
            identificador,
            esperado: desejado.como_bcdedit_escreve(),
            tem: relida
                .alvo
                .as_ref()
                .map(Alvo::como_bcdedit_escreve)
                .unwrap_or_else(|| "nada".to_string()),
        });
    }

    if relida.caminho.as_deref() != Some(CAMINHO_DO_EFI) {
        return Err(Erro::CaminhoDoEfiRecusado {
            identificador,
            esperado: CAMINHO_DO_EFI.to_string(),
            tem: relida.caminho.unwrap_or_else(|| "nada".to_string()),
        });
    }

    // **A terceira, que o comentário acima prometia e ninguém conferia.**
    //
    // O `/set description` é o que migra a entrada legada `Clonezilla` para
    // `ARCA` (C-4, ADR-0017), e ele é o mesmo comando que o C-6 pega mentindo:
    // medido em 25/08/2026, num Kingston DataTraveler Max, o `bcdedit /set`
    // responde *"A operação foi concluída com êxito"*, código 0, e **não
    // escreve**. Não havia motivo para supor que só o `device` sofre disso.
    //
    // Deixar passar seria a tela do fim afirmar `ARCA` sobre uma entrada que
    // continua chamada `Clonezilla` — o ARCA relatando o que espera em vez do
    // que há, que é justamente o que `EntradaDoArca::descricao` existe para
    // não fazer.
    if relida.descricao.as_deref() != Some(firmware::ARCA) {
        return Err(Erro::DescricaoDoFirmwareRecusada {
            identificador,
            esperado: firmware::ARCA.to_string(),
            tem: relida.descricao.unwrap_or_else(|| "nada".to_string()),
        });
    }

    // **O achado da medição de 23/08/2026**: `bcdedit /copy` põe a entrada
    // nova no `displayorder` sozinho. Ninguém pediu, e isso é acrescentar um
    // caminho permanente para bootar no dispositivo — o perigo que C-5 nomeia.
    //
    // Tirar não quebra o armar: o `bootsequence` funciona sobre entrada fora
    // da ordem, medido na E7 e exercitado no marco de 22/08 (ADR-0007).
    let saiu_da_ordem = match saiu_logo {
        Some(saiu) => saiu,
        None => tirar_da_ordem(ferramenta, &identificador, antes)?,
    };

    // **A ordem que sobrou, e não a que saiu** (P-28). A promessa da tela de
    // fim é sobre onde o computador vai bootar, e quem decide isso é o que ficou
    // na ordem. Uma leitura a mais, e ela tem de ser de `firmware` e não de
    // `{fwbootmgr}`: só a primeira traz as entradas junto da ordem, e sem elas
    // não há como perguntar de nenhuma se ela declara alvo.
    //
    // Uma leitura que não se deixa entender **recusa** em vez de virar `None`:
    // `None` aqui é a tela prometendo que o computador sobe o Windows, e é
    // exatamente a afirmação que ela não poderia fazer sem ter lido a ordem.
    let sobrou = firmware::enumerar(ferramenta, FIRMWARE)?;
    if !sobrou.viu_o_gerenciador {
        return Err(Erro::FirmwareIlegivel { alvo: FIRMWARE });
    }
    let ordem_sem_alvo = sobrou.primeira_sem_alvo(sobrou.ordem_permanente.len());

    Ok(EntradaCriada {
        identificador,
        ja_existia,
        alvo: desejado,
        saiu_da_ordem,
        ordem_sem_alvo,
    })
}

/// O firmware, lido **antes** de criar — a ordem permanente e a entrada a
/// reusar (PR-6).
///
/// # Por que antes
///
/// No `prepare`, o passo 5 apaga o disco. Se ele era um dispositivo ARCA, a
/// entrada de firmware passa a apontar para uma partição que não existe mais
/// — e é o **próprio `prepare`** que a deixa assim. Medido em 27/08/2026:
/// nesse estado, todo `bcdedit /enum` lista tudo e sai com código 1, e o passo
/// 11, que começava lendo, morria antes de reapontar. Lido antes, o firmware
/// ainda está coerente, e o que se lê é o que vale: a entrada não muda de
/// identificador porque uma partição sumiu.
///
/// No `sondar` não há disco apagado, e a leitura serve para outra coisa: é ela
/// que diz se a entrada falta, e isso a tela precisa dizer antes da pergunta.
///
/// # C-15 com C-4, e a decisão é daqui
///
/// Uma leitura que veio com código é aceita para **reusar** — a entrada está
/// na listagem, com identificador — e recusada para **criar**: um `/copy`
/// sobre uma listagem que o `bcdedit` disse ter problema é apostar que ela
/// está completa, e a aposta errada é uma segunda entrada, que é exatamente o
/// que C-4 proíbe. A recusa acontece aqui, antes de qualquer escrita, e custa
/// rodar de novo depois de olhar o `bcdedit`.
///
/// Uma chamada só, ao `firmware`, que traz o gerenciador e as entradas
/// juntos — duas chamadas dariam duas leituras de momentos diferentes coladas
/// numa só (§11 do PRD).
pub fn ler_o_firmware_antes(
    ferramenta: &dyn Firmware,
    registro: &Registro,
) -> Resultado<firmware::Leitura> {
    let leitura = firmware::enumerar(ferramenta, FIRMWARE)?;
    if !leitura.viu_o_gerenciador {
        return Err(Erro::FirmwareIlegivel { alvo: FIRMWARE });
    }

    if let Some(codigo) = leitura.codigo_da_recusa {
        let Some(achada) = leitura.entrada_do_arca() else {
            return Err(Erro::EntradaNaoNasceDeLeituraRecusada { codigo });
        };

        // Fica no registro, e não na tela: é diagnóstico de projeto, e a tela
        // do fim já diz o que a entrada passou a ser.
        registro.info(format!(
            "o bcdedit listou o firmware e saiu com codigo {codigo} · a entrada {} `{}` aponta para {} · sera reusada (C-15)",
            achada.entrada.identificador,
            achada.descricao,
            achada
                .entrada
                .alvo
                .as_ref()
                .map(Alvo::como_bcdedit_escreve)
                .unwrap_or_else(|| "nada".to_string()),
        ));
    }

    Ok(leitura)
}

/// `bcdedit /copy {bootmgr} /d ARCA`, e o identificador achado **pela forma**.
///
/// # Por que pela forma, e não pelo texto
///
/// Medido em 23/08/2026, neste computador em português: *"A entrada foi copiada
/// com sucesso para {f4057bd1-…}."* A frase é traduzida — é o mesmo caso do
/// `chkdsk` de B-6 e do `certutil` de V-1 — e o que não é traduzido é a forma
/// do identificador: trinta e seis caracteres entre chaves.
///
/// Havendo mais de um na resposta, isto **recusa** em vez de escolher o
/// primeiro. É o mesmo raciocínio de [`crate::resumo::do_certutil`] e do selo
/// repetido: duas respostas não dizem qual vale — e aqui a escolha errada
/// apontaria o boot do computador para o lugar errado.
fn copiar_do_bootmgr(ferramenta: &dyn Firmware) -> Resultado<String> {
    let resposta = ferramenta.executar(&["/copy", BOOTMGR, "/d", firmware::ARCA])?;

    let achados = identificadores_de(&resposta);
    match achados.as_slice() {
        [um] => Ok(um.clone()),
        _ => Err(Erro::EntradaNaoFoiCriada {
            quantos: achados.len(),
            resposta: resposta.trim().to_string(),
        }),
    }
}

/// Os `{guid}` de um texto, achados pela forma.
///
/// Trinta e seis caracteres entre chaves, sendo hexadecimais e hifens. O
/// `{bootmgr}` e o `{fwbootmgr}` não casam — eles são apelidos, e não GUIDs —,
/// o que é o que se quer: o identificador procurado é o da entrada nova.
fn identificadores_de(texto: &str) -> Vec<String> {
    let mut achados: Vec<String> = Vec::new();

    for (inicio, _) in texto.match_indices('{') {
        let resto = &texto[inicio..];
        let Some(fim) = resto.find('}') else { continue };
        let dentro = &resto[1..fim];

        if dentro.chars().count() == 36 && dentro.chars().all(|c| c.is_ascii_hexdigit() || c == '-')
        {
            let candidato = resto[..=fim].to_string();
            if !achados.contains(&candidato) {
                achados.push(candidato);
            }
        }
    }

    achados
}

/// Tira a entrada do `displayorder` e confere que ela saiu (C-3, C-5).
///
/// Devolve se **havia** o que tirar, e a pergunta é feita sobre a ordem **de
/// agora** — depois do `/copy`, que é quem põe a entrada lá. A leitura de
/// `antes`, do começo do comando, serve para outra coisa: provar que nenhuma
/// entrada que não é do ARCA sumiu junto.
///
/// A distinção importa porque a linha da tela diz uma coisa ou outra, e um
/// `ok · saiu da ordem` sobre uma entrada que nunca esteve lá é a mesma mentira
/// que este projeto já contou duas vezes (§11).
fn tirar_da_ordem(
    ferramenta: &dyn Firmware,
    identificador: &str,
    antes: &firmware::Leitura,
) -> Resultado<bool> {
    let estava = |leitura: &firmware::Leitura| {
        leitura
            .ordem_permanente
            .iter()
            .any(|entrada| entrada.eq_ignore_ascii_case(identificador))
    };

    // A ordem **corrente**, depois do `/copy`. É ela que diz se há o que tirar.
    let agora = firmware::enumerar(ferramenta, FWBOOTMGR)?;
    if !agora.viu_o_gerenciador {
        return Err(Erro::FirmwareIlegivel { alvo: FWBOOTMGR });
    }
    let havia = estava(&agora);

    // Manda tirar **sempre**, mesmo estando fora — e o motivo é o mesmo que
    // C-6 usa no `device`: é a releitura que responde, e pular a escrita no
    // caso normal deixaria justamente o caminho normal sem exercício. Medido:
    // o `/remove` de uma entrada que não está na ordem sai com código 0 e não
    // muda nada.
    let _ = ferramenta.executar(&["/set", FWBOOTMGR, "displayorder", identificador, "/remove"]);

    let depois = firmware::enumerar(ferramenta, FWBOOTMGR)?;
    if !depois.viu_o_gerenciador {
        return Err(Erro::FirmwareIlegivel { alvo: FWBOOTMGR });
    }

    if estava(&depois) {
        return Err(Erro::EntradaContinuaNaOrdem {
            identificador: identificador.to_string(),
            ordem: depois.ordem_permanente.join(", "),
        });
    }

    // O que **estava** na ordem antes continua lá. Esta função tira uma
    // entrada que o comando mesmo pôs; tirar qualquer outra seria mexer numa
    // decisão que não é dele, no lugar onde um erro deixa o computador sem bootar.
    let sumiu_alguma_outra = antes
        .ordem_permanente
        .iter()
        .filter(|entrada| !entrada.eq_ignore_ascii_case(identificador))
        .any(|entrada| {
            !depois
                .ordem_permanente
                .iter()
                .any(|sua| sua.eq_ignore_ascii_case(entrada))
        });

    if sumiu_alguma_outra {
        return Err(Erro::OrdemPermanenteAlterada {
            durante: EscritaNoFirmware::CriarAEntrada,
            antes: antes.ordem_permanente.join(", "),
            depois: depois.ordem_permanente.join(", "),
        });
    }

    Ok(havia)
}

/// A entrada, relida pelo identificador (C-3).
fn releitura(
    ferramenta: &dyn Firmware,
    identificador: &str,
) -> Resultado<firmware::EntradaDeFirmware> {
    firmware::enumerar(ferramenta, identificador)?
        .entradas
        .into_iter()
        .find(|entrada| entrada.identificador.eq_ignore_ascii_case(identificador))
        .ok_or(Erro::FirmwareIlegivel { alvo: A_ENTRADA })
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::adaptadores::RelogioDoSistema;
    use crate::duplos::{
        BOOTMGR, DISPOSITIVO_INEXISTENTE, FIRMWARE, FWBOOTMGR, FirmwareDeMentira, GUID_DA_ENTRADA,
        bloco_de_entrada, entrada_com, ordem_desta_mesa,
    };

    // ─────────────────── o identificador, pela forma ───────────────────

    #[test]
    fn o_identificador_sai_da_resposta_medida_em_23_08() {
        // A frase e traduzida — esta e a deste computador, em portugues. O que
        // nao e traduzido e a forma do identificador.
        let resposta =
            "A entrada foi copiada com sucesso para {f4057bd1-65a4-11f1-b0f1-aa4ed9bd2b34}.";

        assert_eq!(
            identificadores_de(resposta),
            vec!["{f4057bd1-65a4-11f1-b0f1-aa4ed9bd2b34}"]
        );
    }

    #[test]
    fn a_mesma_resposta_em_ingles_da_o_mesmo_identificador() {
        // Se o leitor dependesse do texto, um computador em ingles nao acharia
        // nada — e o comando criaria uma entrada que ele nao consegue apontar.
        let resposta =
            "The entry was successfully copied to {f4057bd1-65a4-11f1-b0f1-aa4ed9bd2b34}.";

        assert_eq!(
            identificadores_de(resposta),
            vec!["{f4057bd1-65a4-11f1-b0f1-aa4ed9bd2b34}"]
        );
    }

    #[test]
    fn os_apelidos_do_bcdedit_nao_sao_confundidos_com_guid() {
        // `{bootmgr}` e `{fwbootmgr}` aparecem em respostas do `bcdedit` e nao
        // sao GUIDs. Confundi-los faria o comando apontar o boot do computador
        // para o lugar errado — que e o pior desfecho possivel deste comando.
        assert!(identificadores_de("copiada de {bootmgr} para {fwbootmgr}").is_empty());
        assert!(identificadores_de("{current} {memdiag} {globalsettings}").is_empty());
    }

    #[test]
    fn duas_respostas_nao_dizem_qual_vale() {
        // Mesmo raciocinio do selo repetido e do `ResumoAmbiguo`: nao se
        // escolhe a primeira. Aqui a escolha errada apontaria o boot para uma
        // entrada que nao e a que se criou.
        let dois = identificadores_de(
            "{f4057bd1-65a4-11f1-b0f1-aa4ed9bd2b34} e {f4057bd2-65a4-11f1-b0f1-aa4ed9bd2b34}",
        );
        assert_eq!(dois.len(), 2);
    }

    #[test]
    fn o_mesmo_identificador_repetido_conta_como_um() {
        // O `bcdedit` pode mencionar o identificador duas vezes na mesma
        // resposta. Isso nao e ambiguidade — e a mesma resposta.
        let repetido = identificadores_de(
            "{f4057bd1-65a4-11f1-b0f1-aa4ed9bd2b34} ... {f4057bd1-65a4-11f1-b0f1-aa4ed9bd2b34}",
        );
        assert_eq!(repetido.len(), 1);
    }

    // ────── as três releituras de C-3 da entrada de firmware ──────
    //
    // As três eram prometidas por um comentário e só duas existiam. E nenhuma
    // das três tinha teste — num caminho cujo modo de falha é um dispositivo
    // que o `prepare` declara pronto e que não boota.

    /// Um registro numa pasta própria do teste, apagada no fim.
    struct RegistroDoTeste(Registro);

    impl RegistroDoTeste {
        fn novo(etiqueta: &str) -> RegistroDoTeste {
            RegistroDoTeste(Registro::em(
                std::env::temp_dir().join(format!(
                    "arca-entrada-{etiqueta}-{}-{:?}",
                    std::process::id(),
                    std::thread::current().id()
                )),
                Box::new(RelogioDoSistema),
            ))
        }
    }

    impl Drop for RegistroDoTeste {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(self.0.pasta());
        }
    }

    /// Roda `criar_a_entrada` com o firmware mostrando `antes` na busca pela
    /// entrada do ARCA, e `depois` na releitura de C-3.
    ///
    /// **A releitura enumera o próprio identificador**, e não `firmware` — é o
    /// `bcdedit /enum {guid}`, e por isso as duas respostas ficam em alvos
    /// diferentes do duplo. Errar isso faz o teste exercitar o `/copy` em vez
    /// da releitura, e é o que a asserção abaixo pega.
    fn criar_a_entrada_com(antes: &str, depois: &str) -> Resultado<EntradaCriada> {
        let com_a_ordem = format!("{}{antes}", ordem_desta_mesa());
        let leitura = firmware::ler(&com_a_ordem);
        assert!(
            leitura.entrada_do_arca().is_some(),
            "a bancada tem de comecar com uma entrada do ARCA achavel: {:#?}",
            leitura.entradas
        );

        let ferramenta = FirmwareDeMentira::novo()
            .respondendo(FWBOOTMGR, &ordem_desta_mesa())
            .respondendo(FIRMWARE, &com_a_ordem)
            .respondendo(GUID_DA_ENTRADA, depois);

        // A leitura de antes (PR-6) é a mesma que o comando faria: o
        // `firmware` inteiro, ainda coerente.
        criar_a_entrada(&ferramenta, 'R', &leitura)
    }

    #[test]
    fn a_descricao_que_o_bcdedit_nao_escreveu_e_recusada() {
        // **C-6 medido em 25/08/2026**, num Kingston DataTraveler Max: o
        // `bcdedit /set` responde "A operação foi concluída com êxito", código
        // 0, e mantém o valor antigo. Aqui o `device` e o `path` pegaram e a
        // `description` não — o dispositivo bootaria, mas continuaria se
        // chamando `Clonezilla`, e a tela do fim diria `ARCA`.
        //
        // A descrição é a identidade de uma entrada de firmware neste projeto:
        // `Leitura::entrada_do_arca` procura por ela, e não por um GUID
        // guardado, porque o identificador nomeia o slot da NVRAM (ADR-0025).
        let erro = criar_a_entrada_com(
            &entrada_com(
                firmware::LEGADA,
                "partition=X:",
                r"\EFI\Microsoft\Boot\bootmgfw.efi",
            ),
            &entrada_com(firmware::LEGADA, "partition=R:", CAMINHO_DO_EFI),
        )
        .expect_err("a descricao nao pegou, e isso e recusa");

        assert!(
            matches!(erro, Erro::DescricaoDoFirmwareRecusada { .. }),
            "{erro:?}"
        );
        assert!(erro.to_string().contains("nao foi renomeada"), "{erro}");
    }

    #[test]
    fn a_ordem_que_sobrou_ilegivel_nomeia_o_enum_firmware() {
        // A leitura da ordem que sobrou (P-28) e um `/enum firmware`, e ate
        // 10/12/2026 (WPC-704) a recusa dizia `{fwbootmgr}`, mandando quem
        // investiga o `arca.log` olhar a leitura errada — o mesmo furo que a
        // WPC-664 fechou na releitura logo abaixo.
        let antes = entrada_com(firmware::ARCA, "partition=X:", CAMINHO_DO_EFI);
        let com_a_ordem = format!("{}{antes}", ordem_desta_mesa());
        let leitura = firmware::ler(&com_a_ordem);
        let ferramenta = FirmwareDeMentira::novo()
            .respondendo(FWBOOTMGR, &ordem_desta_mesa())
            .respondendo(FIRMWARE, &com_a_ordem)
            .respondendo_depois(FIRMWARE, "texto de outro formato")
            .respondendo(
                GUID_DA_ENTRADA,
                &entrada_com(firmware::ARCA, "partition=R:", CAMINHO_DO_EFI),
            );

        let erro = criar_a_entrada(&ferramenta, 'R', &leitura)
            .expect_err("a ordem que sobrou nao se leu, e isso e recusa");

        assert!(
            matches!(erro, Erro::FirmwareIlegivel { alvo: FIRMWARE }),
            "{erro:?}"
        );
    }

    #[test]
    fn a_releitura_que_nao_acha_a_entrada_nomeia_o_enum_dela() {
        // Revisao da WPC-664, 06/12/2026: a releitura de C-3 e um
        // `bcdedit /enum {guid}`, e a recusa dizia `firmware`, que e outra
        // leitura — a de todas as entradas e da ordem. A tela e a mesma nos
        // dois casos; o `alvo` vai so para o `arca.log`, e e por ele que quem
        // investiga sabe qual `/enum` voltou sem a entrada.
        let erro = criar_a_entrada_com(
            &entrada_com(firmware::ARCA, "partition=X:", CAMINHO_DO_EFI),
            "",
        )
        .expect_err("a entrada nao voltou na releitura, e isso e recusa");

        assert!(
            matches!(erro, Erro::FirmwareIlegivel { alvo: "{guid}" }),
            "{erro:?}"
        );
    }

    #[test]
    fn o_device_que_o_bcdedit_nao_escreveu_e_recusado() {
        // A defesa que já existia e não tinha teste. É o C-6 na sua forma mais
        // perigosa: a entrada existe, se chama `ARCA`, carrega o `.efi` certo
        // — e aponta para outra partição. O `prepare` diria "pronto" sobre um
        // dispositivo que não boota.
        let erro = criar_a_entrada_com(
            &entrada_com(firmware::ARCA, "partition=X:", CAMINHO_DO_EFI),
            &entrada_com(firmware::ARCA, "partition=X:", CAMINHO_DO_EFI),
        )
        .expect_err("o device nao pegou, e isso e recusa");

        assert!(
            matches!(erro, Erro::AlvoDoFirmwareRecusado { .. }),
            "{erro:?}"
        );
        // Até 09/12/2026 este teste exigia "F12" no texto (WPC-693).
        assert_eq!(
            erro.to_string(),
            "a entrada de boot deste computador nao aceitou apontar para o dispositivo. \
             Nada foi armado. Use outro dispositivo"
        );
    }

    #[test]
    fn o_caminho_do_efi_que_o_bcdedit_nao_escreveu_e_recusado() {
        // A entrada nasce de um `/copy {bootmgr}`, e o `{bootmgr}` carrega o
        // `bootmgfw.efi` do Windows. O `/set path` não pegando deixa a entrada
        // do ARCA apontando para o carregador do Windows **na partição do
        // dispositivo** — onde ele não existe.
        let erro = criar_a_entrada_com(
            &entrada_com(
                firmware::ARCA,
                "partition=X:",
                r"\EFI\Microsoft\Boot\bootmgfw.efi",
            ),
            &entrada_com(
                firmware::ARCA,
                "partition=R:",
                r"\EFI\Microsoft\Boot\bootmgfw.efi",
            ),
        )
        .expect_err("o path nao pegou, e isso e recusa");

        assert!(
            matches!(erro, Erro::CaminhoDoEfiRecusado { .. }),
            "{erro:?}"
        );
        assert!(
            erro.to_string()
                .contains("nao ficou apontando para o Clonezilla"),
            "{erro}"
        );
    }

    #[test]
    fn as_tres_pegando_a_entrada_legada_e_migrada_e_nao_duplicada() {
        // O caminho feliz das três, e é o de C-4: a entrada legada
        // `Clonezilla` vira `ARCA` **no lugar**, em vez de nascer uma segunda
        // ao lado. Duas entradas seriam duas formas de bootar no Clonezilla,
        // uma delas sem ninguém olhando (ADR-0017).
        let criada = criar_a_entrada_com(
            &entrada_com(
                firmware::LEGADA,
                "partition=X:",
                r"\EFI\Microsoft\Boot\bootmgfw.efi",
            ),
            &entrada_com(firmware::ARCA, "partition=R:", CAMINHO_DO_EFI),
        )
        .expect("as tres pegaram");

        assert!(criada.ja_existia, "a legada foi reusada, e nao duplicada");
        assert_eq!(criada.identificador, GUID_DA_ENTRADA);
    }

    // ─────────── C-15 e PR-6: o firmware lido antes, e a recusa que nao apaga a listagem ───────────

    #[test]
    fn a_entrada_pendurada_e_reusada_e_o_device_e_a_primeira_escrita() {
        // **O caso de 27/08/2026, de ponta a ponta.** A entrada `ARCA` esta na
        // listagem com `device unknown` — a particao para onde ela apontava foi
        // apagada — e o `bcdedit` sai com codigo 1 em todo `/enum`. O comando
        // tem de reusar a entrada e, antes de qualquer releitura, mandar o
        // `/set device` para a particao nova: e ele que devolve o codigo 0.
        let antes = format!(
            "{}{}",
            ordem_desta_mesa(),
            entrada_com(firmware::ARCA, "unknown", CAMINHO_DO_EFI)
        );
        let ferramenta = FirmwareDeMentira::novo()
            .respondendo(FWBOOTMGR, &ordem_desta_mesa())
            .respondendo(FIRMWARE, &antes)
            .respondendo(
                GUID_DA_ENTRADA,
                &entrada_com(firmware::ARCA, "partition=R:", CAMINHO_DO_EFI),
            )
            .listando_e_recusando_no_fim(1, DISPOSITIVO_INEXISTENTE);
        let registro = RegistroDoTeste::novo("c15-pendurada");

        let leitura =
            ler_o_firmware_antes(&ferramenta, &registro.0).expect("a entrada esta la: reusar pode");
        assert_eq!(leitura.codigo_da_recusa, Some(1));

        let criada = criar_a_entrada(&ferramenta, 'R', &leitura).expect("reusada e reapontada");
        assert!(criada.ja_existia);
        assert_eq!(criada.identificador, GUID_DA_ENTRADA);
        assert_eq!(criada.alvo, Alvo::ParticaoComLetra('R'));

        let executados = ferramenta.executados();
        assert_eq!(
            executados.first().map(Vec::as_slice),
            Some(&["/set", GUID_DA_ENTRADA, "device", "partition=R:"].map(String::from)[..]),
            "o `/set device` tem de ser a primeira escrita: {executados:?}"
        );
        assert!(
            !executados
                .iter()
                .any(|argumentos| argumentos.first().map(String::as_str) == Some("/copy")),
            "criou uma segunda entrada em vez de reusar: {executados:?}"
        );
    }

    #[test]
    fn sem_entrada_a_leitura_recusada_nao_deixa_criar() {
        // C-15 com C-4, na funcao que os dois comandos chamam: o `bcdedit`
        // listou e recusou, e nao ha `ARCA` nem `Clonezilla` na listagem.
        // Criar seria apostar que a listagem esta completa.
        let ferramenta = FirmwareDeMentira::novo()
            .respondendo(FIRMWARE, &ordem_desta_mesa())
            .listando_e_recusando_no_fim(1, DISPOSITIVO_INEXISTENTE);
        let registro = RegistroDoTeste::novo("c15-sem-entrada");

        let erro = ler_o_firmware_antes(&ferramenta, &registro.0).unwrap_err();

        assert!(
            matches!(erro, Erro::EntradaNaoNasceDeLeituraRecusada { codigo: 1 }),
            "{erro:?}"
        );
        assert!(ferramenta.executados().is_empty());
    }

    #[test]
    fn a_ordem_de_antes_e_a_lida_antes_do_apagar() {
        // A conferencia de C-5 em `tirar_da_ordem` compara com a ordem lida
        // **antes**, e nao com uma releitura de depois: o `prepare` nao le o
        // firmware entre o apagar e o reapontar. Uma entrada que sumisse da
        // ordem nesse intervalo apareceria aqui.
        let ordem_com_outra = ordem_desta_mesa().replace(
            "displayorder            {bootmgr}",
            "displayorder            {bootmgr}\r\n                        {outra}",
        );
        let antes = firmware::ler(&format!(
            "{ordem_com_outra}{}",
            entrada_com(firmware::ARCA, "partition=X:", CAMINHO_DO_EFI)
        ));
        assert_eq!(antes.ordem_permanente.len(), 2);

        let ferramenta = FirmwareDeMentira::novo()
            .respondendo(FWBOOTMGR, &ordem_desta_mesa())
            .respondendo(FIRMWARE, &ordem_desta_mesa())
            .respondendo(
                GUID_DA_ENTRADA,
                &entrada_com(firmware::ARCA, "partition=R:", CAMINHO_DO_EFI),
            );

        let erro = criar_a_entrada(&ferramenta, 'R', &antes)
            .expect_err("a `{outra}` sumiu da ordem entre a leitura de antes e a de depois");
        // WPC-698: aqui nada foi armado, e a tela nao fala em desarmar.
        assert!(
            matches!(
                erro,
                Erro::OrdemPermanenteAlterada {
                    durante: EscritaNoFirmware::CriarAEntrada,
                    ..
                }
            ),
            "{erro:?}"
        );
    }

    // ─────────── o `/copy` de ponta a ponta (WPC-664) ───────────
    //
    // Até a WPC-664 nenhum teste com duplos passava pelo `/copy`: o duplo
    // respondia texto vazio, e o único teste da criação era o de hardware da
    // E10. Com o `sondar` criando num computador novo, este passou a ser o
    // caminho comum, e o duplo aprendeu a fazer o que o `bcdedit` faz.

    /// Um firmware sem entrada do ARCA — só o `{bootmgr}` da captura deste
    /// computador —, com a ordem modelada e o `/copy` ensinado a criar
    /// `GUID_DA_ENTRADA`.
    fn firmware_sem_entrada() -> FirmwareDeMentira {
        FirmwareDeMentira::novo()
            .respondendo(
                FIRMWARE,
                &bloco_de_entrada(
                    BOOTMGR,
                    "Windows Boot Manager",
                    r"partition=\Device\HarddiskVolume1",
                    r"\EFI\Microsoft\Boot\bootmgfw.efi",
                ),
            )
            .modelando_o_fwbootmgr(&[BOOTMGR])
            .copiando_o_bootmgr_para(GUID_DA_ENTRADA)
    }

    #[test]
    fn sem_entrada_ela_nasce_do_copy_apontada_e_fora_da_ordem() {
        let ferramenta = firmware_sem_entrada();
        let registro = RegistroDoTeste::novo("copy");
        let antes = ler_o_firmware_antes(&ferramenta, &registro.0).expect("le");
        assert!(antes.entrada_do_arca().is_none());

        let criada = criar_a_entrada(&ferramenta, 'r', &antes).expect("cria");

        assert!(!criada.ja_existia);
        assert_eq!(criada.identificador, GUID_DA_ENTRADA);
        assert_eq!(criada.alvo, Alvo::ParticaoComLetra('R'));

        // O `/copy` a pôs na ordem — é o achado de 23/08 — e a releitura
        // mostra que ela saiu. A ordem volta a ser a de antes.
        assert!(criada.saiu_da_ordem, "o /copy pos a entrada na ordem");
        assert_eq!(ferramenta.ordem_permanente(), vec![BOOTMGR.to_string()]);
        assert_eq!(criada.ordem_sem_alvo, None);

        let relida = releitura(&ferramenta, GUID_DA_ENTRADA).expect("relida");
        assert_eq!(relida.descricao.as_deref(), Some(firmware::ARCA));
        assert_eq!(relida.caminho.as_deref(), Some(CAMINHO_DO_EFI));
        assert!(relida.aponta_para(&Alvo::ParticaoComLetra('R')));
    }

    #[test]
    fn um_copy_recusado_nao_escreve_mais_nada() {
        let ferramenta = firmware_sem_entrada().recusando_o_executar(Erro::FerramentaRecusou {
            ferramenta: "bcdedit",
            codigo: 1,
            saida: "Acesso negado.".to_string(),
        });
        let antes = firmware::ler(&ordem_desta_mesa());

        let erro = criar_a_entrada(&ferramenta, 'R', &antes).unwrap_err();

        assert!(
            matches!(erro, Erro::FerramentaRecusou { codigo: 1, .. }),
            "{erro:?}"
        );
        assert_eq!(
            ferramenta.executados().len(),
            1,
            "so o /copy foi tentado: {:?}",
            ferramenta.executados()
        );
    }

    #[test]
    fn um_copy_que_nao_diz_o_identificador_e_recusado() {
        // Sem `copiando_o_bootmgr_para`, o duplo responde ao `/copy` com texto
        // vazio: zero identificadores, e o ARCA nao sabe que entrada criou.
        let ferramenta = FirmwareDeMentira::novo().modelando_o_fwbootmgr(&[BOOTMGR]);
        let antes = firmware::ler(&ordem_desta_mesa());

        let erro = criar_a_entrada(&ferramenta, 'R', &antes).unwrap_err();

        assert!(
            matches!(erro, Erro::EntradaNaoFoiCriada { quantos: 0, .. }),
            "{erro:?}"
        );
    }

    #[test]
    fn a_entrada_nova_sai_da_ordem_mesmo_quando_a_releitura_recusa() {
        // Pego na revisao da WPC-664: o `/copy` poe a entrada na ordem, e a
        // retirada ficava depois das tres releituras. Uma recusa ali deixava
        // a entrada na ordem permanente — e no `sondar`, que nao reusa, nada
        // mais a tiraria.
        //
        // O `bcdedit` aqui e o de 25/08/2026: responde "êxito" ao `/set
        // device` e não escreve. Até 09/12/2026 (WPC-693) quem fazia isso era
        // um embrulho local deste módulo; passou para o duplo, que as bancadas
        // dos comandos também usam.
        let ferramenta = firmware_sem_entrada().respondendo_exito_sem_gravar_o_device();
        let antes = firmware::ler(&ordem_desta_mesa());

        let erro = criar_a_entrada(&ferramenta, 'R', &antes).unwrap_err();

        assert!(
            matches!(erro, Erro::AlvoDoFirmwareRecusado { .. }),
            "{erro:?}"
        );
        assert_eq!(ferramenta.ordem_permanente(), vec![BOOTMGR.to_string()]);
    }
}
