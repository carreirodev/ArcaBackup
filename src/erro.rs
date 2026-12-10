//! O erro do ARCA.
//!
//! Toda variante existe para produzir uma mensagem propria: nenhum desfecho
//! do ARCA e silencio (secao 5.5 do PRD). Erros de infraestrutura carregam a
//! operacao que falhou junto do motivo, porque "acesso negado" sozinho nao
//! diz a quem lê o que estava sendo tentado.

use std::path::PathBuf;

pub type Resultado<T> = std::result::Result<T, Erro>;

#[derive(Debug, thiserror::Error)]
pub enum Erro {
    /// B-2: o nome que o usuario digitou nao serve. A recusa carrega o motivo
    /// proprio — quem digitou um nome com acento precisa ouvir "acento", e
    /// nao "nome invalido".
    #[error("nome de imagem recusado: {0}")]
    NomeRecusado(crate::nome::Recusa),

    /// C-2: o porteiro da receita recusou, **antes** de qualquer gravacao.
    /// Este erro nunca chega depois de o `grub.cfg` ter sido tocado.
    #[error("receita recusada: {0}")]
    ReceitaRecusada(crate::receita::RecusaDaReceita),

    /// O pre-voo recusou a operacao **antes** de qualquer gravacao (B-3, B-4,
    /// C-10). Como o de C-2, este erro nunca chega depois de algo ter sido
    /// tocado.
    ///
    /// Sem prefixo desde a WPC-670 (08/12/2026): o pre-voo serve a mais de um
    /// comando, e "o pre-voo recusou" nomeava uma peca interna. O motivo
    /// sozinho ja diz o que houve.
    #[error("{0}")]
    PreVooRecusou(crate::prevoo::RecusaDoPreVoo),

    /// A restauracao foi recusada **antes** da confirmacao digitada, e portanto
    /// antes de qualquer escrita (R-1, R-2, R-3, R-7, R-9, L-2).
    ///
    /// Toda recusa desta familia acontece antes de o usuario digitar o nome da
    /// imagem: ninguem digita o nome inteiro de uma imagem para ouvir um nao
    /// depois — a mesma regra que a E7 aplicou ao disco de origem.
    #[error("restauracao recusada: {0}")]
    RestauracaoRecusada(crate::comandos::restore::RecusaDaRestauracao),

    /// V-1 e V-2 recusam antes de conferir nada e antes de armar nada: a
    /// imagem nao existe, e residuo (L-2), ou o `MD5SUMS` dela nao serve.
    #[error("verificacao recusada: {0}")]
    VerificacaoRecusada(crate::comandos::verify::RecusaDaVerificacao),

    /// V-1 conferiu e a imagem nao passou (S-5).
    ///
    /// **Nao e uma falha do comando** — ele fez exatamente o que se pediu, e a
    /// resposta e ruim. O erro existe pelo mesmo motivo que o `arca resultado`
    /// sai com codigo diferente de zero num desfecho ruim: quem chamou o ARCA
    /// de um script nao pode lê uma imagem reprovada como exito. A tela
    /// inteira ja foi impressa quando isto sobe, com cada arquivo que nao
    /// bateu.
    #[error(
        "a imagem `{nome}` foi reprovada: {quantos} arquivo(s) com erro, listados acima. Para ter uma imagem boa: arca backup <nome>"
    )]
    ImagemReprovada { nome: String, quantos: usize },

    /// `arca prepare` recusou o disco **antes** de escrever qualquer coisa
    /// (PR-4, PR-5).
    ///
    /// Como a de C-2 e a do pre-voo, esta recusa nunca chega depois de algo ter
    /// sido tocado — e aqui isso vale mais do que em qualquer outro comando,
    /// porque o que vem depois apaga um disco inteiro.
    #[error("preparacao recusada: {0}")]
    PreparacaoRecusada(crate::preparacao::RecusaDaPreparacao),

    /// O terceiro tempo de PR-4: o disco relido **não é** o do plano.
    ///
    /// O índice do Windows não é identidade — medido em 23/08/2026, quando o
    /// dispositivo desta mesa passou de disco 1 a disco 2 com um segundo SSD
    /// conectado. Entre imprimir o plano e escrever a tabela há uma pessoa
    /// lendo e digitando, e nesse intervalo cabe trocar um cabo.
    ///
    /// WPC-670, 08/12/2026: a tela diz so o que aconteceu e o que fazer; o
    /// porque mora aqui. "Nada foi apagado" fica porque a pessoa acabou de ver
    /// um plano que apaga um disco.
    #[error(
        "o disco {indice} nao e mais o `{modelo}` do plano. Nada foi apagado. Rode de novo: arca prepare"
    )]
    DiscoMudouEntreOPlanoEOSim { indice: u32, modelo: String },

    /// O disco foi particionado e a releitura não mostra a estrutura pedida
    /// (PR-5, defesa 7).
    #[error("{0}")]
    ParticionamentoDivergiu(crate::preparacao::Divergencia),

    /// PR-1: o pacote do Clonezilla não passou — ou, desde PR-7, não chegou a
    /// ser obtido. Ver `mensagem_do_pacote` para o prefixo.
    #[error("{}", mensagem_do_pacote(.0))]
    PacoteRecusado(crate::pacote::RecusaDoPacote),

    /// O `bcdedit /copy` respondeu e a resposta não trouxe **um**
    /// identificador.
    ///
    /// Zero é o `bcdedit` tendo recusado sem dizer; mais de um não diz qual
    /// vale, e escolher o errado apontaria o boot do computador para outro lugar.
    ///
    /// A resposta do `bcdedit` saiu da tela na WPC-670 (08/12/2026) e
    /// continua no `arca.log`, que registra o erro inteiro.
    #[error("a entrada de boot do ARCA nao foi criada. Rode o comando de novo")]
    EntradaNaoFoiCriada { quantos: usize, resposta: String },

    /// C-15 com C-4: o `bcdedit` listou o firmware mas saiu com codigo, e nao
    /// ha entrada do ARCA para reusar. Criar uma (`/copy`) sobre uma leitura
    /// que o `bcdedit` recusou e apostar que a listagem esta completa — e uma
    /// segunda entrada e exatamente o que C-4 proibe. A recusa acontece
    /// **antes** do ponto sem volta do `arca prepare` e antes da pergunta do
    /// `arca sondar`, e por isso custa so rodar de novo.
    ///
    /// O `bcdedit` fica na tela porque e a pessoa quem tem de roda-lo para
    /// ver o erro que ele da no fim da listagem.
    #[error(
        "as entradas de boot deste computador nao se deixaram ler (codigo {codigo}). Nada foi apagado. Rode `bcdedit /enum firmware` como administrador, corrija o erro do fim da listagem e rode o comando de novo"
    )]
    EntradaNaoNasceDeLeituraRecusada { codigo: i32 },

    /// C-3 sobre o `path` da entrada nova.
    #[error(
        "a entrada de boot do ARCA nao ficou apontando para o Clonezilla. Rode o comando de novo"
    )]
    CaminhoDoEfiRecusado {
        identificador: String,
        esperado: String,
        tem: String,
    },

    /// C-3 sobre a `description` da entrada — a terceira das três escritas, e a
    /// que ficou sem conferência até 25/08/2026.
    ///
    /// # Por que ela merece o mesmo tratamento que o `device`
    ///
    /// Porque é o **mesmo comando**, e o C-6 é sobre o comando e não sobre o
    /// campo: medido num Kingston DataTraveler Max, o `bcdedit /set` responde
    /// *"A operação foi concluída com êxito"*, código 0, e não escreve. Não
    /// havia razão para supor que só o `device` sofre disso — havia só o
    /// hábito de conferir aquele.
    ///
    /// O que ela protege é C-4: a `description` é o que migra a entrada legada
    /// `Clonezilla` para `ARCA`, e é **a identidade de uma entrada de firmware
    /// neste projeto** — `Leitura::entrada_do_arca` procura por ela, e não por
    /// um GUID guardado, porque o identificador nomeia o slot da NVRAM e o
    /// firmware o reescreve (ADR-0025).
    #[error("a entrada de boot do ARCA nao foi renomeada. Rode o comando de novo")]
    DescricaoDoFirmwareRecusada {
        identificador: String,
        esperado: String,
        tem: String,
    },

    /// A entrada continua na ordem permanente depois de mandada sair.
    ///
    /// `bcdedit /copy` a põe lá sozinho, e deixá-la é acrescentar um caminho
    /// permanente para bootar no dispositivo — o perigo que C-5 nomeia. Por
    /// isso a tela pede para tirar o dispositivo antes de religar. Dizia "o
    /// SSD" ate a WPC-694 (09/12/2026), como os outros dois erros que mandam
    /// tirar o dispositivo.
    #[error(
        "a entrada de boot do ARCA nao saiu da ordem de boot. Remova o dispositivo antes de religar e rode o comando de novo"
    )]
    EntradaContinuaNaOrdem {
        identificador: String,
        ordem: String,
    },

    /// A enumeracao de discos nao achou o disco onde o Windows mora, ou achou
    /// so o proprio dispositivo.
    ///
    /// Sem ele nao ha o que clonar, e nao ha como calcular o espaco de B-4.
    /// **Nao se supoe que e o disco 0**: num computador com dois discos isso
    /// daria a origem errada, e a origem errada e o que a receita nomeia.
    #[error("o disco do Windows nao foi encontrado, e sem ele nao ha o que copiar")]
    OrigemDesconhecida,

    /// O `estado.json` do `ARCABOOT` nao pode ser lido nem escrito sem
    /// adivinhacao.
    ///
    /// "Nao entendi o arquivo" nunca vira "nao ha job pendente": um
    /// dispositivo com job armado e estado corrompido continua armado, e
    /// tratar as duas coisas como iguais mandaria alguem reiniciar achando que
    /// nao ha nada esperando.
    ///
    /// A mensagem diz o que fazer, e nao so o que houve. Um `estado.json`
    /// ilegivel e o caso em que o ARCA menos pode agir sozinho — ele nao sabe
    /// qual job esta armado — e ao mesmo tempo aquele em que **o dispositivo
    /// pode estar armado**. Sem a instrucao, quem lê fica com um diagnostico e
    /// nenhuma saida, e a saida existe: `arca desarmar` nao consulta estado
    /// nenhum (C-1) e por isso funciona justamente aqui.
    #[error(
        "o job gravado no dispositivo nao se deixa ler: {0}. O dispositivo pode estar armado. Rode: arca desarmar"
    )]
    EstadoRecusado(crate::estado::RecusaDoEstado),

    /// A placa-mae deste computador nao informa numero unico, e sem ele o
    /// computador nao pode ser apresentado (WPC-663, ADR-0030).
    ///
    /// Recusa definitiva, e dita antes de qualquer pergunta: o numero e o que
    /// diz de qual computador cada sondagem e cada imagem sao, e um computador
    /// sem ele seria confundido com outro. Uma segunda forma de identifica-lo
    /// ficou para um issue proprio, se um computador assim aparecer.
    #[error("este computador nao pode usar o ARCA: {0}")]
    PlacaSemNumeroUnico(crate::computador::SemNumeroUnico),

    /// O `computador.txt` de um computador apresentado nao se deixa lê.
    ///
    /// Erro, e nao computador a menos: e ele que guarda o nome, e pular o
    /// arquivo deixaria aquele nome livre para outro computador.
    ///
    /// O caminho fica na tela porque e a pessoa quem vai abrir o arquivo.
    #[error(
        "o nome de um computador no dispositivo nao se deixa ler ({motivo}). Corrija {caminho}: o nome numa linha so, sem acento"
    )]
    ComputadorIlegivel { caminho: PathBuf, motivo: String },

    /// A lista dos computadores que devem devolver a ordem permanente nao se lê
    /// (WPC-668). So o ARCA a escreve, um numero de placa por linha.
    #[error(
        "a lista de ordens de boot a devolver tem uma linha que nao se entende ({motivo}). Corrija {caminho}: um numero de placa por linha"
    )]
    OrdemADevolverIlegivel { caminho: PathBuf, motivo: String },

    /// O `arca sondar` perguntou o nome do computador, nao havia sugestao
    /// valida, e nada foi digitado.
    #[error("nenhum nome foi dado a este computador. Rode de novo: arca sondar")]
    ComputadorSemNome,

    /// A fonte de entropia do Windows recusou. Sem selo nao se arma (C-11):
    /// um job sem selo e um job cujo desfecho ninguem consegue reclamar.
    #[error(
        "o Windows nao gerou o selo do job (codigo {estado:#010x}). Nada foi armado. Rode o comando de novo"
    )]
    EntropiaIndisponivel { estado: i32 },

    /// O `grub.cfg` do dispositivo nao pode ser desarmado sem adivinhacao.
    /// Como o de C-2, este erro chega **antes** da gravacao: um `grub.cfg`
    /// armado ainda boota, e um pela metade nao.
    #[error("o menu de boot do dispositivo nao foi alterado: {0}")]
    GrubRecusado(crate::grub::RecusaDoGrub),

    /// Nao ha de onde derivar o `menuentry` do ARCA. Chega **antes** de
    /// qualquer gravacao, como o de C-2.
    #[error("a receita nao pode ser montada: {0}")]
    MenuentryRecusado(crate::menuentry::RecusaDoMenuentry),

    /// C-4 sem nada a migrar: nao ha entrada `ARCA` nem a legada `Clonezilla`.
    ///
    /// Armar nao cria entrada de boot. Quem cria e o `arca prepare` e, desde a
    /// WPC-664, o `arca sondar` — e a recusa manda para o `sondar`, porque o
    /// caso comum dela e um dispositivo pronto conectado a um computador que
    /// nunca o viu, e o `prepare` comecaria apagando as imagens.
    ///
    /// "Sem apagar nada" fica na tela: quem conhece o `arca prepare` teme que
    /// criar a entrada apague as imagens.
    #[error(
        "este computador nao tem a entrada de boot do ARCA. Rode: arca sondar (cria a entrada sem apagar nada)"
    )]
    SemEntradaDeFirmware,

    /// C-4 com C-3: mandou-se renomear a entrada legada e a releitura mostra
    /// que ela continua com o nome antigo.
    #[error(
        "a entrada de boot `{de}` nao foi renomeada para `ARCA`. Nada foi armado. Rode o comando de novo"
    )]
    EntradaNaoMigrou {
        identificador: String,
        de: String,
        tem: String,
    },

    /// C-6: o `bcdedit` respondeu "êxito" e manteve o valor antigo do
    /// `device`. Quem revela e a releitura de C-3, e nao uma etiqueta.
    ///
    /// # O texto nao diz a causa, porque ninguem a sabe
    ///
    /// Ate 09/12/2026 (WPC-693) ele dizia "o que acontece com midia removivel.
    /// Este dispositivo so boota pelo menu do F12". As duas metades estavam
    /// erradas. A unica vez em que isto foi visto, em 25/08/2026, o disco era
    /// um Kingston DataTraveler Max, que o Windows chama de `External hard
    /// disk media` — e o mesmo pendrive, no mesmo `WPC`, foi aceito em
    /// 09/12/2026 (WPC-684). O que mudou entre as duas datas nao foi isolado.
    /// E o boot pelo menu do F12 nao e um modo de uso que o ARCA ofereca.
    ///
    /// O texto novo foi aprovado palavra por palavra, e e um so nos tres
    /// lugares em que sai: o fim do `arca prepare`, o `arca sondar` ao criar a
    /// entrada, e todo comando que arma. O que a pessoa pode fazer e o que ele
    /// diz: usar outro dispositivo.
    #[error(
        "a entrada de boot deste computador nao aceitou apontar para o dispositivo. Nada foi armado. Use outro dispositivo"
    )]
    AlvoDoFirmwareRecusado {
        identificador: String,
        esperado: String,
        tem: String,
    },

    /// C-3 do lado de armar: mandou-se marcar o boot unico e a releitura nao
    /// mostra a marca, ou mostra uma apontando para outra entrada.
    ///
    /// O dispositivo fica com receita gravada e o computador reinicia no Windows.
    /// O que este erro impede e o reinicio: um ARCA que reiniciasse aqui
    /// dispararia o reinicio sem saber se armou.
    #[error("o boot unico nao foi armado, e o computador nao foi reiniciado. Rode: arca desarmar")]
    BootUnicoNaoArmou { identificador: String, tem: String },

    /// A marca de boot unico pegou, e o identificador **deixou de nomear a
    /// entrada do ARCA**.
    ///
    /// # Por que isto e um erro proprio, e nao um caso do de cima
    ///
    /// Porque o de cima pergunta *"a marca aponta para o identificador que eu
    /// armei?"* e este pergunta *"o identificador que eu armei ainda e a
    /// entrada que eu queria?"* — e as duas perguntas se separaram por
    /// medicao, e nao por zelo.
    ///
    /// **Medido em 25/08/2026:** o
    /// `{31cc955f-a0ae-11f1-8a54-806e6f6e6963}` era `UEFI:CD/DVD Drive`, sem
    /// `device`, e depois de um boot o **mesmo GUID** era outra entrada, com
    /// `device partition=E:`. O identificador nomeia o *slot* `Boot####` da
    /// NVRAM, e o firmware reescreve os slots.
    ///
    /// Sem esta conferencia, um slot que trocasse de dono entre a leitura e a
    /// escrita faria o ARCA armar **outra entrada**, ver o proprio GUID no
    /// `bootsequence`, e relatar exito — com o computador reiniciando para o
    /// lugar errado. E exatamente o modo de falha que o comentario de
    /// `marcar_o_boot_unico` ja nomeava, e contra o qual o GUID sozinho nao
    /// bastava.
    ///
    /// Que isso aconteca **dentro de uma sessao**, sem reinicio, nao foi
    /// medido — nas seis releituras do marco nada mudou. A defesa existe
    /// porque custa uma comparacao de texto e o modo de falha e o pior que
    /// este comando tem.
    #[error(
        "o boot unico ficou apontando para `{descricao}`, e nao para o ARCA. O computador nao foi reiniciado. Rode: arca desarmar"
    )]
    BootUnicoApontaParaOutra {
        identificador: String,
        descricao: String,
    },

    /// O nome do disco de origem nao foi determinado, e armar exige um.
    ///
    /// **Nao ha caminho de "digite voce"**, e isso e decisao e nao omissao:
    /// um nome de disco do Linux digitado do lado Windows nao tem contra o
    /// que ser conferido, e a receita que o nomeia e destrutiva na E9. O
    /// oraculo e um `blkdev.list` (§4.5).
    ///
    /// **A saida mudou na E12**, e a mensagem mudou com ela: ate a E11 ela
    /// mandava fazer o primeiro backup pelo menu do Clonezilla, que era o que
    /// existia — e que e exatamente aquilo que este app existe para nao
    /// precisar. `arca sondar` produz o mesmo arquivo num reinicio, sem imagem
    /// nenhuma. **O `porque` ja diz isso quando sondar resolve**, e por isso a
    /// frase fixa nao repete: cada recusa de [`crate::blkdev::SemNome`] diz a
    /// saida dela, e `ModeloAmbiguo` nao tem essa.
    #[error("o disco de origem nao foi identificado: {porque}")]
    DiscoDeOrigemPorDeterminar { porque: String },

    /// A linha do disco de origem traz um sistema de arquivos no disco
    /// inteiro, e nao numa particao: uma sobra de outro sistema (WPC-673).
    ///
    /// No `CARR`, em 07/12/2026, um `zfs_member` que um Linux deixou fez o
    /// Clonezilla tratar o disco como particao: parou duas vezes pedindo Enter
    /// apesar do `-batch`, nao salvou a tabela de particao, e a imagem saiu
    /// reprovada. O ARCA nao arma um backup que sairia assim.
    ///
    /// Ate a WPC-677 a mensagem nao ensinava a tirar: ninguem tinha medido um
    /// jeito que nao tocasse no Windows (decisao do usuario, 07/12/2026). O
    /// `wipefs` medido a mao no `CARR` virou o `arca clean`, e a mensagem o
    /// manda quando a sobra e a que ele tira ([`crate::limpeza::como_tirar`]).
    #[error(
        "o disco {disco} tem uma sobra de outro sistema ({sobra}), e com ela a imagem sairia reprovada. {}",
        crate::limpeza::como_tirar(sobra)
    )]
    SobraNoDiscoDeOrigem { disco: String, sobra: String },

    /// O `arca clean` num computador apresentado cuja sondagem nao deixou
    /// `blkdev.list` (LP-2, WPC-677). A sobra que se tira e a que a lista de
    /// agora mostra, e sem lista nao ha o que mostrar.
    #[error("nao ha lista de discos deste computador no dispositivo. Rode: arca sondar")]
    LimpezaSemSondagem,

    /// O `arca clean` sobre um disco sem sobra, ou com uma que ele nao sabe
    /// tirar (LP-2, WPC-677). Nada e armado.
    #[error("{0}. Nada foi armado")]
    NadaATirar(crate::limpeza::NadaATirar),

    /// S-2: a confirmacao digitada nao bate com o nome da imagem.
    ///
    /// Serve ao backup, a restauracao e ao preparo; a garantia cobre os dois
    /// medos de quem acabou de ver um plano: o disco apagado e o job armado.
    #[error(
        "a confirmacao nao bate: era `{esperado}` e veio `{digitado}`. Nada foi apagado nem armado"
    )]
    ConfirmacaoNaoBate { esperado: String, digitado: String },

    /// S-5: o backup terminou e alguma parte dele nao deu certo.
    ///
    /// Falha parcial e falha total. A saida do §5.4 ja foi impressa inteira
    /// quando este erro sobe — ele existe para o codigo de saida, e para que
    /// quem chamou o ARCA de um script nao leia um desfecho ruim como exito.
    #[error("{0}")]
    OperacaoNaoConcluida(String),

    /// C-3 na pratica: mandou-se apagar a marca de boot unico, e a releitura
    /// mostra que ela continua la. O sucesso do `bcdedit` nunca foi prova; a
    /// releitura e, e ela reprovou.
    #[error(
        "o boot unico continua armado. Remova o dispositivo antes de reiniciar e confira com: arca status"
    )]
    BootUnicoPersistente { entradas: String },

    /// O `bcdedit` respondeu, e a resposta nao tinha o que se foi buscar.
    ///
    /// Distinta de [`Erro::FerramentaRecusou`], que e a ferramenta dizendo
    /// nao. Aqui ela disse sim e devolveu algo que o parser nao reconheceu — e
    /// `crate::firmware::ler` nunca falha, entao isso chegaria como leitura
    /// vazia. Numa **exibicao**, leitura vazia e so uma tela vazia; numa
    /// releitura de C-3, seria o ARCA concluindo que a marca de boot unico
    /// sumiu porque nao conseguiu ver marca nenhuma.
    #[error(
        "as entradas de boot deste computador nao se deixaram ler. Antes de reiniciar, rode: arca status"
    )]
    FirmwareIlegivel { alvo: &'static str },

    /// C-5: a ordem permanente de boot mudou durante uma escrita no firmware
    /// que nao tem nada que ver com ela.
    ///
    /// Ate a WPC-698 (10/12/2026) o texto dizia "durante o desarmar" nas tres
    /// escritas que conferem a ordem, e so uma delas desarma. A do armar e a
    /// que custava: quando ela recusa, o `grub.cfg` e o boot unico ja estao
    /// gravados, e quem lia "desarmar" nao ficava sabendo que o proximo
    /// reinicio roda a receita. O texto de cada escrita esta em
    /// `mensagem_da_ordem_alterada`.
    #[error("{}", mensagem_da_ordem_alterada(.durante))]
    OrdemPermanenteAlterada {
        durante: EscritaNoFirmware,
        antes: String,
        depois: String,
    },

    /// C-13: mandou-se pôr o `{bootmgr}` no topo da ordem permanente, e a
    /// releitura mostra outra coisa em primeiro.
    ///
    /// E o modo de falha medido do `bcdedit` desde a E2 — responder "êxito"
    /// sem ter escrito —, e por isso quem responde e sempre o `/enum` (C-3).
    /// A consequencia de deixar passar e concreta: quem lesse a tela acharia
    /// que o computador volta ao Windows, e ela continuaria bootando no
    /// dispositivo a cada reinicio.
    #[error(
        "o Windows nao voltou para o topo da ordem de boot. Remova o dispositivo antes de religar"
    )]
    OrdemNaoDevolvida { ordem: String },

    /// O UAC foi recusado ou fechado. Nao e falha do ARCA, e uma decisao do
    /// usuario, e merece mensagem propria.
    #[error(
        "o ARCA precisa de permissao de administrador. Rode de novo e aceite o pedido do Windows"
    )]
    ElevacaoRecusada,

    #[error("nao foi possivel pedir permissao de administrador: {0}")]
    FalhaAoElevar(String),

    #[error("nao foi possivel achar o proprio arca.exe: {0}")]
    ExecutavelDesconhecido(std::io::Error),

    #[error("{operacao} falhou em {caminho}: {origem}")]
    Arquivo {
        operacao: &'static str,
        caminho: PathBuf,
        #[source]
        origem: std::io::Error,
    },

    #[error("{ferramenta} falhou: {origem}")]
    Ferramenta {
        ferramenta: &'static str,
        #[source]
        origem: std::io::Error,
    },

    /// A ferramenta rodou e recusou o pedido. Distinta de [`Erro::Ferramenta`],
    /// que e nao ter conseguido roda-la.
    ///
    /// Existe porque o `bcdedit` escreve "Acesso negado" na **saida padrao** e
    /// sai com codigo 1: quem so lesse o texto acharia que leu uma
    /// configuracao de boot vazia, e concluiria que nao ha entrada `ARCA`
    /// onde na verdade nao houve permissao para olhar.
    #[error("{ferramenta} recusou (codigo {codigo}): {saida}")]
    FerramentaRecusou {
        ferramenta: &'static str,
        codigo: i32,
        saida: String,
    },

    /// A ferramenta saiu com exito e respondeu, e o que ela respondeu nao e o
    /// que o leitor do ARCA conhece. Distinta de [`Erro::FerramentaRecusou`]:
    /// ali quem disse nao foi a ferramenta, e ha um codigo de saida a mostrar;
    /// aqui quem diz nao e o ARCA.
    ///
    /// Os leitores das respostas do PowerShell devolviam `FerramentaRecusou`
    /// com `codigo: 0` ate 10/12/2026 (WPC-704), e a tela dizia "powershell
    /// recusou (codigo 0)" — uma recusa que nao aconteceu, com o codigo do
    /// exito. O `motivo` ja diz o que nao se entendeu e o que se perde sem
    /// isso, e a tela o mostra sozinho.
    #[error("{motivo}")]
    RespostaNaoEntendida {
        ferramenta: &'static str,
        motivo: String,
    },

    #[error("nao foi possivel saber se o ARCA roda como administrador: {0}")]
    ElevacaoIndeterminada(String),

    /// Nenhum volume respondeu com o rotulo `ARCAVAULT`, e ha duas razoes
    /// possiveis para isso — a mensagem nomeia as duas, como C-12 exige do
    /// desfecho ausente. Um volume que existe mas nao responde a consulta
    /// (bloqueado pelo BitLocker, ainda montando) some da enumeracao do mesmo
    /// jeito que um dispositivo desconectado, e dizer so "conecte o
    /// dispositivo" mandaria o usuario conectar o que ja esta na mesa.
    #[error(
        "nenhum dispositivo ARCA encontrado. Conecte-o; se ja esta conectado, desbloqueie o BitLocker ou espere montar"
    )]
    DispositivoAusente,

    /// C-10. Mais de um `ARCAVAULT` torna o destino ambiguo, e e por rotulo
    /// que a receita resolve o destino (S-3). Mais de um volume de boot —
    /// `ARCABOOT` ou `ARCA-<texto>`, iguais ou nao (C-16) — deixa a receita e
    /// o estado do job com dois lugares para ir.
    ///
    /// **A mensagem nomeia as letras desde a E10**, e a razao e que o caso
    /// deixou de ser raro: `arca prepare` cria um dispositivo, e um comando
    /// bem-sucedido deixa dois conectados por definicao. A partir dai todo
    /// comando cai aqui — inclusive o `arca status`, que e o que alguem
    /// rodaria para entender o que esta acontecendo.
    ///
    /// `rotulo` continua no erro, e fora da tela, para os testes e o registro
    /// saberem qual dos dois rotulos se repetiu.
    #[error(
        "{}",
        mensagem_de_dispositivos_demais(.quantos, .onde, .volumes_de_boot)
    )]
    DispositivosDemais {
        rotulo: &'static str,
        quantos: usize,

        /// As letras dos volumes achados, para quem lê saber **quais**
        /// desconectar. `Desconecte os demais` sem dizer quais empurra a
        /// pergunta de volta para quem não tem como respondê-la.
        onde: String,

        /// A letra e o rotulo de cada volume de boot conectado, como `R:
        /// ARCA-CASA, S: ARCABOOT` — so quando algum deles tem nome (C-16).
        /// Sem nome, as letras de `onde` sao tudo o que ha para dizer.
        volumes_de_boot: Option<String>,
    },

    #[error("o volume {rotulo} nao tem letra. Atribua uma no Gerenciamento de Disco")]
    VolumeSemLetra { rotulo: &'static str },

    #[error("o dispositivo conectado nao tem a particao {rotulo}")]
    ParticaoAusente { rotulo: &'static str },
}

impl Erro {
    /// Se este erro e "o arquivo nao esta la", e nao "nao consegui olhar".
    ///
    /// # Por que isto existe em vez de um `existe()` antes da leitura
    ///
    /// O `Arquivos::existe`, que a porta teve ate 10/12/2026 (WPC-704), devolvia
    /// `bool`, e um `bool` nao tem como dizer "nao sei": `Path::exists` transforma **qualquer** falha de
    /// I/O em `false`. Quem perguntasse antes de lê para separar "nao ha
    /// desfecho" de "nao consegui lê o desfecho" estaria fazendo a pergunta a
    /// quem ja confundiu as duas — um `arca-fim.txt` num volume com problema
    /// de leitura sairia como "o boot nao aconteceu", e quem lesse concluiria
    /// que o backup nunca rodou.
    ///
    /// A saida e nao perguntar: tenta-se a leitura, e o `ErrorKind` que volta
    /// diz qual dos dois casos e. E mais preciso, e nao ha janela entre a
    /// pergunta e a leitura.
    pub fn e_arquivo_ausente(&self) -> bool {
        matches!(
            self,
            Erro::Arquivo { origem, .. } if origem.kind() == std::io::ErrorKind::NotFound
        )
    }

    /// O que o sistema respondeu, sem a operacao e o caminho que a mensagem
    /// inteira de [`Erro::Arquivo`] traz.
    ///
    /// Serve as telas que ja nomeiam o caminho e poem o motivo entre
    /// parenteses: a linha do `arca verify` e a recusa do pre-voo do `arca
    /// prepare` que dizem "nao deu para saber se ... esta la" (WPC-68). Repetir
    /// o caminho dentro dos parenteses so alongaria uma linha que ja e longa.
    pub fn motivo(&self) -> String {
        match self {
            Erro::Arquivo { origem, .. } => origem.to_string(),
            outro => outro.to_string(),
        }
    }

    /// Codigo de saida do processo. `2` para uso incorreto e recusa de
    /// elevacao — o mesmo que o clap usa —, `1` para o resto.
    pub fn codigo_de_saida(&self) -> u8 {
        match self {
            // Nome recusado e uso incorreto, como o `clap` o entende: quem
            // chamou o ARCA de um script precisa distinguir "voce digitou um
            // nome invalido" de "alguma coisa falhou".
            Erro::ElevacaoRecusada | Erro::NomeRecusado(_) => 2,
            _ => 1,
        }
    }
}

/// O texto de [`Erro::DispositivosDemais`], nos tres casos de C-10.
///
/// WPC-670, 08/12/2026: a tela diz so o que aconteceu e o que fazer; o porque
/// mora aqui. O ARCA opera um dispositivo por vez porque a receita resolve o
/// destino pelo rotulo `ARCAVAULT`, e porque a receita e o estado do job sao
/// gravados no volume de boot (C-16) — com dois de qualquer um, nao ha como
/// saber qual e o do dispositivo.
///
/// O que a tela mostra para escolher qual desconectar e o nome dos volumes de
/// boot quando algum tem nome: os dois `ARCAVAULT` sao iguais no Explorer, e
/// o nome e o que os distingue. Sem nome, sobram as letras. O "se voce acabou
/// de preparar um dispositivo" saiu: previa um caso que pode nao estar
/// acontecendo.
fn mensagem_de_dispositivos_demais(
    quantos: &usize,
    onde: &str,
    volumes_de_boot: &Option<String>,
) -> String {
    let quais = volumes_de_boot.as_deref().unwrap_or(onde);
    format!(
        "ha {quantos} dispositivos ARCA conectados ({quais}). Desconecte os que nao vai usar e rode de novo"
    )
}

/// A escrita no firmware durante a qual a ordem permanente mudou (C-5).
///
/// Cada uma deixa o dispositivo num estado diferente quando a conferencia
/// recusa, e a tela diz o que fazer a partir dele.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EscritaNoFirmware {
    /// A marca de boot unico, a ultima das tres gravacoes do armar.
    Armar,
    /// A entrada de boot do ARCA saindo da ordem, no `arca prepare` e no
    /// `arca sondar`, antes de qualquer armar.
    CriarAEntrada,
    /// A marca de boot unico sendo apagada.
    Desarmar,
}

/// O texto de [`Erro::OrdemPermanenteAlterada`], que segue o das recusas
/// vizinhas de cada escrita (WPC-698, 10/12/2026).
///
/// No armar, o `estado.json` e o `grub.cfg` ja foram gravados e o boot unico
/// ja foi pedido quando a releitura mostra a ordem mudada: o texto diz que o
/// dispositivo ficou armado e manda desarmar, como o de
/// [`Erro::BootUnicoNaoArmou`]. Ao criar a entrada nada foi armado ainda, como
/// diz o de [`Erro::AlvoDoFirmwareRecusado`], que sai do mesmo lugar. Os tres
/// textos deixam a ordem de antes e a de depois para o `arca.log`, que
/// registra a forma de depuracao do erro.
fn mensagem_da_ordem_alterada(durante: &EscritaNoFirmware) -> &'static str {
    match durante {
        EscritaNoFirmware::Armar => {
            "a ordem de boot do computador mudou ao armar, e o computador nao foi reiniciado. O dispositivo ficou armado. Rode: arca desarmar"
        }
        EscritaNoFirmware::CriarAEntrada => {
            "a ordem de boot do computador mudou ao criar a entrada de boot do ARCA. Nada foi armado. Confira com: arca status"
        }
        EscritaNoFirmware::Desarmar => {
            "a ordem de boot do computador mudou durante o desarmar. Confira com: arca status"
        }
    }
}

/// A recusa do pacote como o `erro:` a mostra.
///
/// As de PR-1 e PR-2 dizem por que o pacote nao serve, e o prefixo diz que ele
/// foi recusado. As de PR-7 nao falam de um pacote recusado — nenhuma fonte o
/// entregou, ou nao ha onde guarda-lo —, e o texto delas, aprovado em
/// 04/10/2026 (WPC-134), vai inteiro, sem uma primeira linha que dissesse
/// "recusado" e "Clonezilla" duas vezes.
fn mensagem_do_pacote(recusa: &crate::pacote::RecusaDoPacote) -> String {
    use crate::pacote::RecusaDoPacote::{FaltaEspaco, NaoDeuParaGuardar, NenhumaFonteEntregou};

    match recusa {
        NenhumaFonteEntregou { .. } | NaoDeuParaGuardar { .. } | FaltaEspaco { .. } => {
            recusa.to_string()
        }
        _ => format!("pacote do Clonezilla recusado: {recusa}"),
    }
}

pub fn erro_de_arquivo(
    operacao: &'static str,
    caminho: impl Into<PathBuf>,
) -> impl FnOnce(std::io::Error) -> Erro {
    let caminho = caminho.into();
    move |origem| Erro::Arquivo {
        operacao,
        caminho,
        origem,
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    /// WPC-670 (08/12/2026): nenhum texto de `#[error]` leva identificador de
    /// regra, nem caixa alta de enfase. Os IDs continuam nos comentarios, que
    /// sao onde quem le o codigo os procura.
    #[test]
    fn nenhuma_mensagem_de_erro_traz_identificador_de_regra() {
        let fonte = include_str!("erro.rs");
        let mut dentro = false;
        let mut mensagens = Vec::new();
        for linha in fonte.lines().map(str::trim) {
            if linha.starts_with("#[error(") {
                dentro = true;
            }
            if dentro {
                mensagens.push(linha);
            }
            if dentro && linha.ends_with(")]") {
                dentro = false;
            }
        }
        assert!(mensagens.len() > 40, "o varredor nao achou as mensagens");

        for mensagem in mensagens {
            for proibido in [
                "(B-", "(C-", "(S-", "(R-", "(V-", "(L-", "(PR-", "(SD-", "§", "ADR-", "WPC-",
                "NAO ",
            ] {
                assert!(
                    !mensagem.contains(proibido),
                    "`{proibido}` numa mensagem de erro: {mensagem}"
                );
            }
        }
    }

    #[test]
    fn a_recusa_de_dois_dispositivos_diz_quais_e_o_que_fazer() {
        let erro = Erro::DispositivosDemais {
            rotulo: crate::dispositivo::ARCAVAULT,
            quantos: 2,
            onde: "E:, F:".to_string(),
            volumes_de_boot: None,
        };
        assert_eq!(
            erro.to_string(),
            "ha 2 dispositivos ARCA conectados (E:, F:). Desconecte os que nao vai usar e rode \
             de novo"
        );
    }

    #[test]
    fn a_entrada_que_nao_aceitou_o_dispositivo_diz_o_texto_aprovado() {
        // O texto foi aprovado palavra por palavra em 09/12/2026 (WPC-693), e
        // sai com `erro: ` na frente, que e como o `main` imprime toda falha.
        // O anterior dava a midia removivel como causa e mandava para o menu
        // do F12: a causa ninguem sabe, e o modo F12 ficou fora do mapa.
        let erro = Erro::AlvoDoFirmwareRecusado {
            identificador: "{2b7e1d44-93c0-11f1-8a12-5c879c3e0a61}".to_string(),
            esperado: "partition=R:".to_string(),
            tem: r"partition=\Device\HarddiskVolume1".to_string(),
        };

        assert_eq!(
            format!("erro: {erro}"),
            "erro: a entrada de boot deste computador nao aceitou apontar para o dispositivo. \
             Nada foi armado. Use outro dispositivo"
        );
    }

    #[test]
    fn os_erros_que_mandam_tirar_o_dispositivo_dizem_o_texto_aprovado() {
        // Os tres textos foram aprovados palavra por palavra em 09/12/2026
        // (WPC-694). Diziam "Remova o SSD", e com um pendrive na mao a palavra
        // estava errada.
        let entrada = Erro::EntradaContinuaNaOrdem {
            identificador: "{f4057bd0-65a4-11f1-b0f1-aa4ed9bd2b34}".to_string(),
            ordem: "{f4057bd0-65a4-11f1-b0f1-aa4ed9bd2b34}, {bootmgr}".to_string(),
        };
        let boot_unico = Erro::BootUnicoPersistente {
            entradas: "{f4057bd0-65a4-11f1-b0f1-aa4ed9bd2b34}".to_string(),
        };
        let ordem = Erro::OrdemNaoDevolvida {
            ordem: "{f4057bd0-65a4-11f1-b0f1-aa4ed9bd2b34}, {bootmgr}".to_string(),
        };

        assert_eq!(
            entrada.to_string(),
            "a entrada de boot do ARCA nao saiu da ordem de boot. Remova o dispositivo antes \
             de religar e rode o comando de novo"
        );
        assert_eq!(
            boot_unico.to_string(),
            "o boot unico continua armado. Remova o dispositivo antes de reiniciar e confira \
             com: arca status"
        );
        assert_eq!(
            ordem.to_string(),
            "o Windows nao voltou para o topo da ordem de boot. Remova o dispositivo antes de \
             religar"
        );
    }

    #[test]
    fn a_ordem_que_mudou_diz_o_que_ficou_de_cada_escrita() {
        // WPC-698 (10/12/2026): as tres escritas no firmware diziam "durante o
        // desarmar", e duas delas nao desarmam. No armar o texto escondia o
        // pior: o `grub.cfg` e o boot unico ja estavam gravados, e o proximo
        // reinicio rodaria a receita. Os textos seguem os das recusas vizinhas
        // de cada escrita.
        let ordem = |durante| Erro::OrdemPermanenteAlterada {
            durante,
            antes: "{bootmgr}, {outra}".to_string(),
            depois: "{bootmgr}".to_string(),
        };

        assert_eq!(
            ordem(EscritaNoFirmware::Armar).to_string(),
            "a ordem de boot do computador mudou ao armar, e o computador nao foi reiniciado. \
             O dispositivo ficou armado. Rode: arca desarmar"
        );
        assert_eq!(
            ordem(EscritaNoFirmware::CriarAEntrada).to_string(),
            "a ordem de boot do computador mudou ao criar a entrada de boot do ARCA. Nada foi \
             armado. Confira com: arca status"
        );
        assert_eq!(
            ordem(EscritaNoFirmware::Desarmar).to_string(),
            "a ordem de boot do computador mudou durante o desarmar. Confira com: arca status"
        );
    }

    #[test]
    fn o_estado_ilegivel_manda_desarmar() {
        let erro = Erro::EstadoRecusado(crate::estado::RecusaDoEstado::Truncado);
        let mensagem = erro.to_string();
        assert!(mensagem.contains("pode estar armado"), "{mensagem}");
        assert!(mensagem.ends_with("Rode: arca desarmar"), "{mensagem}");
    }
}
