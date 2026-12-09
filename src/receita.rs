//! A receita, e o porteiro que a valida antes de qualquer gravacao (C-2).
//!
//! A receita e a string que o Clonezilla executa sozinho no boot desatendido.
//! Ela mora dentro de tres aninhamentos, e cada um deles tem uma forma de ser
//! quebrado:
//!
//! ```text
//! $linux_cmd ... ocs_live_run="bash -c '<a receita mora aqui>'" ...
//!                             ^^^^^^^^^^                     ^^
//!                             |         |                     |
//!                             |         aspa simples          aspa dupla
//!                             a linha do grub.cfg
//! ```
//!
//! Uma aspa simples na receita fecha o `bash -c`. Uma aspa dupla fecha o
//! `ocs_live_run`. Um pipe invalida a string inteira: o Clonezilla a descarta
//! e abre o menu interativo, sem executar nada e sem avisar (§3.2 do PRD) —
//! que e indistinguivel de "o boot nao funcionou".
//!
//! # O que aqui e transcricao e o que aqui e codigo novo
//!
//! Tres receitas rodaram em hardware e estao preservadas em
//! `recursos/capturas/` (ver `PROVENIENCIA.md`). Elas sao o original de uma
//! parte disto, e de outra parte **nao ha original nenhum**. A diferenca esta
//! marcada em cada constante e cobrada nos testes:
//!
//! | Parte | Origem |
//! |---|---|
//! | As flags do `ocs-sr`, na ordem | Transcrito das tres capturas |
//! | O `ocs-chkimg` com saida redirecionada | Transcrito de `ARCA-TESTE-03` |
//! | `ocs_repository`, `locales`, `keyboard-layouts`, `ocs_live_batch` | Transcrito das tres |
//! | A forma `bash -c '...'` com `;` entre os passos | Transcrito das tres |
//! | O `if/then/else` de R-5 | **Codigo novo** — nenhuma receita real o usou |
//! | O `arca-fim.txt`, o selo, o `ARCA_FIM` | **Codigo novo** — nenhuma receita real o escreveu |
//! | O `ARCA_VEREDITO=` no `arca-check.log` | **Codigo novo** — ver ADR-0003 |
//! | O `lsblk` da sondagem, e o `ARCA_PROBE=` | **Codigo novo** — ver `montar_sondagem` |
//! | As flags do `lsblk` | **Reconstrucao**, e ha uma terceira coluna para isso — ver `FLAGS_DE_SONDAGEM` |
//! | As duas travas de S-7, o `cd`, o `dmidecode`, o `arca-placa.txt` | **Codigo novo** (WPC-675) — rodou em hardware no WPC-676, em 08/12/2026; ver `envolver_nas_travas` |
//! | O `reboot; exit` depois do miolo, menos no backup | **Codigo novo** (WPC-671) — nao rodou em hardware; ver `envolver_nas_travas` |
//! | O `wipefs` da limpeza | **Rodou a mao** (WPC-677), e nunca dentro de uma receita — ver `montar_limpeza` |
//!
//! A terceira procedencia nasceu na etapa E12, e ela nao e nenhuma das duas
//! anteriores: das outras receitas se tem a **linha de comando** que rodou; da
//! sondagem se tem o **resultado** que se quer reproduzir, e a linha e
//! reconstruida a partir dele.
//!
//! O `ARCA_RESTORE=OK` que existe no dispositivo, e o `ARCA_VEREDITO=APROVADA`
//! que o ADR-0003 encontrou, **nao saem de receita nenhuma**: sairam do
//! trabalho manual de validacao em volta dela. Sao a forma que se quer, e nao
//! evidencia de que ela ja rodou.

// Os dois nomes de arquivo que a receita **escreve** e outro modulo **lê**:
// a pasta de logs de [`crate::dispositivo`] e o `arca-check.log` de
// [`crate::imagens`]. Importados em vez de repetidos, para que mudar um nome
// mude os dois lados de uma vez.
use crate::computador::NumeroDaPlaca;
use crate::dispositivo::ARCA_LOGS;
use crate::imagens::CHECK_LOG;
use crate::nome::Nome;
use std::fmt;

/// Onde o Clonezilla monta o `ARCAVAULT`. Nao e escolha: e o ponto de
/// montagem do proprio Clonezilla, e todo caminho da receita parte dele.
const PARTIMAG: &str = "/home/partimag";

/// O arquivo do desfecho (§4.3, C-11, S-4).
///
/// Publico porque quem **escreve** este arquivo e a receita, deste lado do
/// reinicio, e quem o lê e [`crate::desfecho`], do outro. Um nome so, num
/// lugar so — o mesmo motivo de [`crate::imagens::CHECK_LOG`] ser publico.
pub const ARCA_FIM: &str = "arca-fim.txt";

/// O marcador que abre o `arca-fim.txt` e carrega o selo (§4.3, C-11).
///
/// Publico pela mesma razao: a receita escreve `ARCA_SELO=<selo>` na primeira
/// linha, e [`crate::desfecho`] lê de la. Mudar o marcador aqui muda os dois
/// lados de uma vez.
pub const MARCA_DO_SELO: &str = "ARCA_SELO=";

/// A linha que separa um desfecho completo de um truncado por desligamento no
/// meio (§5.5).
pub const MARCA_DO_FIM: &str = "ARCA_FIM";

/// A linha que a trava 2 de S-7 escreve no `arca-fim.txt` quando a receita
/// deu boot noutro computador, e nao no que a armou (WPC-675).
///
/// Publica pela razao de [`MARCA_DO_SELO`]: a receita a escreve, e
/// [`crate::desfecho`] a lê do outro lado do reinicio.
pub const MARCA_DE_OUTRO_COMPUTADOR: &str = "ARCA_COMPUTADOR=OUTRO";

/// O arquivo em que a receita grava o numero da placa do computador em que
/// deu boot, ao lado do `arca-fim.txt` (WPC-675).
///
/// E a saida do `dmidecode -s system-uuid`, e e dele que o `arca resultado`
/// tira o nome do computador para a tela quando a trava 2 recusa. Carrega o
/// numero da placa: nunca vai para `recursos/capturas/` sem a troca da
/// decisao de 07/12/2026.
pub const ARCA_PLACA: &str = "arca-placa.txt";

/// A linha que a trava 1 de S-7 mostra na tela do Clonezilla. Texto do
/// WPC-675, mantido inteiro na decisao de 08/12/2026, que baixou o limite do
/// nome de imagem para ele caber.
const FRASE_JA_RODOU: &str =
    "ARCA: este job ja rodou e nada foi feito agora. Rode arca resultado no Windows.";

/// A linha que a trava 2 de S-7 mostra na tela do Clonezilla (WPC-675).
const FRASE_OUTRO_COMPUTADOR: &str =
    "ARCA: este job foi armado noutro computador e nada foi feito neste.";

/// As flags de B-8, **na ordem em que rodaram** nas duas capturas de backup.
///
/// Transcrito de `recursos/capturas/grub-backup-arca-teste-02.cfg` e
/// `grub-backup-arca-teste-03.cfg`, que trazem a mesma sequencia.
///
/// # Tres divergencias com o B-8 publicado, e por que a captura ganha
///
/// B-8 pedia `-batch -q2 -j2 -z9p -i 4096 -gm -sfsck -senc -scs`. O hardware
/// rodou outra coisa:
///
/// - **`-batch` no fim, e nao no comeco.** So a posicao muda; o efeito, nao.
///   Fica onde rodou. O help desta versao do `ocs-sr` explica por que e
///   `-batch` e nao `-b`: *"You have to use '-batch' instead of '-b' when you
///   want to use it in the boot parameters. Otherwise the program init on
///   system will honor '-b', too."* Fecha P-15.
/// - **`-p true` presente, e B-8 nao o listava.** Nao e enfeite: o help diz
///   que o padrao de `-p|--postaction` e **`reboot`**. Sem `-p true` o
///   `ocs-sr` reiniciaria a maquina assim que terminasse de gravar, e o
///   `ocs-chkimg` que B-9 exige nunca chegaria a rodar. Quem desliga e o
///   `poweroff` do fim da receita.
/// - **`-scs` ausente, e B-8 o pedia sempre.** `-scs` e
///   `--skip-check-restorable`: *"By default Clonezilla will check the image
///   if restorable after it is created. This option allows you to skip
///   that."* Ele **pula** uma verificacao, que e o contrario do que B-9 quer.
///   Fica de fora: o backup validado rodou sem ele, e sem ele ha dois sinais
///   independentes sobre a imagem — a conferencia nativa, que alimenta o
///   codigo de saida que o `if` de R-5 lê, e o `ocs-chkimg` explicito, que
///   nao depende dele.
const FLAGS_DE_BACKUP: &str = "-q2 -j2 -z9p -i 4096 -gm -sfsck -senc -batch -p true";

/// As flags da restauracao, transcritas de
/// `recursos/capturas/grub-restauracao-arca-teste-02.cfg`, com uma unica
/// mudanca deliberada.
///
/// # O que R-4 nao listava e rodou assim mesmo
///
/// R-4 pede `-batch -k0 -iefi -j2`. A restauracao validada rodou
/// `-e1 auto -e2 -batch -j2 -k0 -iefi -p poweroff`. Os dois a mais ficam:
///
/// - **`-e1 auto`** — *"Force to change the CHS (cylinders, heads, sectors)
///   value of NTFS boot partition after image is restored"*, com `auto`
///   deixando o Clonezilla achar a particao de boot NTFS sozinho.
/// - **`-e2`** — *"Force to use the CHS from EDD when creating partition
///   table by sfdisk"*.
///
/// Restaurando no **mesmo** disco, os dois sao inocuos: a geometria de
/// destino e a de origem. Restaurando em **outro** disco — que a decisao 5 do
/// plano permite —, sao exatamente o que faz a particao de boot NTFS bater
/// com a geometria do disco novo. Nao ha argumento para tirar de uma receita
/// destrutiva o que estava na unica execucao dela que deu certo.
///
/// # A mudanca deliberada: `-p poweroff` vira `-p true`
///
/// A restauracao validada terminava no proprio `ocs-sr`, com `-p poweroff`.
/// Nao ha mais como fazer isso: S-4 e R-5 exigem escrever o desfecho **depois**
/// de o `ocs-sr` sair, e com `-p poweroff` a maquina desliga antes de o `echo`
/// acontecer. `-p true` e o mesmo que a receita de backup usou, pelo mesmo
/// motivo — deixar a receita continuar —, e quem desliga e o `poweroff` do
/// fim.
const FLAGS_DE_RESTAURACAO: &str = "-e1 auto -e2 -batch -j2 -k0 -iefi -p true";

/// O `ocs-chkimg` de B-9, transcrito de
/// `recursos/capturas/grub-backup-arca-teste-03.cfg`.
const FLAGS_DE_VERIFICACAO: &str = "-b -or";

/// As flags do `lsblk` da sondagem — e elas sao **reconstrucao**, nao
/// transcricao.
///
/// # A diferenca, e por que ela e dita aqui e nao so num documento
///
/// Das outras tres receitas temos a **linha de comando** que rodou: ela esta
/// dentro do `ocs_live_run` das capturas de `grub.cfg`, e o codigo acima a
/// copia caractere a caractere. Da sondagem temos o **resultado** — o
/// `blkdev.list` de dentro das imagens, com o cabecalho
/// `KNAME NAME SIZE TYPE FSTYPE MOUNTPOINT MODEL` — e nao temos a linha: ela
/// mora nos scripts do Clonezilla, dentro do `filesystem.squashfs`, que este
/// repositorio nunca abriu.
///
/// Reconstruir as colunas a partir do cabecalho e honesto. Chamar isso de
/// transcricao nao seria, e o §3.5 do PRD conta cinco vezes em que esse
/// segundo movimento custou caro.
///
/// # O que a reconstrucao decidiu, item a item
///
/// - **As sete colunas, nesta ordem**, saem do cabecalho do arquivo capturado
///   — ver `DO_DISPOSITIVO` em [`crate::blkdev`], que e a copia dele.
///   [`crate::blkdev::ler`] usa tres delas (`NAME`, `TYPE`, `MODEL`) e acha
///   cada uma **pelo cabecalho**; as outras quatro ficam porque o arquivo que
///   se quer reproduzir as tem, e porque quem for olhar o arquivo a mao
///   procura o `MOUNTPOINT` para saber se o repositorio estava montado.
/// - **`-i`, que e `--ascii`.** O arquivo capturado desenha a arvore com
///   `|-` e `` ` `` — ASCII. O `lsblk` so escolhe esses simbolos quando o
///   `CODESET` do locale nao e UTF-8, e a receita boota com
///   `locales=en_US.UTF-8` (§3.2, obrigatorio): sem `-i` a arvore sairia com
///   os simbolos de caixa do Unicode, e o arquivo deixaria de ter a forma do
///   que ele imita. Nao muda o que o parser lê — as linhas de `disk` nao tem
///   prefixo de arvore nenhum —, e muda o que uma pessoa vê ao abrir o
///   arquivo ao lado de um `blkdev.list` de imagem.
///
/// # O modo de falha, que e o que torna a reconstrucao aceitavel
///
/// Uma flag que esta versao do util-linux nao conheca faz o `lsblk` sair com
/// codigo diferente de zero, e o `if` de [`montar_sondagem`] escreve
/// `ARCA_PROBE=FALHOU`. O `2>&1` manda a mensagem de erro para dentro do
/// proprio `blkdev.list`, entao **qual** flag foi recusada fica escrito no
/// dispositivo em vez de sumir no fim da receita. Custa uma sondagem, e diz o
/// que consertar.
const FLAGS_DE_SONDAGEM: &str = "-i -o KNAME,NAME,SIZE,TYPE,FSTYPE,MOUNTPOINT,MODEL";

/// A unica sobra de outro sistema que a limpeza tira, e o valor do `--types`
/// do `wipefs` (WPC-677).
///
/// Uma so, porque e a unica medida: no `CARR`, em 07/12/2026,
/// `wipefs --all --types zfs_member /dev/nvme0n1` apagou 16 bytes num ponto
/// so e deixou as duas `gpt` e o `PMBR` onde estavam. Outra sobra teria outro
/// tamanho, outro lugar e outro vizinho, e ninguem olhou nenhuma. Publica
/// porque o `arca clean` recusa, antes da confirmacao, a sobra que nao e esta,
/// e o valor tem de ser o mesmo que a receita grava.
///
/// # Sem o `--types`, o `wipefs --all` apagaria a tabela de particao
///
/// O `--all` sozinho apaga **toda** assinatura que o `wipefs` acha no disco,
/// e as tres linhas que sobraram no `CARR` sao a GPT, a copia dela no fim do
/// disco e o MBR de protecao. E o `--types` que faz desta a menor gravacao
/// possivel, e ha teste cobrando que ele nunca sai da receita.
pub const SOBRA_QUE_SE_TIRA: &str = "zfs_member";

/// O arquivo que a sondagem escreve no `ARCAVAULT`.
///
/// Importado de [`crate::blkdev`] em vez de repetido, pela razao de
/// [`ARCA_FIM`] e de [`crate::imagens::CHECK_LOG`]: quem escreve e a receita,
/// deste lado do reinicio, e quem lê e o parser, do outro. Um nome so, num
/// lugar so.
use crate::blkdev::ARQUIVO as ARQUIVO_DA_SONDAGEM;

/// O `COMMAND_LINE_SIZE` do kernel Linux no x86_64.
///
/// E o tamanho maximo da linha que o `grub` entrega ao kernel. Estourar nao
/// da erro: a linha e **truncada em silencio** — e uma receita truncada e uma
/// string invalida, que o Clonezilla descarta para abrir o menu interativo
/// (§3.2). O modo de falha e a maquina reiniciar e ficar parada num menu em
/// ingles tecnico, esperando alguem que ja saiu de perto.
const TETO_DA_LINHA_DE_COMANDO: usize = 2048;

/// O que se reserva, do teto, para o resto da linha `$linux_cmd`.
///
/// A E3 gera cinco parametros; o resto — `boot=live`, `hostname`, `vga`,
/// `toram`, as blacklists de driver — vem do `menuentry` base do Clonezilla,
/// que a E4 reproduz. Medido nas tres capturas: 206, 369 e 369 caracteres.
/// Reservar 512 e ficar quase 40% acima do maior ja visto.
const RESERVADO_PARA_O_MENUENTRY: usize = 512;

/// Quanto sobra para o que esta receita gera.
const TETO_DOS_PARAMETROS: usize = TETO_DA_LINHA_DE_COMANDO - RESERVADO_PARA_O_MENUENTRY;

/// Quanto a receita espera antes de desligar ou reiniciar. Chamava-se
/// `ESPERA_ANTES_DE_DESLIGAR` ate a WPC-671, quando passou a vir tambem antes
/// do `reboot`.
///
/// Vem de §10.1 do PRD; nenhuma captura o tem. Existe para o `echo ARCA_FIM`
/// chegar ao disco antes de o `poweroff` cortar: sem `ARCA_FIM`, a colheita
/// da E8 lê o desfecho como truncado, que e falha (§5.5). Vinte segundos numa
/// operacao de dezenas de minutos nao custam nada.
///
/// Desde a WPC-675 e tambem o tempo de quem esta na frente da tela ler a linha
/// de uma trava de S-7, que e a unica coisa que a receita recusada mostra.
///
/// Desde a WPC-671 vem tambem antes do `reboot` das tres operacoes que voltam
/// ao Windows, pela primeira razao: o `ARCA_FIM` chegar ao disco.
const ESPERA_NO_FIM: u32 = 20;

/// Qual das operacoes a receita executa.
///
/// # A terceira nasceu na etapa E11, e a pergunta era se ela devia nascer
///
/// `Backup` e `Restauracao` atravessam este modulo, o `estado.json`, o
/// marcador do `arca-fim.txt`, a [`pasta_do_log`], o `arca resultado` e o
/// `arca status`. Acrescentar uma terceira toca tudo isso, e o que decidiu foi
/// **a pasta do log**.
///
/// [`pasta_do_log`] existe porque toda receita comeca truncando o proprio
/// `arca-fim.txt` com um `>`. A revisao da E3 pegou o backup e a restauracao
/// dividindo o mesmo caminho: um `arca restore X` rodado antes de o backup de
/// X ser colhido apagava o desfecho dele, e o §5.5 lia um backup bem-sucedido
/// como desfecho ausente. O selo nao cobre isso — ele julga um desfecho
/// **encontrado**, e nao serve para nada quando o arquivo ja foi por cima.
///
/// Uma verificacao armada que reusasse `Backup` cometeria o mesmo defeito pela
/// terceira vez, e agora contra um desfecho que o ARCA acabou de produzir. Ela
/// precisa de pasta propria, pasta propria vem do nome da operacao, e o nome
/// da operacao e isto aqui.
///
/// Ver `docs/adr/0016-a-verificacao-armada-e-a-terceira-operacao.md`.
///
/// # A quarta nasceu na etapa E12, e ela e a primeira que nao nomeia imagem
///
/// As tres primeiras operam sobre uma imagem — duas a escrevem ou a leem, a
/// terceira a confere. A **sondagem** nao: ela roda `lsblk`, grava a saida e
/// termina (desligava ate a WPC-671), e existe justamente para o dispositivo que **nao tem imagem
/// nenhuma** (§4.5, P-26). Por isso o `nome` do [`Pedido`] e do
/// [`crate::estado::Estado`] passa a ser opcional, como o `disco` passou a ser
/// na E11 — e pelo mesmo argumento, que esta em [`Operacao::nomeia_imagem`].
///
/// Ver `docs/adr/0019-a-sondagem-e-a-quarta-operacao.md`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operacao {
    Backup,
    Restauracao,

    /// `arca verify --completo` (V-2): so o `ocs-chkimg`, e volta ao Windows.
    Verificacao,

    /// `arca sondar` (SD-1): so o `lsblk`, e volta ao Windows. Nao chama o `ocs-sr`
    /// nem o `ocs-chkimg`, e nao escreve fora do `ARCAVAULT`.
    Sondagem,

    /// `arca clean` (LP-1): o `wipefs` tira a sobra de outro sistema do disco
    /// inteiro, o `lsblk` sonda de novo, e volta ao Windows (WPC-677).
    ///
    /// # A quinta, e a segunda que grava no disco do computador
    ///
    /// Ate aqui so a restauracao gravava fora do `ARCAVAULT`. A limpeza grava
    /// 16 bytes, num ponto so, e o que a separa da restauracao e o tamanho do
    /// que ela pode errar: o `--types` restringe o `wipefs` a sobra, e a
    /// tabela de particao e os arquivos ficam onde estao. Medido a mao no
    /// `CARR` em 07/12/2026. Ver o ADR-0033.
    Limpeza,
}

impl Operacao {
    /// As cinco, na ordem em que nasceram.
    ///
    /// Existe desde a WPC-677, quando a quinta chegou e o leitor do
    /// `estado.json` e a mensagem dele tinham cada um a sua lista das quatro:
    /// uma lista escrita a mao nao avisa quando o enum cresce, e a operacao
    /// nova seria recusada como "comando desconhecido" ao colher.
    pub const TODAS: [Operacao; 5] = [
        Operacao::Backup,
        Operacao::Restauracao,
        Operacao::Verificacao,
        Operacao::Sondagem,
        Operacao::Limpeza,
    ];

    /// O marcador que a receita escreve no `arca-fim.txt` (§4.3, S-4).
    ///
    /// O `ARCA_VERIFY` e **codigo novo**, como o `ARCA_BACKUP` e o
    /// `ARCA_RESTORE` eram antes de 22/08/2026: nenhuma receita real o
    /// escreveu. A forma e transcrita dos dois que rodaram — `ARCA_` mais o
    /// nome da operacao em ingles, maiusculo —, e o que nao tem original e o
    /// marcador em si.
    fn marcador(self) -> &'static str {
        match self {
            Operacao::Backup => "ARCA_BACKUP",
            Operacao::Restauracao => "ARCA_RESTORE",
            Operacao::Verificacao => "ARCA_VERIFY",
            // Mesma forma dos tres, e mesma procedencia: `ARCA_` mais o nome
            // da operacao em ingles, maiusculo. `PROBE` e nao `SONDAR` porque
            // os outros tres estao em ingles, e um marcador em portugues no
            // meio de tres em ingles seria o comeco de duas convencoes.
            Operacao::Sondagem => "ARCA_PROBE",
            // `CLEAN` pelo motivo do `PROBE`, e e tambem o nome do comando que
            // o usuario escolheu em 07/12/2026.
            Operacao::Limpeza => "ARCA_CLEAN",
        }
    }

    pub fn nome(self) -> &'static str {
        match self {
            Operacao::Backup => "backup",
            Operacao::Restauracao => "restauracao",
            Operacao::Verificacao => "verificacao",
            Operacao::Sondagem => "sondagem",
            Operacao::Limpeza => "limpeza",
        }
    }

    /// Se a receita desta operacao grava o `blkdev.list` na pasta da sondagem
    /// do computador.
    ///
    /// A sondagem, que existe para isso, e a limpeza, que sonda de novo depois
    /// do `wipefs` para o `arca resultado` dizer se a sobra saiu e o
    /// `arca backup` seguinte passar sem um `arca sondar` no meio (WPC-677).
    pub fn grava_a_sondagem(self) -> bool {
        match self {
            Operacao::Sondagem | Operacao::Limpeza => true,
            Operacao::Backup | Operacao::Restauracao | Operacao::Verificacao => false,
        }
    }

    /// Se esta operacao nomeia um disco na receita.
    ///
    /// O `savedisk` e o `restoredisk` nomeiam; o `ocs-chkimg` opera sobre a
    /// **imagem**, e nao sobre disco nenhum, e o `lsblk` da sondagem olha
    /// todos. E o que faz o `disco` do [`Pedido`] e do
    /// [`crate::estado::Estado`] ser opcional a partir da E11.
    ///
    /// A limpeza nomeia: o `wipefs` grava num disco so, o que a sondagem
    /// mostrou com a sobra (WPC-677).
    pub fn nomeia_disco(self) -> bool {
        match self {
            Operacao::Backup | Operacao::Restauracao | Operacao::Limpeza => true,
            Operacao::Verificacao | Operacao::Sondagem => false,
        }
    }

    /// Se esta operacao nomeia uma imagem.
    ///
    /// # Por que isto e um segundo eixo, e nao o mesmo de [`nomeia_disco`]
    ///
    /// Os dois separam coisas diferentes, e a verificacao e a prova: ela **nao**
    /// nomeia disco e **nomeia** imagem. Juntar os dois num campo so faria a
    /// coerencia do `estado.json` parar de cobrir metade das combinacoes.
    ///
    /// A sondagem e a unica que nao nomeia nenhuma das duas: ela pergunta
    /// *"que discos ha nesta maquina?"*, e a pergunta nao tem sujeito a
    /// escolher. E por isso que a pasta do log dela nao leva nome
    /// ([`pasta_do_log`]) e que o `nome` do [`Pedido`] e opcional.
    ///
    /// A limpeza tambem nao nomeia imagem: ela grava no disco, e nao le nem
    /// escreve imagem nenhuma (WPC-677).
    ///
    /// [`nomeia_disco`]: Operacao::nomeia_disco
    pub fn nomeia_imagem(self) -> bool {
        match self {
            Operacao::Backup | Operacao::Restauracao | Operacao::Verificacao => true,
            Operacao::Sondagem | Operacao::Limpeza => false,
        }
    }

    /// Se a pasta do desfecho desta operacao leva o numero da placa do
    /// computador (WPC-663).
    ///
    /// A sondagem, e e o terceiro eixo pelo mesmo motivo do segundo: ela nao
    /// nomeia imagem, e a pasta dela precisava de um sujeito para deixar de ser
    /// uma so. Com um sujeito, cada computador tem a sua, e a de um nao
    /// substitui a de outro (ADR-0030). A limpeza entra pelo mesmo motivo
    /// (WPC-677): sem imagem, o sujeito dela e o computador cujo disco ela
    /// limpa.
    pub fn nomeia_computador(self) -> bool {
        match self {
            Operacao::Sondagem | Operacao::Limpeza => true,
            Operacao::Backup | Operacao::Restauracao | Operacao::Verificacao => false,
        }
    }

    /// Se a receita, depois de rodar o miolo, reinicia o computador em vez de
    /// desligar (WPC-671).
    ///
    /// # Todas menos o backup, e o porque de cada lado
    ///
    /// O pedido de 07/12/2026: depois de uma sondagem o computador desligava, e o
    /// usuario tinha de liga-la so para voltar ao Windows e colher. O backup
    /// fica de fora porque e o da noite, o caso comum do ADR-0030: quem o arma
    /// vai embora, e o usuario decidiu em 08/12/2026 que o computador fica
    /// desligado depois dele — entre isto, uma flag por comando e reiniciar
    /// sempre.
    ///
    /// A restauracao entra, e o que deixou entrar foi a trava 1 de S-7, medida
    /// no WPC-676: se o reinicio bootar o dispositivo em vez do Windows, a
    /// receita ve o proprio selo, nao restaura de novo e desliga. O issue
    /// propunha a receita desarmar o `grub.cfg` antes do `reboot`; com a trava
    /// provada isso saiu do escopo, e a receita continua sem escrever no
    /// `ARCABOOT`. Ver o ADR-0032.
    ///
    /// A limpeza entra com as que reiniciam (WPC-677). O issue, escrito em
    /// 07/12/2026, dizia que ela desligava; a regra do ADR-0032 veio um dia
    /// depois, e quem arma uma limpeza esta na frente do computador, como quem
    /// sonda: o que ele quer em seguida e o Windows, para colher e fazer o
    /// backup.
    pub fn reinicia_ao_terminar(self) -> bool {
        match self {
            Operacao::Backup => false,
            Operacao::Restauracao
            | Operacao::Verificacao
            | Operacao::Sondagem
            | Operacao::Limpeza => true,
        }
    }
}

/// O que da nome a pasta do desfecho, depois da operacao.
///
/// Uma imagem nas tres operacoes que nomeiam uma, e o computador na sondagem
/// (WPC-663). Um enum, e nao dois `Option`, porque [`pasta_do_log`] nao tem
/// o que fazer com nenhum dos dois nem com os dois juntos — e um `Option`
/// destravado ali seria a pasta errada escrita em silencio.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sujeito<'a> {
    Imagem(&'a Nome),
    Computador(&'a NumeroDaPlaca),
}

impl fmt::Display for Sujeito<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Sujeito::Imagem(nome) => write!(f, "{nome}"),
            Sujeito::Computador(placa) => write!(f, "{placa}"),
        }
    }
}

/// O disco que a receita nomeia, com o nome que o Linux lhe da: `nvme0n1`,
/// `sda`.
///
/// E o unico lugar do ARCA onde um disco e nomeado por `sda`, e ele esta do
/// lado de la do reinicio — S-3 fala do **destino da receita**, que continua
/// resolvido por LABEL no `ocs_repository`. Quem descobre este nome e a
/// enumeracao de discos da E6; ate la ele chega de fora.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Disco(String);

impl Disco {
    /// So `[a-z][a-z0-9]*`, que e a forma de todo nome de disco do Linux.
    ///
    /// Sem `/`, e de proposito: `/dev/nvme0n1` e aceito pelo `ocs-sr`, mas
    /// abrir a porta para barra abriria junto a de um caminho inventado.
    pub fn novo(bruto: &str) -> Result<Disco, RecusaDaReceita> {
        let Some(primeiro) = bruto.chars().next() else {
            return Err(RecusaDaReceita::DiscoVazio);
        };

        for caractere in bruto.chars() {
            if !(caractere.is_ascii_lowercase() || caractere.is_ascii_digit()) {
                return Err(RecusaDaReceita::DiscoInvalido { caractere });
            }
        }

        if !primeiro.is_ascii_lowercase() {
            return Err(RecusaDaReceita::DiscoNaoComecaComLetra);
        }

        Ok(Disco(bruto.to_string()))
    }

    pub fn como_texto(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Disco {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// O selo que liga o job ao seu desfecho (§4.3, C-11).
///
/// Aqui ele so e **validado e embutido**: quem o gera e quem o grava no
/// `estado.json` e a etapa E5. A receita e o segundo dos tres lugares por
/// onde ele passa, e o unico que precisa saber que ele nao pode conter nada
/// que quebre uma string de shell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Selo(String);

/// Quantos digitos hexadecimais tem um selo, como §10.1 do PRD o mostra.
const DIGITOS_DO_SELO: usize = 16;

/// Quantos bytes de entropia produzem esses digitos.
///
/// Cada byte vira dois digitos hexadecimais. Publico porque quem pede os bytes
/// a [`crate::portas::Entropia`] e [`crate::estado::gerar_selo`], e o tamanho
/// do buffer tem de sair daqui — nao de um `8` digitado la.
pub const BYTES_DO_SELO: usize = DIGITOS_DO_SELO / 2;

impl Selo {
    pub fn novo(bruto: &str) -> Result<Selo, RecusaDaReceita> {
        // Minusculas so, e nao `is_ascii_hexdigit`: um selo que mudasse de
        // caixa entre o `estado.json` e o `arca-fim.txt` deixaria de casar, e
        // casar e a unica coisa que o selo faz.
        let hexadecimal =
            |caractere: char| caractere.is_ascii_digit() || ('a'..='f').contains(&caractere);

        if bruto.chars().count() != DIGITOS_DO_SELO || !bruto.chars().all(hexadecimal) {
            return Err(RecusaDaReceita::SeloInvalido {
                tem: bruto.to_string(),
            });
        }

        Ok(Selo(bruto.to_string()))
    }

    /// O selo a partir dos bytes que [`crate::portas::Entropia`] entregou.
    ///
    /// Funcao pura de proposito: quem fala com o sistema e
    /// [`crate::estado::gerar_selo`], e o que este modulo sabe fazer e a
    /// conversao — oito bytes viram os dezesseis digitos hexadecimais
    /// **minusculos** que [`Selo::novo`] exige. Nao ha caminho por onde um
    /// selo gerado saia recusado pelo proprio validador; ha teste cobrando.
    pub fn de_bytes(bytes: &[u8; BYTES_DO_SELO]) -> Selo {
        let mut texto = String::with_capacity(DIGITOS_DO_SELO);
        for byte in bytes {
            // `{:02x}` e minusculo e sempre de dois digitos: sem o `02`, um
            // byte abaixo de 16 sairia com um digito so e o selo encolheria.
            texto.push_str(&format!("{byte:02x}"));
        }
        Selo(texto)
    }

    /// Um selo para o `--dry-run`.
    ///
    /// Zeros, e nao um valor plausivel: um ensaio que imprima um selo com cara
    /// de real convida a comparar com um `arca-fim.txt` de verdade.
    pub fn de_ensaio() -> Selo {
        Selo("0".repeat(DIGITOS_DO_SELO))
    }

    pub fn como_texto(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Selo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Por que uma receita — ou uma das suas pecas — foi recusada (C-2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RecusaDaReceita {
    /// §3.2: o Clonezilla descarta a string inteira e abre o menu interativo.
    Pipe,
    AspaSimples,
    AspaDupla,
    SubstituicaoDeComando {
        marca: &'static str,
    },
    CaractereDeControle {
        codigo: u32,
    },
    NaoAscii {
        caractere: char,
    },
    DiscoVazio,
    DiscoInvalido {
        caractere: char,
    },
    DiscoNaoComecaComLetra,
    SeloInvalido {
        tem: String,
    },

    /// A linha nao caberia no `COMMAND_LINE_SIZE` do kernel, e o kernel a
    /// truncaria em silencio. Ver `TETO_DOS_PARAMETROS`.
    LinhaLongaDemais {
        tem: usize,
        teto: usize,
    },

    /// A operacao e o disco nao combinam: um `savedisk` sem disco, ou um
    /// `ocs-chkimg` com um.
    DiscoIncoerente {
        operacao: Operacao,
        tem_disco: bool,
    },

    /// A operacao e a imagem nao combinam: um `savedisk` sem nome, ou uma
    /// sondagem com um.
    NomeIncoerente {
        operacao: Operacao,
        tem_nome: bool,
    },
}

// WPC-670, 08/12/2026: a tela diz só o que aconteceu e o que fazer; o porquê
// mora aqui. Cada recusa abaixo protege a receita de um jeito que a tela não
// explica mais:
//
// - o pipe faz o Clonezilla descartar a string inteira e abrir o menu
//   interativo, sem executar nada e sem avisar (§3.2); valem so `>` e `>>`;
// - a receita mora dentro de um `bash -c '...'` e de um
//   `ocs_live_run="..."`, e uma aspa de qualquer tipo fecha um dos dois no
//   meio;
// - a substituicao de comando faz a string virar outra coisa entre a
//   gravacao e a execucao, e o que se validou deixa de ser o que roda;
// - a receita e uma linha so do `grub.cfg`, e nada nela pode quebrar linha;
// - acima do teto o kernel trunca a linha em silencio, e uma receita truncada
//   abre o menu interativo do Clonezilla;
// - um disco ou um nome carregado ate uma receita que nao o usa e um valor
//   que ninguem confere.
//
// Quase todas sao defeito do ARCA, e nao da pessoa: o nome ja passou por B-2
// e o disco pelo validador de [`Disco`] antes de chegar aqui. So o tamanho da
// linha tem saida do lado de quem digita, e e so ela que diz o que fazer.
impl fmt::Display for RecusaDaReceita {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RecusaDaReceita::Pipe => write!(f, "a receita tem `|`"),
            RecusaDaReceita::AspaSimples => write!(f, "a receita tem aspa simples"),
            RecusaDaReceita::AspaDupla => write!(f, "a receita tem aspa dupla"),
            RecusaDaReceita::SubstituicaoDeComando { marca } => {
                write!(f, "a receita tem `{marca}`")
            }
            RecusaDaReceita::CaractereDeControle { codigo } => {
                write!(f, "a receita tem um caractere de controle (U+{codigo:04X})")
            }
            RecusaDaReceita::NaoAscii { caractere } => {
                write!(f, "a receita tem `{caractere}`, que nao e ASCII")
            }
            RecusaDaReceita::DiscoVazio => write!(f, "nenhum disco foi nomeado"),
            RecusaDaReceita::DiscoInvalido { caractere } => write!(
                f,
                "`{caractere}` nao vale em nome de disco, como `nvme0n1` ou `sda`"
            ),
            RecusaDaReceita::DiscoNaoComecaComLetra => {
                write!(f, "nome de disco comeca por letra, como `nvme0n1` ou `sda`")
            }
            RecusaDaReceita::SeloInvalido { tem } => write!(
                f,
                "`{tem}` nao e um selo de {DIGITOS_DO_SELO} digitos hexadecimais"
            ),
            RecusaDaReceita::LinhaLongaDemais { tem, teto } => write!(
                f,
                "a receita passa do limite ({tem} de {teto} caracteres). Use um nome de imagem mais curto"
            ),
            RecusaDaReceita::DiscoIncoerente {
                operacao,
                tem_disco: true,
            } => write!(
                f,
                "a operacao `{}` nao usa disco, e veio um",
                operacao.nome()
            ),
            RecusaDaReceita::DiscoIncoerente {
                operacao,
                tem_disco: false,
            } => write!(
                f,
                "a operacao `{}` precisa de um disco, e nenhum foi dado",
                operacao.nome()
            ),
            RecusaDaReceita::NomeIncoerente {
                operacao,
                tem_nome: true,
            } => write!(
                f,
                "a operacao `{}` nao usa imagem, e veio um nome",
                operacao.nome()
            ),
            RecusaDaReceita::NomeIncoerente {
                operacao,
                tem_nome: false,
            } => write!(
                f,
                "a operacao `{}` precisa de uma imagem, e nenhuma foi nomeada",
                operacao.nome()
            ),
        }
    }
}

/// O que se pede a uma receita.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pedido {
    pub operacao: Operacao,

    /// A imagem sobre a qual a receita opera, quando ha uma.
    ///
    /// `None` na sondagem e na limpeza, e [`Receita::montar`] cobra a
    /// coerencia nos dois sentidos, como ja faz com o [`Pedido::disco`]. A sondagem pergunta
    /// *"que discos ha nesta maquina?"*, e a pergunta nao tem imagem por
    /// sujeito — ela existe justamente para o dispositivo que ainda nao tem
    /// nenhuma (§4.5, P-26).
    pub nome: Option<Nome>,

    /// O disco que a receita nomeia, quando a operacao nomeia algum.
    ///
    /// `None` **so** na verificacao, e [`Receita::montar`] cobra a coerencia
    /// nos dois sentidos: um backup sem disco e recusado, e uma verificacao
    /// **com** disco tambem. O segundo importa tanto quanto o primeiro — um
    /// disco carregado ate uma receita que nao o usa e um valor que ninguem
    /// confere, num arquivo que arma operacao destrutiva.
    pub disco: Option<Disco>,

    /// O numero da placa do computador que arma o job. Obrigatorio nas quatro
    /// operacoes desde a WPC-675.
    ///
    /// Ate ali era `Option`, e so a sondagem o levava, para dar nome a pasta
    /// dela (WPC-663). Agora toda receita o leva, porque a trava 2 de S-7
    /// compara com ele a placa do computador em que deu boot: sem o numero, a
    /// receita armada no `WPC` restauraria o disco do `CARR`. O tipo, e nao
    /// uma recusa de [`Receita::montar`], e o que impede uma receita sem ele.
    pub computador: NumeroDaPlaca,

    pub selo: Selo,
}

/// Um parametro da linha `$linux_cmd` que a receita exige para rodar
/// desatendida.
///
/// Os cinco vem das tres capturas, que concordam neles. O resto da linha —
/// `hostname`, `vga`, `toram`, as blacklists de driver — e do `menuentry`
/// base do Clonezilla, nao da receita: quem o reproduz e a E4, a partir do
/// `grub.cfg` que ja esta no dispositivo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Parametro {
    pub nome: &'static str,
    pub valor: String,
    /// Se o `grub.cfg` o escreve entre aspas duplas. As capturas usam aspas
    /// nos `ocs_*` e nao usam em `locales` e `keyboard-layouts`.
    pub entre_aspas: bool,
}

impl fmt::Display for Parametro {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.entre_aspas {
            write!(f, "{}=\"{}\"", self.nome, self.valor)
        } else {
            write!(f, "{}={}", self.nome, self.valor)
        }
    }
}

/// Uma receita pronta e ja validada por C-2.
///
/// So se constroi por [`Receita::montar`], que valida antes de devolver. Ter
/// uma em maos e ter a garantia de C-2 — nenhuma gravacao precisa validar de
/// novo, e nenhuma consegue pular a validacao.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Receita {
    operacao: Operacao,
    pasta_do_log: String,
    comando: String,
    parametros: Vec<Parametro>,
}

impl Receita {
    /// Monta e valida (C-2). Recusa antes de devolver, nunca depois de gravar.
    pub fn montar(pedido: &Pedido) -> Result<Receita, RecusaDaReceita> {
        // A coerencia entre a operacao e o disco e cobrada **aqui**, nos dois
        // sentidos, e nao dentro de cada montagem: e a unica porta por onde uma
        // receita nasce, e um `Option` destravado dentro de `montar_backup`
        // deixaria a incoerencia virar um `unwrap` em vez de uma recusa com
        // nome.
        // A coerencia da **imagem** vem primeiro, e por um motivo pratico: as
        // tres montagens que nomeiam imagem recebem o `Nome` ja destravado, e
        // sem esta porta cada uma teria de destrava-lo por conta — que e o
        // `unwrap` que este bloco existe para nao haver.
        if pedido.operacao.nomeia_imagem() != pedido.nome.is_some() {
            return Err(RecusaDaReceita::NomeIncoerente {
                operacao: pedido.operacao,
                tem_nome: pedido.nome.is_some(),
            });
        }

        let (miolo, sujeito) = match (pedido.operacao, &pedido.nome, &pedido.disco) {
            (Operacao::Backup, Some(nome), Some(disco)) => {
                (montar_backup(pedido, nome, disco), Sujeito::Imagem(nome))
            }
            (Operacao::Restauracao, Some(nome), Some(disco)) => (
                montar_restauracao(pedido, nome, disco),
                Sujeito::Imagem(nome),
            ),
            (Operacao::Verificacao, Some(nome), None) => {
                (montar_verificacao(pedido, nome), Sujeito::Imagem(nome))
            }
            (Operacao::Sondagem, None, None) => {
                let placa = &pedido.computador;
                (montar_sondagem(pedido, placa), Sujeito::Computador(placa))
            }
            (Operacao::Limpeza, None, Some(disco)) => {
                let placa = &pedido.computador;
                (
                    montar_limpeza(pedido, placa, disco),
                    Sujeito::Computador(placa),
                )
            }
            (operacao, _, disco) => {
                return Err(RecusaDaReceita::DiscoIncoerente {
                    operacao,
                    tem_disco: disco.is_some(),
                });
            }
        };

        let comando = envolver_nas_travas(pedido, sujeito, &miolo);
        validar(&comando)?;

        let parametros = vec![
            // §3.2: `locales=` vazio abre tela de idioma mesmo em batch.
            Parametro {
                nome: "locales",
                valor: "en_US.UTF-8".to_string(),
                entre_aspas: false,
            },
            Parametro {
                nome: "keyboard-layouts",
                valor: "NONE".to_string(),
                entre_aspas: false,
            },
            // S-3: por LABEL, sempre. E o que elimina a ambiguidade
            // `sda`/`sdb` e o que torna os dispositivos intercambiaveis.
            Parametro {
                nome: "ocs_repository",
                valor: format!("dev:///LABEL={}", crate::dispositivo::ARCAVAULT),
                entre_aspas: true,
            },
            Parametro {
                nome: "ocs_live_run",
                valor: format!("bash -c '{comando}'"),
                entre_aspas: true,
            },
            Parametro {
                nome: "ocs_live_batch",
                valor: "yes".to_string(),
                entre_aspas: true,
            },
        ];

        let receita = Receita {
            operacao: pedido.operacao,
            pasta_do_log: pasta_do_log(pedido.operacao, sujeito),
            comando,
            parametros,
        };

        // A ultima conferencia, e a unica que so faz sentido sobre a linha
        // pronta: ela cabe no que o kernel aceita? Estourar nao da erro em
        // lugar nenhum — a linha e truncada em silencio, e o Clonezilla abre
        // o menu. Recusar aqui e a diferenca entre um nome recusado no
        // Windows e uma maquina parada esperando alguem.
        let ocupa = receita.parametros_do_grub().chars().count();
        if ocupa > TETO_DOS_PARAMETROS {
            return Err(RecusaDaReceita::LinhaLongaDemais {
                tem: ocupa,
                teto: TETO_DOS_PARAMETROS,
            });
        }

        Ok(receita)
    }

    pub fn operacao(&self) -> Operacao {
        self.operacao
    }

    /// A pasta em que esta receita escreve o desfecho, dentro de `ARCA-LOGS`.
    ///
    /// Sai daqui, e nao de uma segunda chamada a [`pasta_do_log`] com o
    /// pedido de novo: quem arma usa a pasta que a receita escreve, e nao uma
    /// que se espera que seja a mesma.
    pub fn pasta_do_log(&self) -> &str {
        &self.pasta_do_log
    }

    /// O miolo do `bash -c '...'`: o que o Clonezilla executa.
    pub fn comando(&self) -> &str {
        &self.comando
    }

    pub fn parametros(&self) -> &[Parametro] {
        &self.parametros
    }

    /// Os parametros na forma em que entram na linha `$linux_cmd`, separados
    /// por espaco — como as capturas os escrevem.
    pub fn parametros_do_grub(&self) -> String {
        self.parametros
            .iter()
            .map(|parametro| parametro.to_string())
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// A pasta de log deste job, dentro do `ARCAVAULT` (D2 do plano).
///
/// Leva a **operacao** junto do nome, e nao so o nome. Sem isso, o backup de
/// uma imagem e a restauracao dela escreveriam no mesmo `arca-fim.txt`, e o
/// segundo apagaria o primeiro: o `echo ARCA_SELO=... >` que abre toda
/// receita trunca o arquivo. Um `arca backup X` colhido tarde demais — depois
/// de um `arca restore X` — perderia o desfecho para sempre, e o §5.5 leria
/// um backup bem-sucedido como desfecho ausente.
///
/// O selo nao resolve isso: ele diz se um desfecho **encontrado** pertence ao
/// job corrente, e nao serve para nada quando o arquivo ja foi por cima.
///
/// Publica porque o mesmo nome de pasta tem de ser montado dos **dois lados do
/// reinicio**: aqui, dentro de um caminho Linux que a receita escreve, e em
/// [`crate::desfecho`], dentro de um caminho Windows que o ARCA lê na volta.
/// Devolve so o nome da pasta, e nao o caminho, justamente para que nenhum dos
/// dois lados precise conhecer o do outro.
///
/// # A sondagem tem uma pasta **por computador**, e a anterior dele e substituida
///
/// Ela nao nomeia imagem ([`Operacao::nomeia_imagem`]). Da E12 a WPC-663 nao
/// havia o que pôr depois do hifen, a pasta era `sondagem`, e a sondagem de um
/// computador apagava a de outro (ADR-0030). Desde a WPC-663 vai ali o numero
/// da placa: `sondagem-4C4C4544-...`. Duas sondagens **do mesmo computador**
/// continuam escrevendo no mesmo lugar, e **aqui isso e o comportamento
/// certo**, e nao o defeito que a revisao da E3 pegou entre o backup e a
/// restauracao.
///
/// O que se perdia la era o desfecho de **outro job**, sobre outra pergunta,
/// que ninguem mais ia reproduzir. O que se perde aqui e a **medicao anterior
/// da mesma pergunta** — *que discos ha nesta maquina?* —, e a resposta mais
/// recente e a que vale: uma sondagem velha descrevendo uma maquina que mudou
/// e pior do que nenhuma. Ela e barata de refazer, ao contrario de um backup.
///
/// O que isto custa esta dito e e o mesmo das outras tres com o mesmo nome:
/// uma sondagem armada por cima de outra ainda **nao colhida** trunca o
/// `arca-fim.txt` dela. So ha um `estado.json` por dispositivo, entao aquele
/// job ja estava perdido antes de a pasta ser tocada.
///
/// A da sondagem nao colide com nenhuma das outras: as delas comecam pelo
/// nome de outra operacao, e as cinco operacoes tem nomes distintos. A da
/// limpeza (WPC-677) tem a forma da da sondagem, `limpeza-<numero da placa>`,
/// e a de uma limpeza substitui a da anterior do mesmo computador pelo mesmo
/// argumento.
pub fn pasta_do_log(operacao: Operacao, sujeito: Sujeito<'_>) -> String {
    format!("{}-{sujeito}", operacao.nome())
}

fn log_do_job(operacao: Operacao, sujeito: Sujeito<'_>) -> String {
    format!("{PARTIMAG}/{ARCA_LOGS}/{}", pasta_do_log(operacao, sujeito))
}

/// Onde a receita grava o desfecho (S-4, C-11).
fn arquivo_do_desfecho(operacao: Operacao, sujeito: Sujeito<'_>) -> String {
    format!("{}/{ARCA_FIM}", log_do_job(operacao, sujeito))
}

/// As duas travas de S-7 em volta do miolo da operacao (WPC-675), e os passos
/// que todas as receitas sempre tiveram em comum.
///
/// ```text
/// mkdir -p <log>; cd <log>;
/// if grep -qs <selo> arca-fim.txt; then echo <ja rodou>;            trava 1
/// else echo ARCA_SELO=<selo> > arca-fim.txt;
///      dmidecode -s system-uuid > arca-placa.txt 2>&1;
///      if grep -qi <placa> arca-placa.txt; then <miolo>;            trava 2
///      else echo ARCA_COMPUTADOR=OUTRO >> arca-fim.txt; echo <outro>; fi;
///      echo ARCA_FIM >> arca-fim.txt;
/// fi; sleep 20; poweroff
/// ```
///
/// # Por que `if/else` em volta, e nunca um `poweroff` antecipado
///
/// O `poweroff` nao interrompe o shell: ele pede o desligamento e o bash
/// segue para o proximo passo. Uma trava que fosse `poweroff` seguido do resto
/// da receita poria o `ocs-sr` para rodar com a maquina desligando.
///
/// # A trava 1 procura o selo, e nao o `ARCA_FIM`
///
/// Um job cortado por queda de energia deixa o selo sem `ARCA_FIM`, e o
/// [`crate::desfecho`] o julga `Truncado`. Ele tambem nao roda de novo
/// sozinho: quem decide refazer e quem colhe, e arma de novo. O `-s` cala o
/// erro do `grep` na primeira vez, quando o `arca-fim.txt` ainda nao existe.
///
/// # A trava 2 compara pelo `dmidecode`, sem diferenciar caixa
///
/// O `Info-dmi.txt` que o Clonezilla grava em toda imagem vem do `dmidecode`,
/// e o numero dele casou com o do Windows nos dois computadores do marco da
/// WPC-669; o `/sys/class/dmi/id/product_uuid` nunca foi medido neste
/// projeto. O `-i` porque [`NumeroDaPlaca`] guarda em maiuscula e o
/// `dmidecode` escreve em minuscula. Um `dmidecode` que falhe deixa a
/// mensagem dele no `arca-placa.txt` e cai na recusa: na duvida, nada roda.
///
/// # O `cd`, e o que ele custou decidir
///
/// Na forma proposta no WPC-675 as travas citavam o caminho inteiro do
/// `arca-fim.txt` a cada vez, e a receita de backup com o nome mais longo que
/// B-2 aceitava passava de 1271 para 1993 caracteres, contra 1536 de
/// orcamento. Com o `cd`, as travas citam o arquivo pelo nome, e o miolo
/// continua com os caminhos absolutos, byte a byte como antes. Nem isso
/// bastou: em 08/12/2026 o usuario escolheu baixar o limite do nome de 48 para
/// 40 ([`crate::nome::LIMITE`]) em vez de encurtar as duas frases da tela.
///
/// O `cd` deixa o diretorio corrente dentro do `ARCAVAULT` enquanto o
/// `ocs-sr` roda, o que nenhuma receita fez antes. O repositorio nao e
/// desmontado no fim do `ocs-sr` — os desfechos de 22/08 e de 23/08 foram
/// escritos depois dele. O WPC-676 mediu o `cd` em 08/12/2026: um backup com
/// ele concluiu e saiu aprovado pelo `ocs-chkimg`.
///
/// # O `reboot` no ramo do miolo, e as recusas que continuam desligando
///
/// Desde a WPC-671, nas operacoes de [`Operacao::reinicia_ao_terminar`], o
/// ramo em que o miolo rodou fecha o proprio desfecho e reinicia:
///
/// ```text
/// if grep -qi <placa> arca-placa.txt;
/// then <miolo>; echo ARCA_FIM >> arca-fim.txt; sleep 20; reboot; exit;
/// else ...
/// ```
///
/// - **So o ramo do miolo.** As duas recusas continuam no `poweroff` do fim.
///   Uma recusa que reiniciasse, num firmware que insiste no HD, viraria um
///   ciclo sem fim: boot, "ja rodou", reboot, boot.
/// - **O `exit` depois do `reboot`**, pelo mesmo motivo de o `if/else` existir:
///   o `reboot` nao interrompe o shell. Sem o `exit` o bash seguiria para o
///   `ARCA_FIM` comum e para o `poweroff` do fim, e um desligamento disputaria
///   o reinicio.
/// - **Nada de variavel guardando o comando do fim**, que evitaria repetir o
///   `ARCA_FIM` e a espera: o `$` e recusado por [`validar`], e com razao — o
///   GRUB expande `$` dentro da aspa dupla do `ocs_live_run` antes de o bash o
///   ver. E nada de `||`, que o porteiro recusa pelo pipe.
/// - **O backup fica byte a byte como rodou no WPC-676**: o fecho dele e vazio.
///
/// O `reboot` e **codigo novo**: nenhuma receita deste projeto reiniciou. O
/// help do `ocs-sr` diz que reiniciar e a pos-acao padrao dele (ver
/// [`FLAGS_DE_BACKUP`]), o que diz que o live reinicia, e nao que este
/// `reboot` rodou. A primeira execucao fica para a conferencia final em
/// hardware.
fn envolver_nas_travas(pedido: &Pedido, sujeito: Sujeito<'_>, miolo: &str) -> String {
    let Pedido {
        selo, computador, ..
    } = pedido;
    let log = log_do_job(pedido.operacao, sujeito);
    let fecho_do_miolo = if pedido.operacao.reinicia_ao_terminar() {
        format!("; echo {MARCA_DO_FIM} >> {ARCA_FIM}; sleep {ESPERA_NO_FIM}; reboot; exit")
    } else {
        String::new()
    };

    format!(
        "mkdir -p {log}; cd {log}; \
         if grep -qs {selo} {ARCA_FIM}; then echo {FRASE_JA_RODOU}; \
         else echo {MARCA_DO_SELO}{selo} > {ARCA_FIM}; \
         dmidecode -s system-uuid > {ARCA_PLACA} 2>&1; \
         if grep -qi {computador} {ARCA_PLACA}; then {miolo}{fecho_do_miolo}; \
         else echo {MARCA_DE_OUTRO_COMPUTADOR} >> {ARCA_FIM}; echo {FRASE_OUTRO_COMPUTADOR}; fi; \
         echo {MARCA_DO_FIM} >> {ARCA_FIM}; fi; \
         sleep {ESPERA_NO_FIM}; poweroff"
    )
}

/// O miolo da receita de backup.
///
/// A ordem tem uma razao em cada passo:
///
/// 1. o `savedisk` dentro de um `if`, porque `;` nao olha codigo de saida
///    (R-5);
/// 2. a verificacao de B-9 **dentro do ramo de exito**: com o backup
///    falhando, a pasta da imagem pode nem existir, e ate o `else` do
///    `ocs-chkimg` falharia ao tentar escrever nela.
///
/// O que vem antes e depois — o `mkdir -p` do log, o selo na primeira linha
/// do `arca-fim.txt` (§4.3), o `ARCA_FIM` que separa o desfecho completo do
/// truncado (§5.5), a espera e o `poweroff` — e comum as quatro, e mora em
/// [`envolver_nas_travas`] desde a WPC-675.
fn montar_backup(pedido: &Pedido, nome: &Nome, disco: &Disco) -> String {
    let marcador = pedido.operacao.marcador();
    let desfecho = arquivo_do_desfecho(pedido.operacao, Sujeito::Imagem(nome));
    let veredito = format!("{PARTIMAG}/{nome}/{}", CHECK_LOG);

    format!(
        "if ocs-sr {FLAGS_DE_BACKUP} savedisk {nome} {disco}; \
         then echo {marcador}=OK >> {desfecho}; \
         if ocs-chkimg {FLAGS_DE_VERIFICACAO} {PARTIMAG} {nome} > {veredito} 2>&1; \
         then echo ARCA_VEREDITO=APROVADA >> {veredito}; \
         else echo ARCA_VEREDITO=REPROVADA >> {veredito}; fi; \
         else echo {marcador}=FALHOU >> {desfecho}; fi"
    )
}

/// A receita de restauracao.
///
/// Sem verificacao: B-9 e do backup, e aqui nao ha imagem nova para conferir.
/// E por isso que P-6 — o `ocs-sr` devolver zero ao falhar — dói mais deste
/// lado: no backup o `ocs-chkimg` e um segundo sinal independente, e aqui o
/// unico juiz e o Windows subir ou nao.
fn montar_restauracao(pedido: &Pedido, nome: &Nome, disco: &Disco) -> String {
    let marcador = pedido.operacao.marcador();
    let log = log_do_job(pedido.operacao, Sujeito::Imagem(nome));
    let desfecho = arquivo_do_desfecho(pedido.operacao, Sujeito::Imagem(nome));

    // §10.2: o log mora no `ARCAVAULT`, que a restauracao nao toca. A imagem
    // substitui o `nvme0n1`, e o desfecho sobrevive num disco que nao estava
    // no caminho. A captura mandava para `/home/partimag/restore.log`, na
    // raiz — um caminho fixo que a restauracao seguinte sobrescreveria.
    let registro_do_clonezilla = format!("{log}/arca-restore.log");

    format!(
        "if ocs-sr {FLAGS_DE_RESTAURACAO} restoredisk {nome} {disco} > {registro_do_clonezilla} 2>&1; \
         then echo {marcador}=OK >> {desfecho}; \
         else echo {marcador}=FALHOU >> {desfecho}; fi"
    )
}

/// A receita da verificacao armada (V-2), e a menor das tres.
///
/// # O que aqui e transcricao e o que aqui e invencao
///
/// | Parte | Origem |
/// |---|---|
/// | `ocs-chkimg -b -or /home/partimag <nome>` | Transcrito de `ARCA-TESTE-03` |
/// | O `if` sobre o `ocs-chkimg` escrevendo `ARCA_VEREDITO=` | Transcrito da receita de backup, que rodou em 22/08/2026 |
/// | O `mkdir -p`, o `ARCA_SELO=` com `>`, o `ARCA_FIM`, o `sleep`, o `poweroff` | Transcrito das duas que rodaram |
/// | A forma `bash -c '...'` com `;` e os cinco parametros | Transcrito das tres capturas |
/// | **O `ARCA_VERIFY=`** | **Codigo novo** — nenhuma receita real o escreveu |
/// | **O `ocs-chkimg` como comando principal, fora de um `savedisk`** | **Codigo novo** — nas capturas ele so aparece aninhado |
///
/// As duas ultimas sao o que esta etapa estreia, e e menos do que a E7
/// estreou: o `if/then/else` e o `arca-fim.txt` ja rodaram.
///
/// # O `>>` no `arca-check.log`, e o backup usa `>`
///
/// A receita de backup redireciona o `ocs-chkimg` com `>`, porque a imagem
/// acabou de nascer e o log nao existe. Aqui ele existe: e o veredito do
/// backup que criou a imagem, e o `>` o **destruiria**.
///
/// Isso custaria duas coisas. O §6.3 mostra `Imagem de origem: APROVADA —
/// veredito do backup que a criou`, e a frase viraria mentira depois da
/// primeira verificacao. E o `>` **trunca ao abrir**, antes de o comando
/// rodar (§5.5, medido): um desligamento nessa janela deixaria uma imagem boa
/// com o `arca-check.log` em zero byte, e ela apareceria `sem veredito` na
/// listagem — perda de informacao sobre uma imagem que nao tem nada de errado.
///
/// # O marco desmentiu a metade otimista disto, e o `>>` fica assim mesmo
///
/// A versao anterior deste comentario dizia que com `>>` o
/// [ADR-0003](../docs/adr/0003-veredito-lido-do-arca-check-log.md) valeria como
/// esta escrito — *"uma imagem verificada duas vezes fica com as duas marcas"*.
/// **Nao ficou.** Medido em 23/08/2026, depois da verificacao armada da
/// `2026-08-22_Apps`: o `arca-check.log` tem **uma** ocorrencia de
/// `ARCA_VEREDITO=`, no fim, e **uma** inicializacao de terminal — ou seja, uma
/// execucao do `ocs-chkimg`, e nao duas. O log do backup sumiu.
///
/// A receita tinha `>>` — o `--dry-run` a imprimiu assim, e
/// `recursos/ensaio-da-receita.sh` prova que `>>` acrescenta num bash de
/// verdade. A causa nao estava determinada, e era P-25.
///
/// # P-25 fechou em 24/08/2026: o arquivo e **substituido**
///
/// Uma segunda verificacao armada da `2026-08-22_Apps`, e o que mudou de
/// metodo foi guardar a receita **gravada** —
/// `recursos/capturas/grub-verificacao-2026-08-24.cfg`, copiada do
/// `boot/grub/grub.cfg` do dispositivo antes de colher. E a primeira captura
/// da receita de verificacao que de fato rodou, e ela tem o `>>`.
///
/// | Medida | Antes | Depois |
/// |---|---|---|
/// | Tamanho | 4759 bytes | **4759 bytes** |
/// | SHA256 | `0ebf57a0…05bdf843` | **o mesmo** |
/// | `mtime` | 23/08 | **24/08 13:32:54** |
///
/// **Escreveu, e escreveu por cima.** O `arca-fim.txt` da mesma receita — selo
/// `b668820c0a23ab5f` — leva o mesmo `mtime` ao segundo, o que prende a
/// escrita a **esta** execucao; e o conteudo saiu byte a byte igual ao de
/// 23/08. Duas execucoes do `ocs-chkimg` sobre a mesma imagem dao o mesmo
/// arquivo, o que explica por que o de 23/08 parecia o antigo.
///
/// **O redirecionamento nao e o reu, e isso tambem esta medido.** Comparando
/// os dois arquivos de 23/08 byte a byte, o bloco de relatorio de 927 bytes
/// cai no **meio** quando a receita usa `>` — sobrescrevendo a saida do
/// partclone, e o log do backup tem esse buraco desde 22/08 — e cai no **fim**
/// quando usa `>>`, que e o efeito de `O_APPEND`. O `>>` chega ao
/// `ocs-chkimg`. Quem esvazia o arquivo age **antes** do primeiro byte, e nao
/// entre o redirecionamento e o disco.
///
/// **O `>>` fica, com a razao trocada.** Ele nao compra a preservacao do log
/// antigo; o que ele compra e nao ter a janela do `>`, que **trunca ao abrir**
/// e deixaria uma imagem boa com o log em zero byte se o desligamento pegasse
/// ali. E o mesmo movimento do
/// [ADR-0010](../docs/adr/0010-r7-recusa-por-medicao-e-a-regua-e-o-msft-disk.md):
/// a defesa fica, e a razao muda para a que sobreviveu a medicao.
///
/// A ordem "toda forma de reprovar antes de toda forma de aprovar" decide o
/// que sai **quando** as duas marcas estao no mesmo arquivo: uma imagem que ja
/// reprovou uma vez continua reprovada mesmo que a verificacao nova aprove. E
/// o lado conservador de proposito — mídia que falha de forma intermitente e o
/// caso em que a segunda leitura mente —, e e o que S-5 pede. Continua sem
/// original, como o ADR-0003 ja registrava — e agora se sabe **por que**: as
/// duas marcas nunca ficam no mesmo arquivo, porque cada verificacao o
/// substitui. A defesa fica; o caso que ela pega e que nao ocorre.
fn montar_verificacao(pedido: &Pedido, nome: &Nome) -> String {
    let marcador = pedido.operacao.marcador();
    let desfecho = arquivo_do_desfecho(pedido.operacao, Sujeito::Imagem(nome));
    let veredito = format!("{PARTIMAG}/{nome}/{}", CHECK_LOG);

    format!(
        "if ocs-chkimg {FLAGS_DE_VERIFICACAO} {PARTIMAG} {nome} >> {veredito} 2>&1; \
         then echo ARCA_VEREDITO=APROVADA >> {veredito}; \
         echo {marcador}=OK >> {desfecho}; \
         else echo ARCA_VEREDITO=REPROVADA >> {veredito}; \
         echo {marcador}=FALHOU >> {desfecho}; fi"
    )
}

/// A receita da sondagem (SD-1 a SD-3), e a unica das quatro que nao chama
/// programa nenhum do Clonezilla.
///
/// # O que aqui e transcricao, o que rodou, e o que e codigo novo
///
/// | Parte | Origem |
/// |---|---|
/// | O `mkdir -p`, o `ARCA_SELO=` com `>`, o `ARCA_FIM`, o `sleep`, o `poweroff` | Transcrito das tres receitas que rodaram |
/// | A forma `bash -c '...'` com `;` e os cinco parametros | Transcrito das tres capturas |
/// | O `if` sobre o comando principal, escrevendo `OK` ou `FALHOU` | Transcrito das tres |
/// | Escrever em `/home/partimag` **antes** de qualquer comando do Clonezilla | **Rodou** — a verificacao armada da E11, em 23/08/2026 |
/// | O **formato** do arquivo de saida | Transcrito do `blkdev.list` de dentro das imagens |
/// | **O `lsblk` como comando principal** | **Codigo novo** — nenhuma receita deste projeto o chamou |
/// | **O `ARCA_PROBE=`** | **Codigo novo** |
/// | **As flags do `lsblk`** | **Reconstrucao** — ver [`FLAGS_DE_SONDAGEM`] |
///
/// # O pressuposto perigoso ja tinha original, e ninguem tinha notado
///
/// Esta receita escreve em `/home/partimag` **antes** de qualquer comando do
/// Clonezilla — as outras tres so escrevem ali depois de o `ocs-sr` ou o
/// `ocs-chkimg` terem rodado. Se o repositorio nao estivesse montado nesse
/// instante, o `mkdir` criaria a pasta no tmpfs da RAM e o `poweroff` levaria
/// tudo embora: falha silenciosa, sem nada no dispositivo para investigar.
///
/// Esta provado, e a prova e da E11. [`montar_verificacao`] tem exatamente
/// esta forma — passo 1 `mkdir -p`, passo 2 `echo ARCA_SELO= >`, e so no passo
/// 3 o `ocs-chkimg` —, rodou em 23/08/2026 as 16:53, e o resultado esta em
/// `recursos/capturas/arca-fim-verificacao-2026-08-22_Apps.txt`: cinquenta e
/// um bytes que sairam daqueles dois primeiros passos. **Quem monta o
/// `/home/partimag` e o `ocs_repository=` do boot, e nao o `ocs-sr`.**
///
/// E ha um segundo sinal, de graca: o `lsblk` roda com o repositorio montado,
/// entao a linha da particao do `ARCAVAULT` sai com `/home/partimag` no
/// `MOUNTPOINT` — como ja sai nos `blkdev.list` capturados. O proprio arquivo
/// testemunha que foi escrito no lugar certo.
///
/// # O `if` nao e enfeite, e a primeira forma escrita desta receita nao o tinha
///
/// A forma proposta na mesa encadeava com `;`:
///
/// ```text
/// lsblk -o ... > .../blkdev.list; echo ARCA_PROBE=OK >> .../arca-fim.txt;
/// ```
///
/// O `;` nao olha codigo de saida. Com o `lsblk` falhando — uma flag que esta
/// versao do util-linux nao conheca basta —, o desfecho diria **`OK`** assim
/// mesmo. E R-5, e e o passo 3 de [`montar_backup`] desde a E3.
///
/// O estrago nao e abstrato: [`crate::blkdev::ler`] devolveria lista vazia, o
/// disco de origem sairia `POR DETERMINAR`, e a tela diria isso **logo depois**
/// de o `arca resultado` ter dito que a sondagem concluiu com sucesso. Duas
/// afirmacoes contraditorias, as duas do ARCA, na mesma sessao.
///
/// # O `2>&1` aponta para o proprio `blkdev.list`, e nao para um log a parte
///
/// As outras receitas mandam o erro para o log da operacao. Aqui nao ha log
/// separado, e mandar o erro para o arquivo de saida e melhor do que parece:
/// falhando o `lsblk`, o `blkdev.list` fica com a mensagem dele em vez de
/// vazio, e a proxima sessao lê **qual** flag foi recusada em vez de deduzir.
/// Um arquivo com a mensagem de erro nao e lido como oraculo — o cabecalho nao
/// bate, e [`crate::blkdev::ler`] devolve lista vazia, que e o que ela devolve
/// para tudo o que nao entende.
fn montar_sondagem(pedido: &Pedido, placa: &NumeroDaPlaca) -> String {
    let marcador = pedido.operacao.marcador();
    let log = log_do_job(pedido.operacao, Sujeito::Computador(placa));
    let desfecho = arquivo_do_desfecho(pedido.operacao, Sujeito::Computador(placa));
    let saida = format!("{log}/{ARQUIVO_DA_SONDAGEM}");

    format!(
        "if lsblk {FLAGS_DE_SONDAGEM} > {saida} 2>&1; \
         then echo {marcador}=OK >> {desfecho}; \
         else echo {marcador}=FALHOU >> {desfecho}; fi"
    )
}

/// O miolo da limpeza (LP-1 a LP-3, WPC-677): o `wipefs` dentro de um `if`, e
/// depois o `lsblk` da sondagem, gravando na pasta dela.
///
/// ```text
/// if wipefs --all --types zfs_member /dev/<disco> > <log>/arca-wipefs.log 2>&1;
/// then echo ARCA_CLEAN=OK >> <desfecho>; else echo ARCA_CLEAN=FALHOU >> <desfecho>; fi;
/// mkdir -p <pasta da sondagem>; lsblk <flags> > <pasta da sondagem>/blkdev.list 2>&1
/// ```
///
/// # O que aqui rodou, e o que e codigo novo
///
/// | Parte | Origem |
/// |---|---|
/// | `wipefs --all --types zfs_member /dev/nvme0n1` | **Rodou a mao**, no terminal do Clonezilla 3.3.5-3 do `CARR`, em 07/12/2026 |
/// | O `lsblk` e as flags dele | Os da sondagem, que rodaram no marco da E12 |
/// | O `wipefs` dentro de uma receita, o `ARCA_CLEAN=`, o `arca-wipefs.log` | **Codigo novo** |
///
/// # O `lsblk` vem depois do `fi`, e nao dentro do `then`
///
/// Ele roda com o `wipefs` dando certo ou nao, porque o que ele responde e o
/// que o `arca resultado` precisa dizer nos dois casos: a sobra esta ou nao no
/// disco agora. E ele grava na pasta da **sondagem**, por cima do
/// `blkdev.list` dela, e nao na da limpeza: e ali que o `arca backup` procura o
/// nome e a sobra do disco, e a limpeza existe para ele passar sem um
/// `arca sondar` no meio. A medicao nova substitui a velha pela regra de SD-4.
///
/// O `mkdir -p` e de rede: o `arca clean` recusa o computador sem sondagem, e
/// a pasta ja existe. Sem ele, uma pasta que faltasse faria o `>` falhar e a
/// resposta sumir.
///
/// # O `wipefs` escreve o que apagou, e a tela nao distingue ensaio de gravacao
///
/// No `CARR` ele disse `16 bytes were erased at offset 0x3b9e604000
/// (zfs_member)`, e o `--no-act` diz a mesma frase. Por isso o juiz e a
/// sondagem de depois, e nao o texto dele: o `arca-wipefs.log` e registro
/// para quem for investigar, e o desfecho sai do codigo de saida (R-5).
fn montar_limpeza(pedido: &Pedido, placa: &NumeroDaPlaca, disco: &Disco) -> String {
    let marcador = pedido.operacao.marcador();
    let log = log_do_job(pedido.operacao, Sujeito::Computador(placa));
    let desfecho = arquivo_do_desfecho(pedido.operacao, Sujeito::Computador(placa));
    let sondagem = log_do_job(Operacao::Sondagem, Sujeito::Computador(placa));

    format!(
        "if wipefs --all --types {SOBRA_QUE_SE_TIRA} /dev/{disco} > {log}/{REGISTRO_DO_WIPEFS} 2>&1; \
         then echo {marcador}=OK >> {desfecho}; \
         else echo {marcador}=FALHOU >> {desfecho}; fi; \
         mkdir -p {sondagem}; \
         lsblk {FLAGS_DE_SONDAGEM} > {sondagem}/{ARQUIVO_DA_SONDAGEM} 2>&1"
    )
}

/// O arquivo em que a limpeza guarda o que o `wipefs` disse, na pasta do log
/// dela. Publico porque o `arca resultado` aponta para ele quando o `wipefs`
/// falha.
pub const REGISTRO_DO_WIPEFS: &str = "arca-wipefs.log";

/// O porteiro de C-2, sobre a string ja montada.
///
/// E a ultima barreira, e nao a primeira: [`crate::nome::Nome`] ja recusou o
/// que o usuario digitou, e [`Disco`] e [`Selo`] ja recusaram o que veio de
/// dentro. Esta funcao existe para o caso que nenhum dos tres previu — uma
/// peca nova acrescentada por uma etapa futura, um caminho montado errado.
///
/// # Por que recusa *toda* aspa, e nao aspa desbalanceada
///
/// Um par balanceado de aspas simples dentro do `bash -c '...'` **nao** e
/// inofensivo: a primeira fecha a string do `bash -c`, e a segunda abre outra.
/// O que sai disso e sintaticamente valido e semanticamente outra coisa.
/// Contar aspas so daria a impressao de estar checando.
pub fn validar(comando: &str) -> Result<(), RecusaDaReceita> {
    if comando.contains('|') {
        return Err(RecusaDaReceita::Pipe);
    }
    if comando.contains('\'') {
        return Err(RecusaDaReceita::AspaSimples);
    }
    if comando.contains('"') {
        return Err(RecusaDaReceita::AspaDupla);
    }

    // As duas primeiras antes do `$` solto, para a mensagem nomear a marca
    // que quem lê vai procurar na string.
    for marca in ["$(", "${", "`", "$"] {
        if comando.contains(marca) {
            return Err(RecusaDaReceita::SubstituicaoDeComando { marca });
        }
    }

    for caractere in comando.chars() {
        if caractere.is_control() {
            return Err(RecusaDaReceita::CaractereDeControle {
                codigo: caractere as u32,
            });
        }
        if !caractere.is_ascii() {
            return Err(RecusaDaReceita::NaoAscii { caractere });
        }
    }

    Ok(())
}

#[cfg(test)]
mod testes {
    use super::*;

    /// As tres receitas que rodaram em hardware, preservadas em
    /// `recursos/capturas/` — ver `PROVENIENCIA.md`.
    const BACKUP_02: &str = include_str!("../recursos/capturas/grub-backup-arca-teste-02.cfg");
    const BACKUP_03: &str = include_str!("../recursos/capturas/grub-backup-arca-teste-03.cfg");
    const RESTAURACAO_02: &str =
        include_str!("../recursos/capturas/grub-restauracao-arca-teste-02.cfg");
    /// O `ocs-sr --help` de cada versao que um dispositivo pode ter.
    ///
    /// A receita roda no Clonezilla que estiver no dispositivo, e nao no que
    /// este ARCA instalaria: um dispositivo preparado antes da WPC-658 continua
    /// com a `3.3.3-15`. Por isso o que a receita supoe do `ocs-sr` vale para
    /// as duas, e nao so para a mais nova.
    ///
    /// O da `3.3.3-15` saiu do live, em 20/08/2026. O da `3.3.5-3` saiu do
    /// `filesystem.squashfs` do zip, rodado num chroot no WSL em 06/12/2026 —
    /// o mesmo metodo deu o da `3.3.3-15` byte a byte. Ver `PROVENIENCIA.md`.
    const HELPS: [(&str, &str); 2] = [
        (
            "3.3.3-15",
            include_str!("../recursos/capturas/ocs-sr-help.txt"),
        ),
        (
            "3.3.5-3",
            include_str!("../recursos/capturas/ocs-sr-help-3.3.5-3.txt"),
        ),
    ];

    /// Se o help declara a opcao `flag`: numa linha de opcao, entre os nomes
    /// separados por virgula que vem antes da descricao — `-b, -batch,
    /// --batch      (DANGEROUS!) ...`.
    ///
    /// Procurar so o texto da opcao nao bastaria: `-p` aparece dentro de
    /// `-p0`, de `-pa` e de metade das descricoes. E a virgula sai do nome
    /// porque o help tem opcao sem nome longo, escrita `-k0,` e seguida so de
    /// espacos.
    fn declara(help: &str, flag: &str) -> bool {
        help.lines()
            .map(str::trim_start)
            .filter(|linha| linha.starts_with('-'))
            .any(|linha| {
                let nomes = linha.split("  ").next().unwrap_or_default();
                nomes.split(", ").any(|nome| {
                    nome.split(' ').next().map(|n| n.trim_end_matches(',')) == Some(flag)
                })
            })
    }

    /// O miolo do `bash -c '...'` de uma captura de `grub.cfg`.
    ///
    /// Extrai da captura em vez de repetir a string no teste: uma string
    /// repetida a mao prova que eu sei copiar, e o arquivo prova o que o
    /// hardware executou.
    fn receita_da_captura(grub_cfg: &str) -> String {
        const ABERTURA: &str = "ocs_live_run=\"bash -c '";
        const FECHAMENTO: &str = "'\"";

        let linha = grub_cfg
            .lines()
            .find(|linha| linha.contains(ABERTURA))
            .expect("a captura tem a linha $linux_cmd com a receita");

        let depois = &linha[linha.find(ABERTURA).unwrap() + ABERTURA.len()..];
        depois[..depois.find(FECHAMENTO).expect("a receita fecha")].to_string()
    }

    fn pedido(operacao: Operacao, nome: &str, disco: &str) -> Pedido {
        Pedido {
            computador: placa_do_wpc(),
            operacao,
            nome: Some(Nome::novo(nome).expect("nome valido")),
            disco: Some(Disco::novo(disco).expect("disco valido")),
            selo: Selo::novo("a3f1c9e07b2d4856").expect("selo valido"),
        }
    }

    fn backup() -> Receita {
        Receita::montar(&pedido(Operacao::Backup, "2026-08-22_Apps", "nvme0n1")).unwrap()
    }

    fn restauracao() -> Receita {
        Receita::montar(&pedido(Operacao::Restauracao, "2026-08-22_Apps", "nvme0n1")).unwrap()
    }

    /// A terceira, da E11. Sem disco: o `ocs-chkimg` opera sobre a imagem.
    fn verificacao() -> Receita {
        Receita::montar(&Pedido {
            computador: placa_do_wpc(),
            operacao: Operacao::Verificacao,
            nome: Some(Nome::novo("2026-08-22_Apps").expect("nome valido")),
            disco: None,
            selo: Selo::novo("a3f1c9e07b2d4856").expect("selo valido"),
        })
        .unwrap()
    }

    // ───────────────────────── transcricao ─────────────────────────
    //
    // Estes testes comparam com o que rodou em hardware, caractere a
    // caractere. Nenhum deles pode ser ajustado para passar: o oraculo e o
    // arquivo em `recursos/capturas/`.

    #[test]
    fn as_duas_capturas_de_backup_trazem_as_mesmas_flags() {
        // A premissa de tudo que vem depois: as duas execucoes de backup que
        // deram certo usaram a mesma sequencia de flags. Se divergissem, nao
        // haveria "o que rodou" no singular.
        for captura in [BACKUP_02, BACKUP_03] {
            assert!(
                receita_da_captura(captura).contains(FLAGS_DE_BACKUP),
                "a captura nao traz `{FLAGS_DE_BACKUP}`"
            );
        }
    }

    #[test]
    fn o_ocs_sr_do_backup_e_o_que_rodou_em_hardware() {
        let gerada =
            Receita::montar(&pedido(Operacao::Backup, "ARCA-TESTE-02", "nvme0n1")).unwrap();
        let original = receita_da_captura(BACKUP_02);

        let trecho = format!("ocs-sr {FLAGS_DE_BACKUP} savedisk ARCA-TESTE-02 nvme0n1");
        assert!(
            original.contains(&trecho),
            "o trecho nao esta na captura:\n  esperado: {trecho}\n  captura:  {original}"
        );
        assert!(
            gerada.comando().contains(&trecho),
            "a receita gerada nao traz o `ocs-sr` que rodou:\n{}",
            gerada.comando()
        );
    }

    #[test]
    fn o_ocs_chkimg_e_o_que_rodou_em_hardware() {
        // B-9 com saida redirecionada, transcrito de ARCA-TESTE-03 — a unica
        // das tres que redirecionou.
        let gerada =
            Receita::montar(&pedido(Operacao::Backup, "ARCA-TESTE-03", "nvme0n1")).unwrap();
        let original = receita_da_captura(BACKUP_03);

        let trecho = format!(
            "ocs-chkimg {FLAGS_DE_VERIFICACAO} {PARTIMAG} ARCA-TESTE-03 > {PARTIMAG}/ARCA-TESTE-03/{CHECK_LOG} 2>&1"
        );
        assert!(
            original.contains(&trecho),
            "o trecho nao esta na captura:\n  esperado: {trecho}\n  captura:  {original}"
        );
        assert!(
            gerada.comando().contains(&trecho),
            "a receita gerada nao traz o `ocs-chkimg` que rodou:\n{}",
            gerada.comando()
        );
    }

    #[test]
    fn o_ocs_sr_da_restauracao_muda_so_o_p_do_que_rodou() {
        // A unica divergencia deliberada com a restauracao validada:
        // `-p poweroff` vira `-p true`, porque S-4 e R-5 exigem escrever o
        // desfecho depois de o `ocs-sr` sair — e com `-p poweroff` a maquina
        // desliga antes do `echo`.
        let original = receita_da_captura(RESTAURACAO_02);
        let que_rodou = "ocs-sr -e1 auto -e2 -batch -j2 -k0 -iefi -p poweroff restoredisk ARCA-TESTE-02 nvme0n1";
        assert!(original.contains(que_rodou), "a captura mudou:\n{original}");

        let gerada =
            Receita::montar(&pedido(Operacao::Restauracao, "ARCA-TESTE-02", "nvme0n1")).unwrap();
        assert!(
            gerada.comando().contains(
                "ocs-sr -e1 auto -e2 -batch -j2 -k0 -iefi -p true restoredisk ARCA-TESTE-02 nvme0n1"
            ),
            "a receita gerada divergiu em mais do que o `-p`:\n{}",
            gerada.comando()
        );

        // E a diferenca e mesmo *so* essa: trocado o `-p`, as duas batem.
        assert_eq!(
            que_rodou.replace("-p poweroff", "-p true"),
            "ocs-sr -e1 auto -e2 -batch -j2 -k0 -iefi -p true restoredisk ARCA-TESTE-02 nvme0n1"
        );
    }

    #[test]
    fn os_parametros_de_boot_sao_os_das_tres_capturas() {
        // `ocs_repository`, `locales`, `keyboard-layouts` e `ocs_live_batch`
        // aparecem identicos nas tres — e sem eles a receita abre tela (§3.2).
        for captura in [BACKUP_02, BACKUP_03, RESTAURACAO_02] {
            let linha = captura
                .lines()
                .find(|linha| linha.contains("ocs_live_run=\"bash -c '"))
                .unwrap();

            for esperado in [
                "ocs_repository=\"dev:///LABEL=ARCAVAULT\"",
                "locales=en_US.UTF-8",
                "keyboard-layouts=NONE",
                "ocs_live_batch=\"yes\"",
            ] {
                assert!(linha.contains(esperado), "faltou `{esperado}` na captura");
            }
        }

        let parametros = backup().parametros_do_grub();
        for esperado in [
            "ocs_repository=\"dev:///LABEL=ARCAVAULT\"",
            "locales=en_US.UTF-8",
            "keyboard-layouts=NONE",
            "ocs_live_batch=\"yes\"",
        ] {
            assert!(
                parametros.contains(esperado),
                "faltou `{esperado}` nos parametros gerados:\n{parametros}"
            );
        }
    }

    #[test]
    fn a_receita_entra_no_ocs_live_run_como_nas_capturas() {
        // A forma da linha: `ocs_live_run="bash -c '<receita>'"`. E o que o
        // ADR-0002 decidiu e o que as tres capturas mostram.
        let receita = backup();
        let esperado = format!("ocs_live_run=\"bash -c '{}'\"", receita.comando());

        assert!(
            receita.parametros_do_grub().contains(&esperado),
            "a receita nao entra na linha como as capturas a escrevem:\n{}",
            receita.parametros_do_grub()
        );
    }

    #[test]
    fn o_destino_e_resolvido_por_label_e_nunca_por_letra() {
        // S-3. O `sda`/`nvme0n1` da receita e a **origem** do savedisk; o
        // destino e o `ocs_repository`, e ele e por LABEL.
        assert!(
            backup()
                .parametros_do_grub()
                .contains("dev:///LABEL=ARCAVAULT")
        );
    }

    #[test]
    fn nenhuma_receita_cita_o_rotulo_do_arcaboot() {
        // C-16 depende disto: o rotulo do `ARCABOOT` pode levar um nome porque
        // nenhuma receita o cita — o destino e o `ARCAVAULT`, por LABEL, e o
        // GRUB acha a propria raiz por arquivo (ADR-0027).
        for receita in [backup(), restauracao(), verificacao(), sondagem()] {
            let parametros = receita.parametros_do_grub();
            assert!(
                parametros.contains("dev:///LABEL=ARCAVAULT"),
                "{parametros}"
            );
            assert_eq!(parametros.matches("LABEL=").count(), 1, "{parametros}");
            assert!(
                !parametros.to_ascii_uppercase().contains("ARCABOOT"),
                "{parametros}"
            );
        }
    }

    // ───────────────────────── codigo novo ─────────────────────────
    //
    // Daqui para baixo nao havia original. Nenhuma receita real escreveu
    // `arca-fim.txt`, nenhuma usou `if/then/else`, nenhuma gravou selo. Estes
    // testes cobram a forma que se quer, e o marco da E7 e da E8 a confirmou
    // em hardware **pelo lado do backup**, em 22/08/2026: o `arca-fim.txt`
    // com selo e `ARCA_FIM` esta em `recursos/capturas/`.
    //
    // Pelo lado da **restauracao** continua sem original, e e o marco da E9 —
    // que muda o marcador (`ARCA_RESTORE=`) e o redirecionamento do
    // `arca-restore.log`, e nao a forma.

    #[test]
    fn nenhuma_receita_real_escreveu_arca_fim_txt() {
        // O achado que muda a etapa, provado aqui para nao virar folclore: o
        // mecanismo de desfecho de que a E5 e a E8 dependem nunca rodou. O
        // `arca-fim.txt` que existe no dispositivo veio de trabalho manual, o
        // mesmo padrao que o ADR-0003 registrou para o `ARCA_VEREDITO=`.
        for captura in [BACKUP_02, BACKUP_03, RESTAURACAO_02] {
            let original = receita_da_captura(captura);
            assert!(
                !original.contains(ARCA_FIM),
                "uma receita real escreve arca-fim.txt, e isto muda o que a E3 pode chamar de transcricao:\n{original}"
            );
            assert!(
                !original.contains("ARCA_SELO"),
                "uma receita real grava selo:\n{original}"
            );
            assert!(
                !original.contains("if "),
                "uma receita real usa if/then/else:\n{original}"
            );
        }
    }

    #[test]
    fn a_receita_grava_o_selo_na_primeira_linha_do_desfecho() {
        // §4.3: o Clonezilla devolve o selo na primeira linha do
        // `arca-fim.txt`. O `>` inicial e o que garante que ela e a primeira.
        //
        // Desde a WPC-675 o arquivo e citado pelo nome, depois do `cd` para a
        // pasta do log: e o mesmo arquivo, e o `cd` vem antes.
        let receita = backup();
        let comando = receita.comando();
        let cd = comando
            .find(&format!(
                "cd {PARTIMAG}/{ARCA_LOGS}/backup-2026-08-22_Apps;"
            ))
            .expect("a receita entra na pasta do log");
        let selo = comando
            .find(&format!("echo ARCA_SELO=a3f1c9e07b2d4856 > {ARCA_FIM};"))
            .expect("a receita grava o selo com `>`");
        assert!(cd < selo, "{comando}");
    }

    #[test]
    fn o_desfecho_sai_do_codigo_de_saida_e_nunca_de_um_encadeamento() {
        // R-5. Encadear com `;` nao olha codigo de saida: uma falha deixaria
        // exatamente o mesmo rastro de um sucesso.
        for receita in [backup(), restauracao()] {
            let comando = receita.comando();
            let marcador = receita.operacao().marcador();

            assert!(
                comando.contains("if ocs-sr "),
                "a operacao nao esta dentro de um `if`:\n{comando}"
            );
            assert!(
                comando.contains(&format!("echo {marcador}=OK >>")),
                "faltou o ramo de exito:\n{comando}"
            );
            assert!(
                comando.contains(&format!("echo {marcador}=FALHOU >>")),
                "faltou o ramo de falha:\n{comando}"
            );
        }
    }

    #[test]
    fn a_receita_fecha_com_arca_fim_para_o_truncado_ser_reconhecivel() {
        // §5.5: "selo bate, sem ARCA_FIM" e desligamento no meio, e e falha.
        // Sem esta linha, truncado e completo sao indistinguiveis.
        for receita in [backup(), restauracao()] {
            assert!(
                receita.comando().contains("echo ARCA_FIM >>"),
                "{}",
                receita.comando()
            );
        }
    }

    #[test]
    fn a_verificacao_grava_o_veredito_com_marcador() {
        // ADR-0003: o marcador `ARCA_VEREDITO=` decide quando esta presente.
        // A E3 e quem o escreve — e e por isso que a decisao era desta etapa.
        let receita = backup();
        let comando = receita.comando();
        assert!(
            comando.contains("echo ARCA_VEREDITO=APROVADA >>"),
            "{comando}"
        );
        assert!(
            comando.contains("echo ARCA_VEREDITO=REPROVADA >>"),
            "{comando}"
        );
    }

    #[test]
    fn o_veredito_vai_para_dentro_da_pasta_da_imagem() {
        // E de la que `crate::imagens` o lê. Escrever em outro lugar faria o
        // `arca list` dizer "sem veredito" sobre toda imagem nova.
        assert!(
            backup()
                .comando()
                .contains(&format!("{PARTIMAG}/2026-08-22_Apps/{CHECK_LOG}")),
            "{}",
            backup().comando()
        );
    }

    #[test]
    fn a_verificacao_so_roda_se_houve_o_que_verificar() {
        // Com o `savedisk` falhando, a pasta da imagem pode nem existir: o
        // redirecionamento do `ocs-chkimg` falharia, e o ramo `else` dele
        // falharia junto. A verificacao mora dentro do ramo de exito.
        let receita = backup();
        let comando = receita.comando();

        let exito = comando.find("echo ARCA_BACKUP=OK").expect("ramo de exito");
        let falha = comando
            .find("echo ARCA_BACKUP=FALHOU")
            .expect("ramo de falha");
        let verificacao = comando.find("ocs-chkimg").expect("a verificacao de B-9");

        assert!(
            exito < verificacao && verificacao < falha,
            "a verificacao tem de estar entre o `then` e o `else` do backup:\n{comando}"
        );
    }

    #[test]
    fn a_restauracao_nao_verifica_nada_porque_nao_ha_o_que_verificar() {
        // B-9 e do backup. Na restauracao nao ha imagem nova para conferir —
        // e e por isso que P-6 dói mais la (ver o plano).
        assert!(!restauracao().comando().contains("ocs-chkimg"));
    }

    #[test]
    fn a_receita_espera_antes_de_desligar() {
        // As quatro: o ramo das recusas cai no `poweroff` do fim em todas, e
        // ele so vem depois da espera.
        for receita in [backup(), restauracao(), verificacao(), sondagem()] {
            let comando = receita.comando();
            assert!(
                comando.ends_with(&format!("sleep {ESPERA_NO_FIM}; poweroff")),
                "{comando}"
            );
        }
    }

    #[test]
    fn o_log_do_job_e_criado_antes_de_qualquer_escrita_nele() {
        // Sem o `mkdir -p`, o primeiro `>` falha e o desfecho inteiro se
        // perde. A receita de ARCA-TESTE-03 usou `mkdir -p` pelo mesmo motivo.
        for receita in [backup(), restauracao()] {
            let comando = receita.comando();
            let esperado = format!(
                "mkdir -p {PARTIMAG}/{ARCA_LOGS}/{}-2026-08-22_Apps;",
                receita.operacao().nome()
            );
            assert!(comando.starts_with(&esperado), "{comando}");
        }
    }

    #[test]
    fn o_backup_e_a_restauracao_da_mesma_imagem_nao_dividem_o_desfecho() {
        // Toda receita comeca truncando o proprio `arca-fim.txt` com um `>`.
        // Com o caminho dependendo so do nome da imagem, um `arca restore X`
        // rodado antes de o backup de X ser colhido apagaria o desfecho dele
        // — e o §5.5 leria um backup bem-sucedido como desfecho ausente. O
        // selo nao salva isso: ele julga um desfecho encontrado, e nao serve
        // para nada quando o arquivo ja foi por cima.
        let nome = Nome::novo("2026-08-22_Apps").unwrap();

        assert_ne!(
            arquivo_do_desfecho(Operacao::Backup, Sujeito::Imagem(&nome)),
            arquivo_do_desfecho(Operacao::Restauracao, Sujeito::Imagem(&nome))
        );
    }

    #[test]
    fn o_desfecho_da_restauracao_mora_fora_da_imagem() {
        // §10.2: o `LOG` mora no `ARCAVAULT`, que a restauracao nao toca — a
        // imagem substitui o `nvme0n1`, e o desfecho sobrevive num disco que
        // nao estava no caminho.
        let receita = restauracao();
        let comando = receita.comando();
        assert!(
            comando.contains(&format!(
                "{PARTIMAG}/{ARCA_LOGS}/restauracao-2026-08-22_Apps/{ARCA_FIM}"
            )),
            "{comando}"
        );
        assert!(
            !comando.contains(&format!("{PARTIMAG}/2026-08-22_Apps/")),
            "o desfecho da restauracao nao pode morar dentro da imagem, que e a origem:\n{comando}"
        );
    }

    // ───────────────────────── C-2, o porteiro ─────────────────────────

    // ───────────── as duas travas de S-7, da WPC-675 ─────────────
    //
    // O que se cobra aqui e a forma; o que o bash faz com ela e o
    // `recursos/ensaio-da-receita.sh`; e o que o Clonezilla fez com ela, no
    // marco do WPC-676 (08/12/2026), e `tests/e8_colher_o_desfecho.rs`.

    /// O miolo de cada receita, como era antes das travas: o `if` da operacao
    /// inteiro, com os caminhos absolutos. Literal, e nao montado pelo codigo,
    /// para que o teste discorde do codigo se o miolo mudar.
    const MIOLO_DO_BACKUP: &str = "if ocs-sr -q2 -j2 -z9p -i 4096 -gm -sfsck -senc -batch -p true savedisk 2026-08-22_Apps nvme0n1; then echo ARCA_BACKUP=OK >> /home/partimag/ARCA-LOGS/backup-2026-08-22_Apps/arca-fim.txt; if ocs-chkimg -b -or /home/partimag 2026-08-22_Apps > /home/partimag/2026-08-22_Apps/arca-check.log 2>&1; then echo ARCA_VEREDITO=APROVADA >> /home/partimag/2026-08-22_Apps/arca-check.log; else echo ARCA_VEREDITO=REPROVADA >> /home/partimag/2026-08-22_Apps/arca-check.log; fi; else echo ARCA_BACKUP=FALHOU >> /home/partimag/ARCA-LOGS/backup-2026-08-22_Apps/arca-fim.txt; fi";
    const MIOLO_DA_RESTAURACAO: &str = "if ocs-sr -e1 auto -e2 -batch -j2 -k0 -iefi -p true restoredisk 2026-08-22_Apps nvme0n1 > /home/partimag/ARCA-LOGS/restauracao-2026-08-22_Apps/arca-restore.log 2>&1; then echo ARCA_RESTORE=OK >> /home/partimag/ARCA-LOGS/restauracao-2026-08-22_Apps/arca-fim.txt; else echo ARCA_RESTORE=FALHOU >> /home/partimag/ARCA-LOGS/restauracao-2026-08-22_Apps/arca-fim.txt; fi";
    const MIOLO_DA_VERIFICACAO: &str = "if ocs-chkimg -b -or /home/partimag 2026-08-22_Apps >> /home/partimag/2026-08-22_Apps/arca-check.log 2>&1; then echo ARCA_VEREDITO=APROVADA >> /home/partimag/2026-08-22_Apps/arca-check.log; echo ARCA_VERIFY=OK >> /home/partimag/ARCA-LOGS/verificacao-2026-08-22_Apps/arca-fim.txt; else echo ARCA_VEREDITO=REPROVADA >> /home/partimag/2026-08-22_Apps/arca-check.log; echo ARCA_VERIFY=FALHOU >> /home/partimag/ARCA-LOGS/verificacao-2026-08-22_Apps/arca-fim.txt; fi";
    const MIOLO_DA_SONDAGEM: &str = "if lsblk -i -o KNAME,NAME,SIZE,TYPE,FSTYPE,MOUNTPOINT,MODEL > /home/partimag/ARCA-LOGS/sondagem-4C4C4544-0042-3510-8052-B4C04F4D3732/blkdev.list 2>&1; then echo ARCA_PROBE=OK >> /home/partimag/ARCA-LOGS/sondagem-4C4C4544-0042-3510-8052-B4C04F4D3732/arca-fim.txt; else echo ARCA_PROBE=FALHOU >> /home/partimag/ARCA-LOGS/sondagem-4C4C4544-0042-3510-8052-B4C04F4D3732/arca-fim.txt; fi";

    /// O miolo da limpeza (WPC-677), literal pelo motivo dos outros: e a
    /// forma que o `wipefs` medido a mao no `CARR` ganhou dentro da receita.
    const MIOLO_DA_LIMPEZA: &str = "if wipefs --all --types zfs_member /dev/nvme0n1 > /home/partimag/ARCA-LOGS/limpeza-4C4C4544-0042-3510-8052-B4C04F4D3732/arca-wipefs.log 2>&1; then echo ARCA_CLEAN=OK >> /home/partimag/ARCA-LOGS/limpeza-4C4C4544-0042-3510-8052-B4C04F4D3732/arca-fim.txt; else echo ARCA_CLEAN=FALHOU >> /home/partimag/ARCA-LOGS/limpeza-4C4C4544-0042-3510-8052-B4C04F4D3732/arca-fim.txt; fi; mkdir -p /home/partimag/ARCA-LOGS/sondagem-4C4C4544-0042-3510-8052-B4C04F4D3732; lsblk -i -o KNAME,NAME,SIZE,TYPE,FSTYPE,MOUNTPOINT,MODEL > /home/partimag/ARCA-LOGS/sondagem-4C4C4544-0042-3510-8052-B4C04F4D3732/blkdev.list 2>&1";

    /// O que vem depois do miolo nas receitas que reiniciam (WPC-671).
    /// Literal pelo motivo dos miolos acima.
    const FECHO_QUE_REINICIA: &str = "; echo ARCA_FIM >> arca-fim.txt; sleep 20; reboot; exit";

    #[test]
    fn as_quatro_receitas_sao_o_miolo_de_antes_dentro_das_duas_travas() {
        // S-7, na letra do criterio: as travas so envolvem o miolo, e o miolo
        // fica byte a byte como estava antes da WPC-675. Desde a WPC-671 tres
        // delas fecham o ramo do miolo reiniciando; o backup, nao, e a receita
        // dele e a mesma que rodou no marco do WPC-676.
        for (receita, pasta, miolo, fecho) in [
            (backup(), "backup-2026-08-22_Apps", MIOLO_DO_BACKUP, ""),
            (
                restauracao(),
                "restauracao-2026-08-22_Apps",
                MIOLO_DA_RESTAURACAO,
                FECHO_QUE_REINICIA,
            ),
            (
                verificacao(),
                "verificacao-2026-08-22_Apps",
                MIOLO_DA_VERIFICACAO,
                FECHO_QUE_REINICIA,
            ),
            (
                sondagem(),
                "sondagem-4C4C4544-0042-3510-8052-B4C04F4D3732",
                MIOLO_DA_SONDAGEM,
                FECHO_QUE_REINICIA,
            ),
            (
                limpeza(),
                "limpeza-4C4C4544-0042-3510-8052-B4C04F4D3732",
                MIOLO_DA_LIMPEZA,
                FECHO_QUE_REINICIA,
            ),
        ] {
            let esperado = format!(
                "mkdir -p /home/partimag/ARCA-LOGS/{pasta}; cd /home/partimag/ARCA-LOGS/{pasta}; \
                 if grep -qs a3f1c9e07b2d4856 arca-fim.txt; \
                 then echo ARCA: este job ja rodou e nada foi feito agora. Rode arca resultado no Windows.; \
                 else echo ARCA_SELO=a3f1c9e07b2d4856 > arca-fim.txt; \
                 dmidecode -s system-uuid > arca-placa.txt 2>&1; \
                 if grep -qi 4C4C4544-0042-3510-8052-B4C04F4D3732 arca-placa.txt; \
                 then {miolo}{fecho}; \
                 else echo ARCA_COMPUTADOR=OUTRO >> arca-fim.txt; \
                 echo ARCA: este job foi armado noutro computador e nada foi feito neste.; fi; \
                 echo ARCA_FIM >> arca-fim.txt; fi; sleep 20; poweroff"
            );
            assert_eq!(receita.comando(), esperado, "{}", receita.operacao().nome());
        }
    }

    #[test]
    fn so_o_backup_desliga_depois_de_rodar_o_miolo() {
        // SD-1, V-2 e R-4 na forma da WPC-671, a decisao de 08/12/2026:
        // sondagem, verificacao e restauracao voltam ao Windows sozinhas; o
        // backup da noite desliga, porque quem o arma vai embora (ADR-0032).
        for (receita, reinicia) in [
            (backup(), false),
            (restauracao(), true),
            (verificacao(), true),
            (sondagem(), true),
            (limpeza(), true),
        ] {
            let comando = receita.comando();
            assert_eq!(
                comando.contains("reboot"),
                reinicia,
                "{}: {comando}",
                receita.operacao().nome()
            );
            assert_eq!(receita.operacao().reinicia_ao_terminar(), reinicia);
        }
    }

    #[test]
    fn o_reboot_mora_no_ramo_do_miolo_e_as_recusas_desligam() {
        // S-7, e o cuidado do comentario de 07/12/2026 no WPC-671: uma recusa
        // que reiniciasse poria um firmware que insiste no HD num ciclo sem fim —
        // boot, "ja rodou", reboot, boot. As duas recusas continuam caindo no
        // `poweroff` do fim, e o `reboot` fica entre o `then` da trava 2 e o
        // `else` dela.
        for receita in [restauracao(), verificacao(), sondagem(), limpeza()] {
            let comando = receita.comando();
            let trava_2 = comando
                .find("arca-placa.txt; then ")
                .expect("o then da trava 2");
            let reinicio = comando.find("reboot").expect("o reboot");
            let recusa = comando
                .find("else echo ARCA_COMPUTADOR=OUTRO")
                .expect("o else da trava 2");

            assert!(trava_2 < reinicio && reinicio < recusa, "{comando}");
            assert!(comando.ends_with("; sleep 20; poweroff"), "{comando}");
        }
    }

    #[test]
    fn o_reinicio_sai_do_shell_para_nao_cair_no_poweroff() {
        // O `reboot`, como o `poweroff`, pede o reinicio e devolve o controle
        // ao bash. Sem o `exit` o shell seguiria para o `ARCA_FIM` de novo e
        // para o `sleep 20; poweroff` do fim, e um desligamento disputaria o
        // reinicio. E o `ARCA_FIM` vem antes do `reboot`: sem ele o desfecho
        // seria lido como truncado (§5.5).
        for receita in [restauracao(), verificacao(), sondagem(), limpeza()] {
            let comando = receita.comando();
            assert!(
                comando.contains("echo ARCA_FIM >> arca-fim.txt; sleep 20; reboot; exit;"),
                "{comando}"
            );
            assert_eq!(comando.matches("reboot").count(), 1, "{comando}");
        }
    }

    #[test]
    fn a_trava_do_computador_compara_com_a_placa_de_quem_armou() {
        // A receita do NOTE procura a placa do NOTE, e nao a do WPC: e a placa
        // do pedido, e nao uma fixa.
        let do_note = Receita::montar(&Pedido {
            computador: NumeroDaPlaca::novo(crate::duplos::PLACA_DO_NOTE).unwrap(),
            ..pedido(Operacao::Backup, "2026-08-22_Apps", "nvme0n1")
        })
        .unwrap();
        assert!(
            do_note.comando().contains(&format!(
                "if grep -qi {} arca-placa.txt;",
                crate::duplos::PLACA_DO_NOTE
            )),
            "{}",
            do_note.comando()
        );
        assert!(
            !do_note.comando().contains(crate::duplos::PLACA_DO_WPC),
            "{}",
            do_note.comando()
        );
    }

    #[test]
    fn a_receita_montada_passa_pelo_proprio_validador() {
        for receita in [backup(), restauracao()] {
            assert_eq!(validar(receita.comando()), Ok(()));
        }
    }

    #[test]
    fn as_receitas_que_rodaram_em_hardware_passam_pelo_validador() {
        // Se o validador recusasse o que ja rodou, ele estaria errado —
        // recusar demais custa tanto quanto recusar de menos.
        for captura in [BACKUP_02, BACKUP_03, RESTAURACAO_02] {
            let original = receita_da_captura(captura);
            assert_eq!(
                validar(&original),
                Ok(()),
                "recusou o que rodou: {original}"
            );
        }
    }

    #[test]
    fn pipe_e_recusado() {
        // §3.2: medido. O Clonezilla descarta a string e abre o menu.
        assert_eq!(validar("ocs-sr | tee /log"), Err(RecusaDaReceita::Pipe));
        assert_eq!(validar("a || b"), Err(RecusaDaReceita::Pipe));
    }

    #[test]
    fn redirecionamento_simples_continua_valendo() {
        // A decisao 2 do plano: sem pipes, so `>` e `>>`. E `2>&1`, que as
        // tres capturas usam.
        assert_eq!(validar("echo x > /a; echo y >> /a; cmd > /b 2>&1"), Ok(()));
    }

    #[test]
    fn aspa_simples_e_recusada() {
        assert_eq!(validar("echo 'oi'"), Err(RecusaDaReceita::AspaSimples));
    }

    #[test]
    fn aspa_dupla_e_recusada() {
        assert_eq!(validar("echo \"oi\""), Err(RecusaDaReceita::AspaDupla));
    }

    #[test]
    fn substituicao_de_comando_e_recusada() {
        // O que se validou deixaria de ser o que roda.
        assert!(matches!(
            validar("echo $(whoami)"),
            Err(RecusaDaReceita::SubstituicaoDeComando { .. })
        ));
        assert!(matches!(
            validar("echo `whoami`"),
            Err(RecusaDaReceita::SubstituicaoDeComando { .. })
        ));
        assert!(matches!(
            validar("echo ${HOME}"),
            Err(RecusaDaReceita::SubstituicaoDeComando { .. })
        ));
    }

    #[test]
    fn quebra_de_linha_e_recusada() {
        // A receita e uma linha so do `grub.cfg`. Uma quebra dentro dela
        // transformaria o resto em outra diretiva do grub.
        assert!(matches!(
            validar("echo a\necho b"),
            Err(RecusaDaReceita::CaractereDeControle { .. })
        ));
        assert!(matches!(
            validar("echo a\r\necho b"),
            Err(RecusaDaReceita::CaractereDeControle { .. })
        ));
    }

    #[test]
    fn caractere_nao_ascii_e_recusado() {
        assert!(matches!(
            validar("echo Antônio"),
            Err(RecusaDaReceita::NaoAscii { .. })
        ));
    }

    // ────────────── a verificacao armada, etapa E11 (V-2) ──────────────

    #[test]
    fn a_verificacao_transcreve_o_ocs_chkimg_da_captura() {
        // O unico pedaco desta receita que tem original: a chamada do
        // `ocs-chkimg`, tirada de `grub-backup-arca-teste-03.cfg` e ja usada
        // pela receita de backup desde a E3. O oraculo e o arquivo.
        let comando = verificacao().comando().to_string();

        assert!(
            comando.contains("ocs-chkimg -b -or /home/partimag 2026-08-22_Apps"),
            "{comando}"
        );
        assert!(
            !comando.contains("savedisk") && !comando.contains("restoredisk"),
            "a verificacao nao toca em disco nenhum: {comando}"
        );
        assert!(
            !comando.contains("ocs-sr"),
            "o `ocs-sr` nao entra nesta receita: {comando}"
        );
    }

    #[test]
    fn a_verificacao_acrescenta_ao_check_log_em_vez_de_trunca_lo() {
        // **A diferenca que separa esta receita da de backup.** La o
        // redirecionamento e `>`, porque a imagem acabou de nascer e o log nao
        // existe. Aqui ele existe — e o veredito do backup que criou a imagem
        // —, e o `>` o destruiria: o §6.3 mostra `Imagem de origem: APROVADA —
        // veredito do backup que a criou`, e a frase viraria mentira.
        //
        // Pior: o `>` **trunca ao abrir**, antes de o comando rodar (§5.5,
        // medido). Um desligamento nessa janela deixaria uma imagem boa com o
        // log em zero byte, e ela apareceria `sem veredito` na listagem.
        let comando = verificacao().comando().to_string();

        assert!(
            comando.contains(">> /home/partimag/2026-08-22_Apps/arca-check.log 2>&1"),
            "a verificacao tem de ACRESCENTAR ao arca-check.log: {comando}"
        );
        // Com o espaco na frente, para nao casar dentro do proprio `>>` — que
        // e o que este teste pegou de si mesmo na primeira vez que rodou.
        assert!(
            !comando.contains(" > /home/partimag/2026-08-22_Apps/arca-check.log 2>&1"),
            "sobrou um `>` truncando o log: {comando}"
        );

        // E o backup continua com `>`, que e o certo la: a pasta da imagem
        // acabou de nascer, e o log com ela.
        let do_backup = backup().comando().to_string();
        assert!(
            do_backup.contains(" > /home/partimag/2026-08-22_Apps/arca-check.log 2>&1"),
            "a receita de backup nao pode ter mudado junto: {do_backup}"
        );
        assert!(
            !do_backup.contains(">> /home/partimag/2026-08-22_Apps/arca-check.log 2>&1"),
            "o backup nao acrescenta, ele cria: {do_backup}"
        );
    }

    #[test]
    fn a_verificacao_escreve_o_desfecho_e_o_veredito_nos_dois_ramos() {
        // O `ARCA_VERIFY=` e **codigo novo** — nenhuma receita real o
        // escreveu. O que ele acompanha e transcricao: o `if` sobre o
        // `ocs-chkimg` escrevendo `ARCA_VEREDITO=` rodou em 22/08/2026, dentro
        // do ramo de exito do backup.
        let comando = verificacao().comando().to_string();

        for marca in [
            "ARCA_VERIFY=OK",
            "ARCA_VERIFY=FALHOU",
            "ARCA_VEREDITO=APROVADA",
            "ARCA_VEREDITO=REPROVADA",
        ] {
            assert!(comando.contains(marca), "falta `{marca}`: {comando}");
        }
    }

    #[test]
    fn a_verificacao_tem_pasta_de_log_propria() {
        // **A razao de a verificacao ser uma `Operacao` e nao reusar
        // `Backup`.** Toda receita comeca truncando o proprio `arca-fim.txt`
        // com um `>`; dividir a pasta faria a verificacao apagar o desfecho de
        // um backup ainda nao colhido. A revisao da E3 pegou exatamente isto
        // entre o backup e a restauracao, e o selo nao cobre — ele julga um
        // desfecho **encontrado**.
        let nome = Nome::novo("2026-08-22_Apps").unwrap();
        assert_eq!(
            pasta_do_log(Operacao::Verificacao, Sujeito::Imagem(&nome)),
            "verificacao-2026-08-22_Apps"
        );

        let placa = placa_do_wpc();
        let quatro = [
            pasta_do_log(Operacao::Backup, Sujeito::Imagem(&nome)),
            pasta_do_log(Operacao::Restauracao, Sujeito::Imagem(&nome)),
            pasta_do_log(Operacao::Verificacao, Sujeito::Imagem(&nome)),
            pasta_do_log(Operacao::Sondagem, Sujeito::Computador(&placa)),
        ];
        let unicas: std::collections::BTreeSet<&String> = quatro.iter().collect();
        assert_eq!(unicas.len(), 4, "as quatro pastas tem de ser diferentes");
    }

    // ─────────────────── a quarta receita, da etapa E12 ───────────────────

    /// A lista de colunas que o `-o` da receita passa ao `lsblk`, **inteira**.
    ///
    /// Existe para que a comparacao seja por **igualdade**: procurar a lista
    /// como substring aceita uma coluna a mais no fim, e foi assim que a falha
    /// forcada de 24/08/2026 atravessou o teste que guarda a reconstrucao.
    fn colunas_do_lsblk(comando: &str) -> String {
        const MARCA: &str = "-o ";
        let depois = &comando[comando.find(MARCA).expect("a receita tem `-o `") + MARCA.len()..];
        depois
            .split_whitespace()
            .next()
            .expect("ha algo depois do `-o`")
            .to_string()
    }

    use crate::duplos::placa_do_wpc;

    /// A sondagem do `WPC`. Sem nome e sem disco: ela lê os discos do
    /// computador, e grava na pasta dele.
    fn sondagem() -> Receita {
        Receita::montar(&Pedido {
            computador: placa_do_wpc(),
            operacao: Operacao::Sondagem,
            nome: None,
            disco: None,
            selo: Selo::novo("a3f1c9e07b2d4856").expect("selo valido"),
        })
        .expect("a receita da sondagem monta")
    }

    #[test]
    fn a_sondagem_nao_chama_programa_nenhum_do_clonezilla() {
        // SD-1, e e o que faz esta ser a unica etapa deste projeto cujo pior
        // caso nao envolve gravacao: sem `ocs-sr` nao ha `savedisk` nem
        // `restoredisk`, e nada e escrito fora do `ARCAVAULT`.
        let comando = sondagem().comando().to_string();

        for programa in ["ocs-sr", "ocs-chkimg", "savedisk", "restoredisk"] {
            assert!(
                !comando.contains(programa),
                "a sondagem chama `{programa}`: {comando}"
            );
        }
        assert!(comando.contains("lsblk"), "{comando}");
    }

    #[test]
    fn a_sondagem_poe_o_lsblk_dentro_de_um_if() {
        // **R-5, e a primeira forma escrita desta receita nao o tinha.** A
        // proposta encadeava com `;`, e o `;` nao olha codigo de saida: com o
        // `lsblk` falhando — uma flag que esta versao do util-linux nao conheca
        // basta —, o desfecho diria `OK` assim mesmo.
        //
        // O estrago e uma contradicao dentro da mesma sessao: o `arca resultado`
        // diria que a sondagem concluiu, e a tela seguinte diria
        // `Disco de origem ... POR DETERMINAR`.
        let comando = sondagem().comando().to_string();

        assert!(comando.contains("if lsblk "), "{comando}");
        assert!(comando.contains("then echo ARCA_PROBE=OK"), "{comando}");
        assert!(comando.contains("else echo ARCA_PROBE=FALHOU"), "{comando}");

        // E a forma que a proposta tinha nao pode voltar por descuido: um
        // `lsblk ... > ...; echo OK` e exatamente o que este teste proibe.
        assert!(
            !comando.contains(&format!("{ARQUIVO_DA_SONDAGEM}; echo")),
            "o `;` voltou entre o lsblk e o echo: {comando}"
        );
    }

    #[test]
    fn as_colunas_do_lsblk_sao_as_do_cabecalho_capturado() {
        // **Reconstrucao, e nao transcricao.** Temos o resultado — o
        // `blkdev.list` de dentro das imagens — e nao a linha de comando que o
        // produziu, que mora nos scripts dentro do `filesystem.squashfs`.
        //
        // O teste confere a reconstrucao contra o **original**: cada coluna do
        // cabecalho capturado tem de estar no `-o`, e na mesma ordem. Escrever
        // as colunas a mao aqui provaria que eu sei copiar a constante; ler do
        // arquivo prova que ela reproduz o que o Clonezilla escreveu.
        const CABECALHO: &str =
            "KNAME     NAME          SIZE TYPE FSTYPE   MOUNTPOINT                           MODEL";

        let comando = sondagem().comando().to_string();
        let colunas: Vec<&str> = CABECALHO.split_whitespace().collect();

        // **Por igualdade, e nao por `contains`.** A primeira versao deste
        // teste procurava `-o <colunas>` como substring, e uma coluna **a
        // mais** passava por ela: `-o A,B,C,D` contem `-o A,B,C`.
        //
        // Isso nao e hipotetico — foi medido. A falha forcada de 24/08/2026
        // acrescentou `FLAGQUENAOEXISTE` ao fim da lista para fazer o `lsblk`
        // recusar a receita, e **esta assercao passou**. O unico teste que
        // pegou a mutacao foi o do ensaio em bash, e por acaso.
        assert_eq!(
            colunas_do_lsblk(&comando),
            colunas.join(","),
            "as colunas nao batem com o cabecalho de `{CABECALHO}`: {comando}"
        );

        // E o `-i`, que e o que mantem a arvore em ASCII: o boot passa
        // `locales=en_US.UTF-8`, e sem ele o `lsblk` desenharia a arvore com os
        // simbolos de caixa do Unicode — o arquivo deixaria de ter a forma do
        // que ele imita.
        assert!(comando.contains("lsblk -i "), "{comando}");
    }

    #[test]
    fn a_sondagem_escreve_o_erro_do_lsblk_dentro_do_proprio_arquivo() {
        // O que torna a reconstrucao das flags aceitavel: o modo de falha e
        // **barato e visivel**. Com `2>&1` apontando para o `blkdev.list`, uma
        // flag recusada deixa a mensagem do `lsblk` no dispositivo em vez de
        // sumir com o `poweroff` — e a proxima sessao lê qual foi.
        let comando = sondagem().comando().to_string();
        assert!(
            comando.contains(&format!("{ARQUIVO_DA_SONDAGEM} 2>&1")),
            "{comando}"
        );
    }

    #[test]
    fn a_sondagem_escreve_no_partimag_antes_de_qualquer_outra_coisa() {
        // **O unico pressuposto genuinamente novo da sondagem**, e ele ja tinha
        // original: se o repositorio nao estivesse montado neste instante, o
        // `mkdir` criaria a pasta no tmpfs da RAM e o `poweroff` levaria tudo
        // embora — falha silenciosa, sem nada no dispositivo para investigar.
        //
        // Quem monta o `/home/partimag` e o `ocs_repository=` do boot, e nao o
        // `ocs-sr`. A prova e da E11: a receita da verificacao tem esta mesma
        // forma e rodou em 23/08/2026, e os 51 bytes de
        // `recursos/capturas/arca-fim-verificacao-2026-08-22_Apps.txt` sairam
        // dos dois primeiros passos dela.
        //
        // As travas da WPC-675 entraram entre o selo e o `lsblk`, e o
        // pressuposto e o mesmo: o primeiro passo escreve no repositorio.
        let comando = sondagem().comando().to_string();
        let passos: Vec<&str> = comando.split("; ").collect();

        assert!(
            passos[0].starts_with("mkdir -p /home/partimag/"),
            "{comando}"
        );
        let selo = comando.find("echo ARCA_SELO=").expect("o selo");
        let lsblk = comando.find("if lsblk").expect("o lsblk");
        assert!(selo < lsblk, "{comando}");
    }

    #[test]
    fn a_sondagem_grava_o_blkdev_list_ao_lado_do_proprio_desfecho() {
        // SD-4: os dois arquivos juntos, na pasta do computador (WPC-663).
        // `ARCA-LOGS` esta **fora** da listagem de imagens
        // (`imagens::RESERVADAS`), e por isso um `blkdev.list` ali nao vira
        // imagem nem residuo no `arca list`.
        let comando = sondagem().comando().to_string();
        let pasta = format!("sondagem-{}", crate::duplos::PLACA_DO_WPC);

        assert!(
            comando.contains(&format!("/home/partimag/ARCA-LOGS/{pasta}/blkdev.list")),
            "{comando}"
        );
        assert!(
            comando.contains(&format!("/home/partimag/ARCA-LOGS/{pasta}/arca-fim.txt")),
            "{comando}"
        );
        assert_eq!(sondagem().pasta_do_log(), pasta);
    }

    #[test]
    fn dois_computadores_sondam_em_pastas_diferentes() {
        // O defeito que a WPC-663 fecha: com a pasta fixa, a sondagem do
        // segundo computador truncava a do primeiro (ADR-0030).
        let do_note = Receita::montar(&Pedido {
            computador: NumeroDaPlaca::novo(crate::duplos::PLACA_DO_NOTE).unwrap(),
            operacao: Operacao::Sondagem,
            nome: None,
            disco: None,
            selo: Selo::novo("a3f1c9e07b2d4856").unwrap(),
        })
        .unwrap();

        assert_ne!(do_note.pasta_do_log(), sondagem().pasta_do_log());
        assert!(
            !do_note.comando().contains(crate::duplos::PLACA_DO_WPC),
            "a sondagem do NOTE escreve na pasta do WPC: {}",
            do_note.comando()
        );
    }

    #[test]
    fn a_sondagem_termina_como_a_verificacao_e_a_restauracao() {
        // O que ela **transcreve**: o `ARCA_FIM` que separa desfecho completo
        // de truncado (§5.5), a espera que deixa o `echo` chegar ao disco e o
        // `poweroff` das recusas. O `reboot` depois do miolo e da WPC-671, e e
        // o mesmo das outras duas que voltam ao Windows.
        let comando = sondagem().comando().to_string();
        assert!(comando.ends_with("; sleep 20; poweroff"), "{comando}");
        assert!(comando.contains("echo ARCA_FIM >>"), "{comando}");
        assert!(comando.contains("; sleep 20; reboot; exit;"), "{comando}");
    }

    #[test]
    fn a_sondagem_com_nome_de_imagem_e_recusada() {
        // A coerencia do **nome**, no sentido que quase ninguem testa: a
        // sondagem nao opera sobre imagem nenhuma, e um nome carregado ate uma
        // receita que nao o usa e um valor que ninguem confere. E o mesmo
        // argumento do `disco` da E11, no outro eixo.
        let erro = Receita::montar(&Pedido {
            computador: placa_do_wpc(),
            operacao: Operacao::Sondagem,
            nome: Some(Nome::novo("2026-08-22_Apps").unwrap()),
            disco: None,
            selo: Selo::novo("a3f1c9e07b2d4856").unwrap(),
        })
        .unwrap_err();

        assert_eq!(
            erro,
            RecusaDaReceita::NomeIncoerente {
                operacao: Operacao::Sondagem,
                tem_nome: true
            }
        );
    }

    #[test]
    fn as_tres_que_nomeiam_imagem_sem_nome_sao_recusadas() {
        // O outro sentido, e e o que dói: a pasta do desfecho sai do nome, e um
        // backup sem nome escreveria o desfecho na pasta da sondagem.
        for operacao in [
            Operacao::Backup,
            Operacao::Restauracao,
            Operacao::Verificacao,
        ] {
            let erro = Receita::montar(&Pedido {
                computador: placa_do_wpc(),
                operacao,
                nome: None,
                disco: operacao
                    .nomeia_disco()
                    .then(|| Disco::novo("nvme0n1").unwrap()),
                selo: Selo::novo("a3f1c9e07b2d4856").unwrap(),
            })
            .unwrap_err();

            assert_eq!(
                erro,
                RecusaDaReceita::NomeIncoerente {
                    operacao,
                    tem_nome: false
                },
                "`{}` sem nome tinha de ser recusada",
                operacao.nome()
            );
        }
    }

    // ────────── a limpeza (WPC-677) ──────────

    fn limpeza() -> Receita {
        Receita::montar(&Pedido {
            computador: placa_do_wpc(),
            operacao: Operacao::Limpeza,
            nome: None,
            disco: Some(Disco::novo("nvme0n1").expect("disco valido")),
            selo: Selo::novo("a3f1c9e07b2d4856").expect("selo valido"),
        })
        .expect("a receita da limpeza monta")
    }

    #[test]
    fn o_wipefs_da_limpeza_sempre_leva_o_types_e_o_disco_da_sondagem() {
        // O criterio da WPC-677, sobre a string: o `--all` sem o `--types`
        // apagaria a GPT, a copia dela e o MBR de protecao, que foram as tres
        // linhas que sobraram no `CARR` depois do `wipefs` medido a mao.
        for disco in ["nvme0n1", "sda"] {
            let receita = Receita::montar(&Pedido {
                disco: Some(Disco::novo(disco).unwrap()),
                ..limpeza_pedida()
            })
            .unwrap();
            let comando = receita.comando();

            // Uma chamada so, contada pelo programa seguido de espaco: o
            // `arca-wipefs.log` tambem tem o nome dele.
            let chamadas = comando.matches("wipefs ").count();
            assert_eq!(chamadas, 1, "{comando}");
            assert!(
                comando.contains(&format!(
                    "if wipefs --all --types zfs_member /dev/{disco} > "
                )),
                "{comando}"
            );
            assert_eq!(SOBRA_QUE_SE_TIRA, "zfs_member");
        }
    }

    fn limpeza_pedida() -> Pedido {
        Pedido {
            computador: placa_do_wpc(),
            operacao: Operacao::Limpeza,
            nome: None,
            disco: Some(Disco::novo("nvme0n1").unwrap()),
            selo: Selo::novo("a3f1c9e07b2d4856").unwrap(),
        }
    }

    #[test]
    fn a_limpeza_escreve_o_desfecho_pelo_codigo_de_saida_do_wipefs() {
        // R-5, como em toda receita: o `;` nao olha codigo de saida.
        let receita = limpeza();
        let comando = receita.comando();
        let desfecho =
            "/home/partimag/ARCA-LOGS/limpeza-4C4C4544-0042-3510-8052-B4C04F4D3732/arca-fim.txt";
        assert!(
            comando.contains(&format!(
                "2>&1; then echo ARCA_CLEAN=OK >> {desfecho}; else echo ARCA_CLEAN=FALHOU >> {desfecho}; fi;"
            )),
            "{comando}"
        );
        // O que o `wipefs` disse fica na pasta do job, para quem investigar.
        assert!(
            comando.contains(&format!(
                "/limpeza-4C4C4544-0042-3510-8052-B4C04F4D3732/{REGISTRO_DO_WIPEFS} 2>&1"
            )),
            "{comando}"
        );
    }

    #[test]
    fn a_limpeza_sonda_de_novo_na_pasta_da_sondagem_depois_do_wipefs() {
        // O criterio da WPC-677: a mesma receita grava a sondagem nova na
        // pasta do computador, e e por ela que o `arca resultado` julga e o
        // `arca backup` seguinte acha o disco. O `lsblk` vem depois do `fi`,
        // e roda com o `wipefs` dando certo ou nao.
        let receita = limpeza();
        let comando = receita.comando();
        let sondagem = sondagem();
        let pasta = "/home/partimag/ARCA-LOGS/sondagem-4C4C4544-0042-3510-8052-B4C04F4D3732";

        let lsblk = format!("lsblk {FLAGS_DE_SONDAGEM} > {pasta}/{ARQUIVO_DA_SONDAGEM} 2>&1");
        assert!(
            comando.contains(&format!("mkdir -p {pasta}; {lsblk}")),
            "{comando}"
        );
        // As mesmas flags e o mesmo arquivo da sondagem: o parser e um so.
        assert!(
            sondagem.comando().contains(&lsblk),
            "{}",
            sondagem.comando()
        );

        let fim_do_wipefs = comando.find("ARCA_CLEAN=FALHOU").unwrap();
        let do_lsblk = comando.find("lsblk").unwrap();
        assert!(fim_do_wipefs < do_lsblk, "{comando}");
    }

    #[test]
    fn a_limpeza_tem_pasta_propria_por_computador() {
        let placa = placa_do_wpc();
        assert_eq!(
            limpeza().pasta_do_log(),
            "limpeza-4C4C4544-0042-3510-8052-B4C04F4D3732"
        );
        assert_ne!(
            pasta_do_log(Operacao::Limpeza, Sujeito::Computador(&placa)),
            pasta_do_log(Operacao::Sondagem, Sujeito::Computador(&placa))
        );
    }

    #[test]
    fn a_limpeza_sem_disco_ou_com_imagem_e_recusada() {
        assert_eq!(
            Receita::montar(&Pedido {
                disco: None,
                ..limpeza_pedida()
            }),
            Err(RecusaDaReceita::DiscoIncoerente {
                operacao: Operacao::Limpeza,
                tem_disco: false
            })
        );
        assert_eq!(
            Receita::montar(&Pedido {
                nome: Some(Nome::novo("2026-08-22_Apps").unwrap()),
                ..limpeza_pedida()
            }),
            Err(RecusaDaReceita::NomeIncoerente {
                operacao: Operacao::Limpeza,
                tem_nome: true
            })
        );
    }

    #[test]
    fn a_limpeza_passa_pelo_porteiro_de_c2_e_cabe_na_linha() {
        let receita = limpeza();
        assert!(validar(receita.comando()).is_ok());
        assert!(
            receita.parametros_do_grub().chars().count() <= TETO_DOS_PARAMETROS,
            "a receita da limpeza estourou o orcamento: {}",
            receita.parametros_do_grub().chars().count()
        );
    }

    #[test]
    fn a_sondagem_passa_pelo_porteiro_de_c2_e_cabe_na_linha() {
        // A receita mais curta das quatro, e ainda assim ela passa pelas mesmas
        // barreiras: sem pipe, sem aspa, sem substituicao de comando, e dentro
        // do orcamento do `COMMAND_LINE_SIZE`.
        let receita = sondagem();
        assert!(validar(receita.comando()).is_ok());
        assert!(
            receita.parametros_do_grub().chars().count() < TETO_DOS_PARAMETROS,
            "a receita mais curta das quatro estourou o orcamento"
        );
    }

    #[test]
    fn a_verificacao_com_disco_e_recusada() {
        // A coerencia nos **dois** sentidos. Um disco carregado ate uma
        // receita que nao o usa e um valor que ninguem confere, e o lugar de
        // recusar e a unica porta por onde uma receita nasce.
        let erro = Receita::montar(&Pedido {
            computador: placa_do_wpc(),
            operacao: Operacao::Verificacao,
            nome: Some(Nome::novo("2026-08-22_Apps").unwrap()),
            disco: Some(Disco::novo("nvme0n1").unwrap()),
            selo: Selo::novo("a3f1c9e07b2d4856").unwrap(),
        })
        .unwrap_err();

        assert_eq!(
            erro,
            RecusaDaReceita::DiscoIncoerente {
                operacao: Operacao::Verificacao,
                tem_disco: true
            }
        );
    }

    #[test]
    fn backup_e_restauracao_sem_disco_sao_recusados() {
        for operacao in [Operacao::Backup, Operacao::Restauracao] {
            let erro = Receita::montar(&Pedido {
                computador: placa_do_wpc(),
                operacao,
                nome: Some(Nome::novo("2026-08-22_Apps").unwrap()),
                disco: None,
                selo: Selo::novo("a3f1c9e07b2d4856").unwrap(),
            })
            .unwrap_err();

            assert_eq!(
                erro,
                RecusaDaReceita::DiscoIncoerente {
                    operacao,
                    tem_disco: false
                },
                "{} sem disco tinha de ser recusado",
                operacao.nome()
            );
        }
    }

    #[test]
    fn a_verificacao_passa_por_c2_como_as_outras_duas() {
        // O porteiro e o mesmo, e a receita menor nao ganha passe. Ela e
        // montada e validada pela mesma `Receita::montar`, entao ter uma em
        // maos ja e a garantia de C-2 — e este teste cobra que a string de
        // fato passa pelo validador.
        assert!(validar(verificacao().comando()).is_ok());
    }

    // ───────────────────────── o ensaio em bash ─────────────────────────

    /// O que o `bash` faz com a receita, e nao o que ela contem.
    ///
    /// Os testes acima provam que a string tem os pedacos certos. Nenhum
    /// deles prova que o `if/then/else` **aninhado** ramifica como se quer —
    /// e ele e codigo novo, que nenhuma execucao real exercitou (P-16 do
    /// PRD). Quem responde isso e `recursos/ensaio-da-receita.sh`, que roda
    /// as duas receitas num bash de verdade com o Clonezilla substituido por
    /// comandos falsos, e confere o rastro de cada desfecho.
    ///
    /// Ele mora fora do `cargo test` porque precisa de bash, que nem toda
    /// maquina Windows tem. O preco disso e ele poder ficar para tras quando
    /// a receita mudar — e e esse preco que este teste paga: se as strings
    /// divergirem, o ensaio esta ensaiando outra coisa.
    const ENSAIO: &str = include_str!("../recursos/ensaio-da-receita.sh");

    #[test]
    fn o_ensaio_em_bash_ensaia_a_receita_de_hoje() {
        for receita in [
            backup(),
            restauracao(),
            verificacao(),
            sondagem(),
            limpeza(),
        ] {
            let comando = receita
                .comando()
                .replace("2026-08-22_Apps", "ARCA-TESTE-02");
            assert!(
                ENSAIO.contains(&comando),
                "`recursos/ensaio-da-receita.sh` ficou para tras da receita de {}.\n\
                 Rode `cargo run --example receita_ao_lado_da_que_rodou`, cole a string\n\
                 nova no script e rode `bash recursos/ensaio-da-receita.sh` de novo.\n\
                 \nA receita de hoje:\n{comando}",
                receita.operacao().nome()
            );
        }
    }

    #[test]
    fn a_receita_cabe_na_linha_de_comando_do_kernel_com_o_nome_mais_longo() {
        // O modo de falha aqui e o pior que existe: estourar o
        // `COMMAND_LINE_SIZE` nao da erro, o kernel **trunca em silencio**, e
        // uma receita truncada faz o Clonezilla abrir o menu interativo — que
        // e indistinguivel de "o boot nao funcionou".
        //
        // O nome mais longo que B-2 aceita tem de caber, e este teste mede. A
        // folga que havia acabou com as travas da WPC-675: com o limite de 40
        // sobram poucas dezenas de caracteres, alem dos que a reserva do
        // `menuentry` ja tem. Se um dia nao couber, ou a receita encurta, ou
        // `crate::nome::LIMITE` baixa.
        //
        // As tres que nomeiam imagem, e nao so as duas que ja existiam na E3:
        // as travas da WPC-675 cresceram as tres, e a sondagem, sem nome, e a
        // mais curta delas (`a_sondagem_passa_pelo_porteiro_de_c2_e_cabe_na_linha`).
        let mais_longo = "n".repeat(crate::nome::LIMITE);

        for operacao in [
            Operacao::Backup,
            Operacao::Restauracao,
            Operacao::Verificacao,
        ] {
            let receita = Receita::montar(&Pedido {
                computador: placa_do_wpc(),
                operacao,
                nome: Some(Nome::novo(&mais_longo).expect("o nome mais longo que B-2 aceita")),
                disco: operacao
                    .nomeia_disco()
                    .then(|| Disco::novo("nvme0n1").unwrap()),
                selo: Selo::de_ensaio(),
            })
            .unwrap_or_else(|recusa| {
                panic!(
                    "o nome mais longo que B-2 aceita nao cabe na receita de {}: {recusa}",
                    operacao.nome()
                )
            });

            let ocupa = receita.parametros_do_grub().chars().count();
            assert!(
                ocupa <= TETO_DOS_PARAMETROS,
                "a {} com o nome mais longo ocupa {ocupa}, e o orcamento e {TETO_DOS_PARAMETROS}",
                operacao.nome()
            );
        }
    }

    #[test]
    fn o_orcamento_da_linha_e_maior_do_que_tudo_que_ja_rodou() {
        // A reserva para o `menuentry` base foi medida nas capturas. Se um
        // `grub.cfg` novo trouxer uma base maior do que o reservado, o
        // orcamento esta errado — e este teste avisa antes de a linha
        // estourar em hardware.
        for captura in [BACKUP_02, BACKUP_03, RESTAURACAO_02] {
            let linha = captura
                .lines()
                .find(|linha| linha.contains("ocs_live_run=\"bash -c '"))
                .unwrap()
                .trim();

            let inicio = linha.find("locales=").expect("a linha tem `locales=`");
            let fim = linha
                .find("ocs_live_batch=\"yes\"")
                .expect("e `ocs_live_batch`")
                + "ocs_live_batch=\"yes\"".len();

            let base = linha.chars().count() - linha[inicio..fim].chars().count();
            assert!(
                base <= RESERVADO_PARA_O_MENUENTRY,
                "o menuentry base desta captura ocupa {base}, e a reserva e {RESERVADO_PARA_O_MENUENTRY}"
            );
        }
    }

    #[test]
    fn uma_receita_que_nao_coubesse_na_linha_seria_recusada() {
        // A recusa existe de verdade, e nao so no papel: um nome longo o
        // bastante a dispara. Ele nao passaria por B-2 — e e por isso que
        // este teste monta o `Nome` por dentro, para exercitar a barreira que
        // fica **depois** dela.
        let receita = Receita::montar(&Pedido {
            computador: placa_do_wpc(),
            operacao: Operacao::Backup,
            nome: Some(Nome::sem_julgar_para_teste(&"n".repeat(400))),
            disco: Some(Disco::novo("nvme0n1").unwrap()),
            selo: Selo::de_ensaio(),
        });

        assert!(matches!(
            receita,
            Err(RecusaDaReceita::LinhaLongaDemais { .. })
        ));
    }

    #[test]
    fn cada_recusa_da_receita_tem_mensagem_propria() {
        let recusas = [
            RecusaDaReceita::Pipe,
            RecusaDaReceita::AspaSimples,
            RecusaDaReceita::AspaDupla,
            RecusaDaReceita::SubstituicaoDeComando { marca: "$(" },
            RecusaDaReceita::CaractereDeControle { codigo: 10 },
            RecusaDaReceita::NaoAscii { caractere: 'ô' },
            RecusaDaReceita::DiscoVazio,
            RecusaDaReceita::DiscoInvalido { caractere: '/' },
            RecusaDaReceita::DiscoNaoComecaComLetra,
            RecusaDaReceita::SeloInvalido {
                tem: "xyz".to_string(),
            },
        ];

        let mensagens: Vec<String> = recusas.iter().map(|r| r.to_string()).collect();
        for mensagem in &mensagens {
            assert!(!mensagem.is_empty());
            assert_eq!(
                mensagens.iter().filter(|outra| *outra == mensagem).count(),
                1,
                "duas recusas com a mesma mensagem: {mensagem}"
            );
        }
    }

    // ───────────────────────── disco e selo ─────────────────────────

    #[test]
    fn os_discos_reais_passam() {
        // `nvme0n1` e o disco desta maquina, nomeado nas tres capturas.
        for bruto in ["nvme0n1", "sda", "sdb", "hda", "mmcblk0"] {
            assert!(Disco::novo(bruto).is_ok(), "`{bruto}` foi recusado");
        }
    }

    #[test]
    fn disco_com_caminho_ou_metacaractere_e_recusado() {
        for bruto in ["/dev/sda", "sda;poweroff", "sda 1", "SDA", "sda'", "../sda"] {
            assert!(Disco::novo(bruto).is_err(), "`{bruto}` passou");
        }
        assert_eq!(Disco::novo("").unwrap_err(), RecusaDaReceita::DiscoVazio);
        assert_eq!(
            Disco::novo("1sda").unwrap_err(),
            RecusaDaReceita::DiscoNaoComecaComLetra
        );
    }

    #[test]
    fn o_selo_e_hexadecimal_de_dezesseis_digitos() {
        // A forma de §10.1 do PRD.
        assert!(Selo::novo("a3f1c9e07b2d4856").is_ok());
        assert!(Selo::novo("7e02b4d1af963c85").is_ok());

        for bruto in [
            "",
            "a3f1c9e07b2d485",   // curto
            "a3f1c9e07b2d48567", // longo
            "A3F1C9E07B2D4856",  // maiuscula
            "g3f1c9e07b2d4856",  // fora do hexadecimal
            "a3f1c9e0 7b2d4856",
        ] {
            assert!(Selo::novo(bruto).is_err(), "`{bruto}` passou como selo");
        }
    }

    #[test]
    fn o_selo_de_ensaio_tem_a_forma_de_um_selo_e_nao_se_confunde_com_um() {
        let ensaio = Selo::de_ensaio();
        assert!(Selo::novo(ensaio.como_texto()).is_ok());
        assert_eq!(ensaio.como_texto(), "0000000000000000");
    }

    // ───────────────────────── o help, como evidencia ─────────────────────────

    #[test]
    fn toda_opcao_da_receita_esta_no_help_das_duas_versoes() {
        // A WPC-658 trocou o Clonezilla, e o changelog dele nao registrava
        // opcao removida. Ausencia no changelog nao e prova; o help e. Cada
        // opcao que a receita passa ao `ocs-sr` tem de estar declarada no help
        // de cada versao que um dispositivo pode ter.
        let opcoes: Vec<&str> = [FLAGS_DE_BACKUP, FLAGS_DE_RESTAURACAO]
            .iter()
            .flat_map(|flags| flags.split(' '))
            .filter(|palavra| palavra.starts_with('-'))
            .collect();
        // Uma separacao que nao achasse opcao nenhuma passaria o laco abaixo
        // sem conferir nada.
        assert!(opcoes.contains(&"-batch"), "{opcoes:?}");

        for (versao, help) in HELPS {
            for opcao in &opcoes {
                assert!(
                    declara(help, opcao),
                    "o ocs-sr {versao} nao declara `{opcao}`"
                );
            }
            // E o teste sabe dizer nao: uma opcao inventada nao passa.
            assert!(!declara(help, "-z99p"), "{versao}");
        }
    }

    #[test]
    fn o_help_desta_versao_confirma_o_que_as_flags_fazem() {
        // As decisoes sobre `-scs`, `-p` e `-batch` foram tomadas com o help
        // da `3.3.3-15` na mao. Se um dia o help mudar, este teste avisa antes
        // de a decisao ficar sem base — e desde a WPC-658 ele cobra as duas
        // versoes.
        for (versao, help) in HELPS {
            assert!(
                help.contains("-scs, --skip-check-restorable"),
                "{versao}: `-scs` nao e mais o que pula a verificacao"
            );
            assert!(
                help.contains(
                    "By default Clonezilla will check the image if restorable after it is created"
                ),
                "{versao}: a conferencia nativa deixou de ser o padrao"
            );
            assert!(
                help.contains("-p, --postaction [choose|poweroff|reboot|command|CMD]"),
                "{versao}: `-p` mudou de forma"
            );
            assert!(
                help.contains("reboot (default)"),
                "{versao}: o padrao de `-p` deixou de ser reboot, e e por isso que `-p true` existe na receita"
            );
            assert!(
                help.contains("You have to use '-batch' instead of '-b' when you want to use it in the boot parameters"),
                "{versao}: a razao de ser `-batch` e nao `-b` sumiu do help"
            );
        }
    }

    #[test]
    fn o_help_diz_que_destino_menor_ja_e_recusado_pelo_proprio_clonezilla() {
        // Anotado na E3 como fora de escopo, **resolvido na E9**: a premissa
        // de R-7 estava errada. O help diz que por padrao o Clonezilla confere
        // o tamanho do destino e **desiste**, em vez de corromper, e que
        // `-icds` e quem desligaria isso.
        //
        // A recusa do ARCA fica, e a razao passa a ser **onde** ela acontece:
        // a do Clonezilla e do outro lado do reinicio, e custa um boot de uma
        // operacao destrutiva. Este teste continua guardando o que importa
        // aqui — que a receita nao desligue a conferencia dele. Ver
        // `docs/adr/0010-r7-recusa-por-medicao-e-a-regua-e-o-msft-disk.md`.
        for (versao, help) in HELPS {
            assert!(
                help.contains("-icds, --ignore-chk-dsk-size-pt"),
                "{versao}: `-icds` sumiu do help"
            );
            assert!(
                help.contains("By default it will be checked and if the size is smaller than the source disk, quit"),
                "{versao}: a conferencia de tamanho deixou de ser o padrao"
            );
        }
        assert!(
            !restauracao().comando().contains("-icds"),
            "a receita nao pode desligar a conferencia de tamanho: e a defesa que R-7 supunha nao existir"
        );
    }
}
