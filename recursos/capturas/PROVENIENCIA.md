# De onde vieram estas capturas

Duas coisas do ARCA não podem ser testadas contra exemplo inventado: o parser
do `bcdedit`, único ponto onde uma leitura errada leva a máquina a bootar no
lugar errado com uma receita armada; e a **receita**, que é a string que o
Clonezilla executa quando não há mais ninguém olhando. Testar as duas contra o
que eu imaginei provaria que eu sei imaginar. Estes arquivos são o que o
hardware **escreveu e executou de verdade**.

O `.gitattributes` marca esta pasta como `-text` para que o git não normalize
nada — nem as quebras de linha CRLF do `bcdedit`, nem as LF dos `grub.cfg`.

## As leituras do `bcdedit` (etapa E2)

Convertidas de CP850 para UTF-8 na gravação, e só nisso.

| Arquivo | O que é |
|---|---|
| `bcdedit-enum-firmware-pt.txt` | `bcdedit /enum firmware` desta máquina, 22/08/2026, console em CP850 |
| `bcdedit-enum-firmware-en.txt` | **o mesmo BCD, no mesmo instante**, pelo mesmo `bcdedit`, com os recursos `en-US` ao lado |
| `bcdedit-enum-firmware-legado-pt.txt` | `E:\ARCA-LOGS\nvram-windows-antes.txt`, capturado em 20/08/2026, antes de a entrada ser renomeada |

## As receitas que rodaram em hardware (etapa E3)

Cópias byte a byte, sem conversão nenhuma. Cada uma é um `grub.cfg` como
estava no dispositivo no momento em que a máquina bootou nele e executou a
receita sozinha.

| Arquivo | O que é |
|---|---|
| `grub-backup-arca-teste-02.cfg` | `R:\boot\grub\grub.cfg.backup02` — o backup de `ARCA-TESTE-02`, 19/08/2026 |
| `grub-backup-arca-teste-03.cfg` | `E:\ARCA-LOGS\grub.cfg.original` — o backup de `ARCA-TESTE-03`, 20/08/2026 |
| `grub-restauracao-arca-teste-02.cfg` | `R:\boot\grub\grub.cfg.teste02` — a restauração de `ARCA-TESTE-02`, 19/08/2026 |
| `ocs-sr-help.txt` | `E:\ARCA-LOGS\ocs-sr-help.txt` — o `--help` do `ocs-sr` **desta versão** do Clonezilla |

## O estado inerte e a quarta cópia armada (etapa E4)

Cópias byte a byte, conferidas por SHA256 contra o dispositivo depois de
gravadas.

| Arquivo | O que é | SHA256 |
|---|---|---|
| `grub-inerte-arcaboot.cfg` | `R:\boot\grub\grub.cfg` — o **estado inerte** deste dispositivo, 11069 bytes | `4b33da61…f947aa3d` |
| `grub-clonezilla-original.cfg` | `R:\boot\grub\grub.cfg.original` — o que o **Clonezilla instalou**, 05/07/2026, 11058 bytes | `9ebfa1eb…068d331b` |
| `grub-backup-arca-teste-01.cfg` | `R:\boot\grub\grub.cfg.teste01` — uma **quarta** cópia armada, 19/08/2026, não usada na E3 | `cbbe6d5a…63c3f762` |

O `grub-inerte-arcaboot.cfg` é o alvo do desarmar, e o oráculo da etapa E4
inteira. Não é um arquivo montado por teste: é o que está no dispositivo agora.
`tests/e4_desarmar_o_dispositivo.rs` compara os dois a cada execução com o SSD
conectado — uma cópia que divergiu do que documenta deixou de ser evidência.

O `grub-clonezilla-original.cfg` responde de onde vem o estado inerte. Ele
difere do inerte em **uma linha**: traz `set default="0"` onde o inerte traz
`set default="live-default"`. Desarmar o dele produz o inerte byte a byte, e é
isso que torna a regra do [ADR-0005](../../docs/adr/0005-o-estado-inerte-se-reconstroi-do-grub-cfg-corrente.md)
verificável em vez de arbitrária.

### O que estas três mostram e a E3 não tinha visto

- **Armar são duas mudanças, e uma delas não estava documentada.** O inerte e a
  `teste-03` diferem em exatamente duas coisas: o `set default` e o bloco de
  quatro linhas. **É o `set default` que faz o boot ser desatendido** — o
  `menuentry` sozinho só põe mais uma linha no menu. Ver §3.2 do PRD.
- **As quatro cópias armadas põem o bloco na mesma posição**, linhas 93–97,
  precedido de duas linhas em branco e seguido de uma. Um `diff` contra o
  inerte ancora umas depois da linha 91 e outras depois da 92, o que sugere
  duas formas de inserção — mas é artefato do algoritmo desambiguando linhas
  em branco repetidas. Os arquivos são iguais nessa região.
- **Só uma das quatro tem `set default="arca-backup"`**: a `teste-03`, que veio
  do `ARCAVAULT`. As três que estavam no `ARCABOOT` têm o bloco e
  `set default="live-default"` — o estado em que a máquina esperaria trinta
  segundos e bootaria no menu normal. Por quê é pergunta **fechada por falta de
  evidência**, com as três vias nomeadas no ADR-0005: datas não (S-6),
  `BootNext` não (o firmware o consome), dedução não (foi o que produziu os
  dois casos anteriores de fundação que não era).
- **Os blocos do ARCA não são iguais entre si.** A `teste-02` preserva o
  `hostname=cl-3.3.3-15` e as blacklists de driver do `menuentry` base; a
  `teste-03` perdeu os dois. Não há forma canônica transcrita — escolher qual a
  E7 vai inserir é decidir que linha de comando o kernel recebe, e é da E7.

### O que continua sem estar aqui

**Nenhum `bootsequence`.** Continua valendo o que a E2 registrou: não há job
armado nesta máquina, e armar é a E7.

A E4 é a **primeira etapa que escreve no firmware**, e escreve sem original
nenhum de onde transcrever. O `bcdedit /deletevalue {fwbootmgr} bootsequence` é
**código novo**, do mesmo jeito que o `arca-fim.txt` do ADR-0004 — marcado como
tal em `src/desarme.rs` e nos testes. O que dele foi medido em hardware, em
22/08/2026, é o comportamento **sem** `bootsequence`: código de saída 1, texto
"Elemento não encontrado", e nada muda. O caso com `bootsequence` presente está
coberto por caso construído no duplo, e a E7 o confirma.

A receita está numa linha só de cada arquivo: a `$linux_cmd` do `menuentry`
com `--id arca-backup`. `src/receita.rs` a extrai de lá nos testes, em vez de
repetir a string a mão — uma string repetida a mão prova que eu sei copiar; o
arquivo prova o que o hardware executou.

### O help se capturou sozinho

O `ocs-sr-help.txt` não foi digitado por ninguém. Ele saiu da própria receita
de `ARCA-TESTE-03`, que começa com
`ocs-sr --help > /home/partimag/ARCA-LOGS/ocs-sr-help.txt 2>&1`. A segunda
linha do arquivo, depois de `Setting the TERM as linux`, é
`/usr/sbin/ocs-sr: --help: invalid option` — o `ocs-sr`
desta versão não conhece `--help` e responde com o *usage* completo, que é o
que se queria. É o help **desta** versão, tirado **desta** execução, e é com
ele na mão que as decisões sobre `-scs`, `-p` e `-batch` foram tomadas.

### O que estas capturas mostram e o PRD não dizia

- **A receita nunca foi um script.** §10.1 e §10.2 do PRD mostravam um
  `#!/bin/bash` de várias linhas. O que rodou foi sempre uma string única
  dentro de `ocs_live_run="bash -c '...'"`. O ADR-0002 já havia decidido a
  forma; era o §10 que contradizia.
- **As três encadeiam com `;`, nunca com `if/then/else`.** A armadilha que
  R-5 descreve é real, mas a defesa contra ela é código novo — não há original
  de onde transcrevê-la.
- **Nenhuma das três escreve `arca-fim.txt`.** O `E:\ARCA-LOGS\2026-08-21_WindowsCompleto\arca-fim.txt`
  que existe no dispositivo (`ARCA_RESTORE=OK` / `ARCA_FIM`) veio de trabalho
  manual de validação — o mesmo padrão que o ADR-0003 registrou para o
  `ARCA_VEREDITO=`. Todo o mecanismo de desfecho, do qual a E5 e a E8
  dependem, **nunca foi exercitado em hardware**.
- **As flags de backup não eram as de B-8.** Rodou
  `-q2 -j2 -z9p -i 4096 -gm -sfsck -senc -batch -p true`: `-batch` no fim,
  `-p true` presente e não listado, `-scs` ausente.
- **A restauração usou `-e1 auto -e2`**, que R-4 não lista, e `-p poweroff`.

Ver `docs/adr/0004-a-receita-transcreve-o-que-rodou.md` para o que foi feito
com cada uma dessas divergências.

## Por que o par pt/en prova alguma coisa

O plano de implementação nomeia a fixture em inglês como metade do risco desta
etapa, e com razão: um parser afinado num só idioma passa em todo teste e
falha na máquina de outra pessoa.

As duas primeiras capturas descrevem **a mesma configuração de boot**, lida com
segundos de diferença. Não são uma tradução de outra: são duas leituras do
mesmo dado. Isso permite o teste que fecha o risco — o parser tem de extrair
delas exatamente o mesmo resultado, campo a campo. Qualquer dependência de
texto traduzido aparece como diferença.

O `bcdedit.exe` do Windows carrega suas mensagens de
`System32\<idioma>\bcdedit.exe.mui`. Esta máquina tem `pt-BR` e `en-US`
instalados. Copiando o `bcdedit.exe` para uma pasta onde só existe
`en-US\bcdedit.exe.mui`, o carregador de recursos usa o que está ali — e a
mesma consulta ao mesmo BCD sai em inglês.

## O que o par confirma

- **Só `identificador` é traduzido** entre os nomes de campo. `device`, `path`,
  `description`, `locale`, `inherit`, `displayorder`, `timeout` e os demais
  saem idênticos nos dois idiomas. É a fundação §3.1 do PRD, agora com as duas
  metades medidas.
- **Os títulos de bloco também são traduzidos** — `Windows Boot Manager` /
  `Gerenciador de Inicialização do Windows`. O PRD não diz isso, e é por isso
  que o parser não pode usá-los para decidir nada.
- **A entrada legada é reconhecível pela `description`**, que não é traduzida.

## A entrada desta máquina mudou de nome entre as capturas

A captura de 20/08 traz `description Clonezilla`; a de 22/08 traz
`description ARCA`. O identificador é o mesmo nas duas —
`{f4057bd0-65a4-11f1-b0f1-aa4ed9bd2b34}`.

Não é acidente de captura: é exatamente o que C-4 descreve, dos dois lados. A
captura antiga é a única evidência real do caso "não há entrada `ARCA`, há a
legada `Clonezilla`", e é por isso que ela está aqui em vez de ter sido
descartada por estar desatualizada.

## As capturas de NVRAM que ficaram no dispositivo (etapa E7)

Não estão neste diretório — estão em `E:\ARCA-LOGS\`, no dispositivo. Ficam
onde estão de propósito: são oito arquivos grandes de `efibootmgr -v`, e o que
importa deles cabe numa tabela. Ela está no **§3.1 do PRD**, e é lá que a
próxima pessoa deve procurar.

O resumo do que elas mostram, para quem chegar aqui primeiro:

| Quando | Arquivo | `BootOrder` | `BootCurrent` |
|---|---|---|---|
| 20/08 | `nvram-original.txt` | `0000,0001` | `0001` |
| 20/08 | `nvram-windows-antes.txt` (é `bcdedit`, não `efibootmgr`) | `{bootmgr}`, `{f4057bd0}`, +3 | — |
| 20/08 | `R1/nvram-antes.txt`, `R1/nvram-depois.txt` | `0000,0001` | `0001` |
| 20/08 | `R2/nvram-antes.txt`, `R2/nvram-depois.txt` — **restauração R2** | `0003,0000` | `0003` |
| **21/08 12:51** | `2026-08-21_WindowsCompleto/efi-nvram.dat` — **o backup** | **`0000,0001`** | `0001` |
| **21/08 14:28 e 14:46** | `ARCA-LOGS/2026-08-21_WindowsCompleto/nvram-antes.txt` e `-depois.txt` — **a restauração** | `0001,0000` | `0001` |
| 22/08 manhã | `bcdedit /enum {fwbootmgr}` desta máquina | `{bootmgr}` | — |
| 22/08 ~20:57 | **`nvram-live-2026-08-22.txt`** — está neste diretório | **`0000,0001`** | **`0001`** |
| 22/08 21:17 | `bcdedit-enum-firmware-2026-08-22-pos-marco.txt` | `{f4057bd0}`, `{bootmgr}`, `{687478f2}` | — |
| 23/08 manhã | `bcdedit-enum-firmware-2026-08-23-antes-da-restauracao.txt` | `{f4057bd0}`, `{687478f2}`, `{bootmgr}` | — |
| **23/08 12:12** | **`bcdedit-enum-firmware-2026-08-23-pos-restauracao.txt`** — depois da restauração | **`{bootmgr}`** — e a `{687478f2}` sumiu inteira | — |

> **As duas linhas de 21/08 eram uma só até a etapa E9, e a que estava aqui é
> da restauração.** Os `nvram-antes.txt` e `-depois.txt` moram em
> `E:\ARCA-LOGS\2026-08-21_WindowsCompleto\` — ao lado do `arca-fim.txt` de
> `ARCA_RESTORE=OK` —, e o `mtime` deles é 14:28 e 14:46; o `savedisk` daquele
> dia terminou às 12:54. A NVRAM do boot do **backup** é o `efi-nvram.dat` de
> dentro da imagem, e ele diz `0000,0001`, com o Windows à frente. Ver
> [ADR-0011](../../docs/adr/0011-as-capturas-de-21-08-sao-de-dois-boots.md).

Três coisas que só aparecem lendo os arquivos inteiros, e não a tabela:

- **`Boot0001` é a mesma entrada que o `{f4057bd0-…}` do `bcdedit`.** O
  `efibootmgr -v` imprime os dados da variável, e lá está
  `BCDOBJECT={f4057bd0-65a4-11f1-b0f1-aa4ed9bd2b34}` em UTF-16 hexadecimal. É o
  que liga as duas ferramentas, e o que dispensa deduzir a correspondência.
  **A captura de 22/08 é a exceção, e a exceção é o achado**: ali `Boot0001`
  chama-se `UEFI OS`, carrega `\EFI\BOOT\BOOTX64.EFI` em maiúsculas e traz
  `data: 00 00 42 4f` — sem `BCDOBJECT` nenhum. Mesmo device path, outra
  escrita: quem a escreveu foi o firmware, e não o `bcdedit`.
- **O número da entrada mudou de `0001` para `0003`** entre as capturas de
  20/08, o que só acontece quando ela é recriada.
- **Nenhuma das dez tem `BootNext`**, e isso continua não provando nada: o
  firmware o consome ao usá-lo, e todas foram feitas de dentro do Clonezilla.

**A ordem permanente desta máquina muda no ciclo de boot, e não à mão.** Esta
seção dizia o contrário — "foi alterada por alguém" — e o marco de 22/08
mostrou o que de fato acontece: o firmware reescreve a entrada ao bootar por
ela, e o Windows a recria no `displayorder` ao subir. As três mudanças que se
atribuíam a trabalho manual têm essa causa, inclusive o `0001` virando `0003`.
Ver [ADR-0009](../../docs/adr/0009-a-ordem-permanente-muda-no-ciclo-de-boot.md).

**E a linha de 20:57 é a que fecha P-18.** `BootCurrent: 0001` com
`BootOrder: 0000,0001`: a máquina bootou por uma entrada que **não** era a
primeira da ordem. Só o `bootsequence` explica.

> **O que separa os dois backups não é a ordem de boot.** Este parágrafo dizia
> que em 21/08 o dispositivo estava à frente e que era por isso que aquele
> backup não provava nada. Ele estava em **segundo**, igual ao de 22/08 — a
> leitura que dizia o contrário é da restauração daquele dia. O que os separa é
> que em 21/08 **não existia ARCA** (o `git log` começa em 22/08 às 11:47), e
> com o Windows à frente aquele boot só pode ter vindo de alguém: F12, ou um
> `BootNext` posto à mão. Em 22/08 havia `bootsequence` gravado pelo ARCA e
> ninguém tocou na máquina. Corrigido na etapa E9 (ADR-0011).

## O `bootsequence`, medido pela primeira vez (etapa E7)

A E2 e a E4 registraram aqui que **nenhuma captura tem `bootsequence`**, e que
o formato estava coberto por caso construído. A E7 mediu, em 22/08/2026, com a
entrada do ARCA **fora** do `displayorder`:

```text
> bcdedit /set {fwbootmgr} bootsequence {f4057bd0-65a4-11f1-b0f1-aa4ed9bd2b34}
A operação foi concluída com êxito.                             (código 0)

> bcdedit /enum {fwbootmgr}
identificador           {fwbootmgr}
displayorder            {bootmgr}
bootsequence            {f4057bd0-65a4-11f1-b0f1-aa4ed9bd2b34}
timeout                 1

> bcdedit /deletevalue {fwbootmgr} bootsequence
A operação foi concluída com êxito.                             (código 0)
```

O caso construído da E2 estava certo, byte a byte: `bootsequence` com o mesmo
recuo dos outros campos, entre `displayorder` e `timeout`. E três coisas que
não estavam medidas: o `bcdedit` **aceita** a marca para uma entrada de fora da
ordem, o `displayorder` **não muda** nem ao pôr nem ao tirar, e com
`bootsequence` presente o `/deletevalue` sai com **código 0** — ao contrário do
código 1 medido na E4 quando não há o que apagar.

**O firmware honra a marca, e isso foi medido em 22/08/2026.** Esta seção dizia
que faltava um reinício; o reinício aconteceu, e quem o registrou foi o
`nvram-live-2026-08-22.txt` — escrito **durante** o boot que se queria
explicar. Ver [ADR-0007](../../docs/adr/0007-o-bloco-do-arca-deriva-do-live-toram.md)
e [ADR-0009](../../docs/adr/0009-a-ordem-permanente-muda-no-ciclo-de-boot.md).

## O primeiro desfecho, e as cinco capturas do marco (etapa E8)

O backup `2026-08-22_Apps` foi armado às 20:53:48 de 22/08/2026, disparado por
boot único, e colhido às 21:14:49. É a primeira vez que uma receita montada
pelo ARCA rodou em hardware, e a primeira vez que o mecanismo de desfecho —
`arca-fim.txt`, selo, `ARCA_FIM`, `if/then/else` — existiu fora de um teste.

Cópias byte a byte, conferidas por SHA256 contra o dispositivo depois de
gravadas.

| Arquivo | O que é | SHA256 | O que prova |
|---|---|---|---|
| `arca-fim-2026-08-22_Apps.txt` | `E:\ARCA-LOGS\backup-2026-08-22_Apps\arca-fim.txt`, 51 bytes | `a19d051d…375acac5` | **P-16.** O primeiro desfecho que uma receita do ARCA escreveu |
| `arca-check-2026-08-22_Apps.log` | `E:\2026-08-22_Apps\arca-check.log`, 3832 bytes | `98024c08…76d8d44b` | As **duas formas** do ADR-0003 no mesmo arquivo, escritas pela receita e não à mão |
| `ocs-sr-linha-de-comando-2026-08-22.txt` | `E:\2026-08-22_Apps\Info-saved-by-cmd.txt`, 103 bytes | `cc76de36…9e442653` | O `ocs-sr` que de fato rodou, escrito pelo próprio Clonezilla |
| `nvram-live-2026-08-22.txt` | `E:\2026-08-22_Apps\efi-nvram.dat`, 1642 bytes | `44345e21…ac114a83` | **P-18.** A ordem de boot no instante do boot |
| `bcdedit-enum-firmware-2026-08-22-pos-marco.txt` | `bcdedit /enum firmware`, 21:17, 1716 bytes | `3cd147f5…6ab02e56` | O firmware **depois** do marco: três entradas, e **duas** delas em `partition=R:` |

> **O `bcdedit` redirecionado sai em UTF-8, e não em CP850.** A E2 mediu que a
> página de código é a do console de quem chama; esta captura foi feita com
> `Start-Process -RedirectStandardOutput`, que não dá console nenhum ao filho —
> e o `bcdedit` escreveu UTF-8. A primeira tentativa a converteu de CP850 por
> hábito e produziu `Inicializa├º├úo`; os bytes crus é que são a captura. Vale
> escrito porque a regra da E2 continua certa e a conclusão prática dela — "o
> `bcdedit` sai em CP850" — só vale quando há console.

### O `arca-fim.txt` tem original, e o original é ele próprio

Três linhas, e cada uma é um pedaço de código que nunca tinha rodado:

```text
ARCA_SELO=7d2d2f5153625b38
ARCA_BACKUP=OK
ARCA_FIM
```

O selo bate com o do `estado.json` do mesmo job, conferido a olho e não só pelo
julgamento da E5: as duas cadeias de dezesseis dígitos são a mesma.

**Este arquivo é o contrário do padrão que este documento vinha nomeando.** O
`ARCA_VEREDITO=` (ADR-0003) e o `arca-fim.txt` de 21/08 pareciam prova de que a
receita os escrevia, e nenhuma escrevia — vieram do trabalho de validação em
volta. Este veio da receita, e o que o atesta é a
`ocs-sr-linha-de-comando-2026-08-22.txt` ao lado dele: o Clonezilla registrou
sozinho o comando que executou, e ele é o que a receita mandou executar.

O `arca-fim.txt` de 21/08 continua em `E:\ARCA-LOGS\2026-08-21_WindowsCompleto\`
e continua **sem linha de selo** — 25 bytes, `ARCA_RESTORE=OK` e `ARCA_FIM`. Os
dois lado a lado são a diferença entre o que uma pessoa escreveu e o que a
receita escreve.

### O relógio do live está três horas atrás, e não é defeito novo

O `arca-fim.txt` tem `mtime` de **18:06** lido do Windows, e foi escrito às
**21:06**. É a armadilha do §11 pelo outro lado: o live lê o RTC — que o
Windows grava em hora local — como se fosse UTC, e o NTFS guarda o resultado em
UTC. Três horas, que é exatamente o offset desta máquina.

Vale escrito aqui porque a próxima pessoa vai comparar esses `mtime` com o
`armado_em` do `estado.json` e concluir que o desfecho é anterior ao job. Não
é: é a mesma hora em dois fusos. É o motivo de S-6 e do selo existirem.

### O que **não** está aqui, e por quê

**O `grub.cfg` como ficou armado.** Ele não existe mais: o `arca resultado`
desarma ao colher, e desarmar reescreve o arquivo — o armado foi substituído
pelo inerte às 21:14:50, e `src/desarme.rs` não guarda cópia. A primeira
receita que o ARCA gravou num dispositivo durou vinte e um minutos e não
sobreviveu à colheita.

**E não há reprodução guardada no lugar dela, de propósito.** A derivação é
determinística e as quatro entradas são conhecidas — o inerte está aqui
conferido por SHA256, e o nome, o disco e o selo estão no `estado.json` e no
`arca.log` —, então reproduzi-la é fácil:

```text
cargo run --example orcamento_da_linha_do_kernel -- --arquivo
```

Guardar o resultado disso **nesta pasta** seria pôr um arquivo derivado ao lado
de originais, que é a ambiguidade que este documento inteiro existe para
desfazer. Quem quiser a linha, gera; e o exemplo diz, no cabeçalho, que ela é
reprodução e não captura.

**As telas do `arca resultado`, pelo mesmo critério.** As duas colheitas — o
backup em 22/08 às 21:14:36 e a restauração em 23/08 às 11:50:53 — foram vistas
em tela e transcritas para o §5.4 e o §6.3 do PRD, e a do §5.4 foi **conferida
linha a linha** contra a original em 23/08. Uma transcrição conferida é uma boa
transcrição, e continua não sendo um arquivo que o hardware escreveu: o ARCA
imprime no console, e o que ele grava em disco são o `arca.log` e o
`estado.json`, que estão aqui. O lugar das telas é o PRD, onde elas
documentam a interface; esta pasta é dos arquivos.

## O modelo do bloco do ARCA é o `live-toram` (etapa E7)

Achado ao decidir a forma do `menuentry` que a E7 insere. A captura
`grub-backup-arca-teste-02.cfg` é o `menuentry --id live-toram` do
`grub-inerte-arcaboot.cfg` com **exatamente cinco** substituições — as cinco de
§10.2.1 do PRD — e nada mais.

O `live-default`, que era o candidato óbvio, **não tem** `toram`. O
`live-toram` tem, e exatamente na posição em que as capturas armadas o mostram.
Ninguém acrescentou o `toram`: ele veio junto do modelo, e o §10.2.1 do PRD o
atribuía ao `menuentry` base sem dizer qual.

Duas coisas mais, das mesmas comparações:

- **O único byte em que a derivação e a `teste-02` divergem** é um espaço: a
  captura tem dois entre `locales=en_US.UTF-8` e `keyboard-layouts=NONE`. É
  rastro de edição à mão. O ARCA escreve um, e o teste **nomeia** a diferença
  em vez de copiá-la — reproduzir um artefato de edição seria confundir o que
  rodou com o que se quis.
- **A `teste-03` perdeu nove parâmetros** que o modelo tem: `hostname`,
  `ocs_live_extra_param`, as três `*.blacklist`, `vmwgfx.enable_fbdev`,
  `ocs_1_cpu_udev`, `scsi_mod.use_blk_mq` e `nvme.poll_queues`. É a única das
  quatro com `set default="arca-backup"` — a única que provavelmente rodou
  desatendida —, e perdeu o parâmetro de NVMe numa máquina cujo disco de origem
  é NVMe.

## As quatro capturas da etapa E9

Cópias byte a byte, conferidas por SHA256 contra o dispositivo depois de
gravadas. As três de NVRAM estavam em `E:\` e vieram para cá porque o ADR-0011
argumenta sobre a **forma** da entrada em cada uma, e não só sobre a ordem de
boot — e a tabela acima não carrega isso.

| Arquivo | O que é | SHA256 | O que prova |
|---|---|---|---|
| `nvme0n1-gpt-2026-08-22_Apps.sgdisk` | `E:\2026-08-22_Apps\nvme0n1-gpt.sgdisk`, 840 bytes | `ddcaf4ff…` | **R-7.** O tamanho do disco de origem, em setores, escrito pelo Clonezilla dentro da imagem. É o oráculo de `src/gpt.rs` |
| `nvram-live-backup-2026-08-21.txt` | `E:\2026-08-21_WindowsCompleto\efi-nvram.dat`, 1642 bytes | `44345e21…` | A NVRAM durante o **backup** de 21/08: `0000,0001`, e a entrada como `UEFI OS`. **É byte-idêntica à de 22/08** |
| `nvram-live-restauracao-2026-08-21.txt` | `E:\ARCA-LOGS\2026-08-21_WindowsCompleto\nvram-antes.txt`, 2299 bytes | `6697a7cf…` | A NVRAM durante a **restauração** de 21/08, uma hora e meia depois: `0001,0000`, e a entrada como `ARCA` com `BCDOBJECT` |
| `nvram-live-restauracao-2026-08-20-R2.txt` | `E:\ARCA-LOGS\R2\nvram-depois.txt`, 2305 bytes | `53fefaea…` | Um boot pelo dispositivo em que a entrada **não** foi reescrita: `Clonezilla`, caminho em minúsculas, `BCDOBJECT` presente. É o que descarta a primeira metade de P-19 |

E uma quinta, tirada **antes** do marco em vez de depois:

| Arquivo | O que é | SHA256 | O que prova |
|---|---|---|---|
| `bcdedit-enum-firmware-2026-08-23-antes-da-restauracao.txt` | `bcdedit /enum firmware`, 23/08/2026, 1713 bytes | `7bdae900…` | O firmware **antes** da restauração da E9: três entradas, `displayorder` com `{f4057bd0}` em primeiro, e **nenhum `bootsequence`** |

Ela existe porque o §3.4 diz que `-iefi` não toca na NVRAM, e a evidência disso
é um **par** — antes e depois do mesmo evento. As três restaurações que
sustentam aquela seção foram feitas à mão, e o par delas foi escrito de dentro
do live; esta é a primeira metade do par pelo lado do **Windows**, de uma
restauração que o ARCA vai disparar. A outra metade se tirou depois de religar,
e está na seção seguinte — **o par não fechou idêntico**, e é o achado do marco
([ADR-0012](../../docs/adr/0012-a-restauracao-devolve-a-ordem-permanente-de-dentro-da-imagem.md)).

**As três de NVRAM só significam alguma coisa juntas**, e é por isso que estão
aqui as três. Uma delas sozinha diz uma ordem de boot; as três em sequência
dizem que a entrada foi reescrita entre 20/08 e 21/08 12:51, voltou à forma do
`bcdedit` até 21/08 14:28, e estava reescrita de novo em 22/08 — três mudanças
em três dias, nenhuma delas feita pelo ARCA.

E o `nvme0n1-gpt.sgdisk` está aqui pela razão de sempre: `src/gpt.rs` extrai
`976773168 sectors` e `Sector size (logical/physical): 512/512 bytes` daquele
formato, e um teste contra texto inventado provaria que eu sei imaginar o
formato do `sgdisk`. `500.107.862.016 ÷ 512 = 976.773.168` é o mesmo número que
o `MSFT_Disk` responde hoje, byte a byte — e o `Win32_DiskDrive` responde
`976.768.065` para o mesmo disco (ADR-0010).

## As cinco capturas do marco da E9 (23/08/2026)

A restauração foi armada às 11:10:50, o `ocs-sr` terminou às 11:31:55 do
relógio do live, e a colheita foi às 11:50:53. Estas cinco são o que sobrou
dela, e **três não tinham original nenhum** antes deste dia.

| Arquivo | O que é | SHA256 | O que prova |
|---|---|---|---|
| `arca-fim-restauracao-2026-08-22_Apps.txt` | `E:\ARCA-LOGS\restauracao-2026-08-22_Apps\arca-fim.txt`, 52 bytes | `95991759…457a1828` | O primeiro `ARCA_RESTORE=OK` **com selo** que existiu. O `if/then/else` de R-5 tomou o ramo do êxito numa restauração |
| `estado-restauracao-2026-08-22_Apps.json` | `R:\arca\estado.json`, 181 bytes | `7f0be5f7…785355ea` | A outra ponta do selo, escrita no Windows **antes** do reinício. É o único registro do armar que sobreviveu (§4.1) |
| `arca-restore-2026-08-22_Apps.log` | `E:\ARCA-LOGS\restauracao-2026-08-22_Apps\arca-restore.log`, 16600 bytes | `e4cba0de…faffaa8e` | O log do Clonezilla que a receita redireciona (D2). **Começa no meio** — ver abaixo |
| `bcdedit-enum-firmware-2026-08-23-pos-restauracao.txt` | `bcdedit /enum firmware`, 1334 bytes | `d837093d…f204f15e` | A segunda metade do par. **É byte a byte a captura da E2**, de 22/08 de manhã |
| `arca-log-windows-2026-08-23-pos-restauracao.txt` | `%LOCALAPPDATA%\ARCA\arca.log`, 24583 bytes | `fb07ca73…1244d4aa` | §4.1 medida: o log salta de 22/08 20:53:48 direto para 23/08 11:50:53 |

### As duas pontas do selo, e cada uma de um lado do reinício

`ce04819cf0ee96f7`, no `estado.json` do `ARCABOOT` e na primeira linha do
`arca-fim.txt` do `ARCAVAULT`. Uma foi escrita pelo Windows antes de a máquina
desligar; a outra pelo `bash` do live, depois de o disco inteiro ter sido
apagado e reescrito. E o Windows que lê as duas agora **não é o mesmo** que
escreveu a primeira: ele veio de dentro da imagem.

### O `arca-restore.log` não é o log inteiro, e isso só se vê medindo

Ele tem o fim da operação e não tem o começo. Uma passagem só do Partclone — a
da `nvme0n1p4`, 1,1 GB em 8,64 s, a última das quatro —, nenhuma da `p1`, `p2`
ou `p3`, e nenhum `Starting /usr/sbin/ocs-sr` para o `Ending` que está lá. O
arquivo abre com as sequências de limpeza de tela com que cada passagem do
Partclone começa.

Está aqui assim mesmo, e a cópia é byte a byte do que estava no `ARCAVAULT`:
**o que ele é vale mais do que o que ele deveria ser.** O §6.3 manda quem
colheu uma restauração procurar ali, e quem procurar precisa saber que o que
está ali pode não cobrir a parte que falhou.

A causa não está determinada. A pergunta para a próxima restauração é se o
corte cai sempre no mesmo lugar.

### O `arca.log` é a captura que prova o buraco, e não o que ele contém

Ele é o único arquivo deste diretório que está aqui **pelo que lhe falta**. A
última linha do lado de lá é de 22/08 às 20:53:48 — o armar do backup —, e a
seguinte é de 23/08 às 11:50:53, a colheita da restauração. Sumiram no meio a
colheita do backup das 21:14, o `--dry-run` da manhã de 23/08, a recusa da
confirmação errada, e **a linha do armar desta restauração**.

A operação destruiu o registro do próprio armar. O que sobrou está no
`estado.json`, no `ARCABOOT`, e é para isto que o §4.1 existe.

### O que se perdeu, e não dá para recuperar

**A tela do `arca restore` depois da confirmação** — as cinco linhas do §6.1 e
o aviso de C-9. Elas foram impressas de verdade, e a sessão que as imprimiu
morreu no reinício que ela mesma disparou. É o mesmo caso do `grub.cfg` armado
que a E8 registrou: o código as reproduz de forma determinística, e
**reprodução não é captura**, que é a razão de este diretório existir.

## A estrutura de partições do dispositivo (etapa E10)

| Arquivo | O que é | SHA256 | O que prova |
|---|---|---|---|
| `estrutura-de-particoes-do-dispositivo-2026-08-23.txt` | `Get-Disk`, `Get-Partition`, `Get-Volume` e `Win32_DiskDrive` do dispositivo, 1625 bytes | `a2b8ae68…00ee3504` | **PR-5.** O esquema que `arca prepare` transcreve, e o `MediaType` que o separa de um disco fixo |

Lida com os cmdlets `MSFT_*` — a **mesma régua** que o ADR-0010 escolheu para
R-7, e não o `Win32_DiskDrive`, que responde outro tamanho para o mesmo disco.

**O achado é que o dispositivo é MBR, e boota por UEFI assim mesmo.**
`MbrType 7` para o `ARCAVAULT` e `MbrType 12` (FAT32 LBA) para o `ARCABOOT`,
este no **fim** do disco; nenhuma das duas é `IsActive`, o que confirma que o
boot é UEFI puro e não BIOS. O esquema canônico moderno seria GPT com uma ESP —
este não é ele, e é o que está bootando nesta máquina desde 19/08.

Por isso ele está aqui: **`arca prepare` transcreve uma estrutura medida, em vez
de inventar uma que deveria funcionar.** É o ADR-0004 aplicado a partições, e o
que ele protege é o modo de falha pior deste projeto — um dispositivo que não
boota, descoberto depois de o Windows já ter sido apagado, porque é aí que
alguém precisa dele.

**O que ele não é: prova de que só este esquema funciona.** É uma configuração
que funciona, medida uma vez. Um GPT+ESP provavelmente também bootaria; o ponto
é que ninguém mediu, e a E10 não é onde se descobre.

## `md5sums-2026-08-22_Apps.txt` e `verificacao-md5-medida-2026-08-23.txt`

Copiados e medidos em **23/08/2026**, na etapa E11, com o dispositivo ARCA
conectado — e nesta sessão ele veio em **`D:`**, e não no `E:` que todas as
outras capturas mostram. A letra muda de uma conexão para outra e o rótulo não,
que é o que B-1 e S-3 dizem; é a primeira vez que este diretório tem os dois
valores para prová-lo.

**O `md5sums-2026-08-22_Apps.txt` é cópia byte a byte** do
`D:\2026-08-22_Apps\MD5SUMS`, escrito pelo Clonezilla em 22/08 às 18:00:49 do
relógio do Windows (21:00:49 do relógio do live — P-7). 2129 bytes, 39 linhas,
LF puro. É o **oráculo do parser** de `src/md5sums.rs`: nenhum teste daquele
módulo pode ser ajustado para passar, porque o alvo é este arquivo.

O `.gitattributes` marca `recursos/capturas/** -text` justamente para que o LF
sobreviva ao git, e há um teste que falha se um CR aparecer aqui.

**O `verificacao-md5-medida-2026-08-23.txt` é medição, e não cópia.** Ele
registra o que nenhum arquivo do dispositivo diz: quanto V-1 custa, quanto V-2
custou, a forma exata da resposta do `certutil` e a versão das três ferramentas
do `System32`.

Dois achados dele valem mais do que os números:

**A ordem do `MD5SUMS` não é alfabética pura.** Os catorze `nvme0n1p*` — os
39,7 GB — ficam no **meio**, entre o `nvme0n1-mbr` e o `nvme0n1-pt.parted`. Quem
olhar as primeiras e as últimas linhas conclui que ele cobre só os metadados, e
V-1 nasceria aprovando imagens tendo lido 2 KB de 39,7 GB. É a armadilha *"ler
as pontas de uma lista e concluir o que há no meio"*, no §11 do PRD.

**Quatro arquivos da pasta ficam fora do `MD5SUMS`, e cada um tem hora.** O
`MD5SUMS`, o `clonezilla-img` e o `Info-img-id.txt` levam o **mesmo mtime** —
18:00:49, o fim do `savedisk` —, e o `arca-check.log` é de 18:06:02, escrito
cinco minutos depois pelo `ocs-chkimg`. Não é falta: é a hora em que cada um
nasceu, e é isso que faz `arca verify` contar esses arquivos sem chamá-los de
problema.

**O que estes dois arquivos não são: prova de que V-2 funciona.** O que está
medido neles é V-1, que roda no Windows, e o tempo de V-2 sai de `mtime` de uma
operação de 22/08 disparada por um `arca backup` — e não por um
`arca verify --completo`. **Quem prova V-2 são os três arquivos abaixo.**

## Os três do marco de V-2, em 23/08/2026

`arca-fim-verificacao-2026-08-22_Apps.txt`,
`estado-verificacao-2026-08-22_Apps.json` e
`arca-check-2026-08-22_Apps-pos-verificacao.log`. Copiados do dispositivo logo
depois da colheita, com a máquina ainda na sessão que a colheu.

**O desfecho é o original do `ARCA_VERIFY=`**, que era código novo desde a
escrita da E11 e não tinha rodado:

```text
ARCA_SELO=aefa48f71fc66a46
ARCA_VERIFY=OK
ARCA_FIM
```

Cinquenta e um bytes, três linhas, e o selo bate com o do `estado.json` do mesmo
job — conferido a olho, como o do marco da E8.

**O `estado.json` é o original do campo `disco` vazio.** `"comando":
"verificacao"` com `"disco": ""` é o sentinela que a E11 escolheu, e ele deu a
volta pelo binário que mora no `ARCABOOT`:

```json
{ "selo": "aefa48f71fc66a46", "comando": "verificacao",
  "nome": "2026-08-22_Apps", "disco": "", "armado_em": "…", "situacao": "colhido" }
```

**E o `arca-check.log` de depois é evidência de uma previsão que falhou.** A
E11 escreveu que o `>>` deixaria **duas** marcas `ARCA_VEREDITO=` no arquivo —
o caso que o ADR-0003 previu em 22/08. Ficou **uma**, e o log do backup sumiu.

O que separa append de truncamento sem depender de tamanho: toda execução do
`ocs-chkimg` abre com a mesma sequência de escapes de terminal
(`ESC ) 0 ESC [ 1 ; 2 4 r`). Comparando os dois arquivos:

```text
arca-check-2026-08-22_Apps.log ............. 3832 bytes · 1 marca · 1 abertura
arca-check-…-pos-verificacao.log ........... 4759 bytes · 1 marca · 1 abertura
                                  (append daria >7600 bytes e 2 de cada)
```

**Por isso os dois ficam lado a lado, e o antigo não é substituído.** Ele é a
única cópia do veredito que o backup de 22/08 escreveu, e o dispositivo já não
o tem. É P-25, e quem for fechá-la precisa dos dois arquivos para comparar.

**O que eles não são: a causa.** Nenhum deles diz **por que** o arquivo foi
substituído. A receita tinha `>>` — o `--dry-run` a imprimiu assim minutos
antes de armar —, e o ensaio em bash prova que `>>` acrescenta. O que aconteceu
entre o redirecionamento e o disco não está medido.

## `grub-verificacao-2026-08-24.cfg` — a receita que fechou P-25

Copiada do `boot/grub/grub.cfg` do dispositivo **antes** de `arca resultado`
desarmar, na segunda verificação armada da `2026-08-22_Apps`. 12.442 bytes,
`dcc1cb65…0d46cd66`, LF puro.

**É a primeira captura de uma receita de verificação que de fato rodou.** As
três capturas de `grub-*` anteriores são de backup e de restauração; a de V-2
faltava, e era ela que faltava para P-25 — até aqui, a afirmação *"a receita
tinha `>>`"* vinha do `--dry-run`, e não do arquivo que o GRUB leu. Ela tem:

```text
ocs-chkimg -b -or /home/partimag 2026-08-22_Apps >> /home/partimag/2026-08-22_Apps/arca-check.log 2>&1
```

**O que a segunda verificação mediu**, com o tamanho lido antes de armar:

| | Antes | Depois |
|---|---|---|
| Tamanho | 4759 bytes | **4759 bytes** |
| SHA256 | `0ebf57a0…05bdf843` | **o mesmo** |
| `mtime` | 23/08 | **24/08 13:32:54** |

**Escreveu, e escreveu por cima.** O `arca-fim.txt` desta receita — selo
`b668820c0a23ab5f` — leva o **mesmo `mtime` ao segundo**, o que prende a
escrita a esta execução e não a outra. O conteúdo saiu byte a byte igual ao de
23/08: duas execuções do `ocs-chkimg` sobre a mesma imagem dão o mesmo arquivo,
e é por isso que o de 23/08 parecia o antigo. **Por isso o log não foi copiado
de novo** — seria o mesmo arquivo com outro nome.

**E os dois de 23/08 respondem a segunda metade, sem reinício nenhum.**
Comparados byte a byte, eles não diferem em conteúdo, e sim em **onde** o bloco
de relatório de 927 bytes foi depositado:

```text
antes (`>`)   [moldura 0–2569][RELATORIO 2569–3496][cauda 3496–3809][ARCA_VEREDITO]
depois (`>>`) [moldura 0–2569][progresso 2569–3496][cauda 3496–3809][RELATORIO][ARCA_VEREDITO]
```

`antes[2569:3496]` e `depois[3809:4736]` são o mesmo bloco de 927 bytes, e
`antes[3496:3809]` e `depois[3496:3809]` são idênticos. Com `>` o relatório cai
no **meio** e sobrescreve o progresso do partclone; com `>>` ele cai no **fim**,
que é o efeito de `O_APPEND`. **O `>>` chega ao `ocs-chkimg`**, e quem esvazia
o arquivo age antes do primeiro byte.

**Um achado de tabela sai daí: todo `arca-check.log` de backup tem um buraco.**
O de 22/08 perdeu 927 bytes de progresso — `Starting to check image`,
`File system`, `Device size` — e sobrou o pedaço cortado no meio da palavra,
`maining: 00:00:00Ave. Rate:`. O fixture do `ARCA-TESTE-03` em `src/imagens.rs`
tem o mesmo padrão: o banner do partclone colado direto em
`Checked successfully.`. O veredito sobrevive porque é a última linha, escrita
pelo bash; o que se perde é diagnóstico, e nenhuma tela promete diagnóstico.

## A etapa E10 — `arca prepare` (23/08/2026)

Sete arquivos, e eles se dividem em três grupos: **o que foi medido à mão antes
de o código existir**, **o pacote que o ARCA instala**, e **o marco**.

### O que foi medido à mão, antes de escrever código

Como a E7 fez com o `bootsequence` e o C-13 com o `displayorder`. Os quatro
arquivos são a saída dos comandos, com o código de saída de cada um.

| Arquivo | O que é |
|---|---|
| `medicao-criacao-de-entrada-2026-08-23.txt` | `bcdedit /copy {bootmgr}` numa máquina de verdade, com o `{fwbootmgr}` lido antes e depois |
| `medicao-criacao-de-entrada-parte2-2026-08-23.txt` | os dois `/set`, a releitura de C-3, a comparação com a entrada `ARCA` que já existia, e o `/delete` |
| `medicao-particionamento-2026-08-23.txt` | `Clear-Disk`, `Initialize-Disk`, `New-Partition` ×2, `Format-Volume` ×2 e a releitura, no segundo dispositivo desta mesa |
| `medicao-letras-e-ordem-2026-08-23.txt` | como se atribui letra a uma partição, e o `/remove` sobre uma entrada recém-criada |

**A medição da entrada de firmware criou uma entrada de boot nesta máquina e a
apagou.** O último bloco de cada arquivo é a prova disso: `a entrada de medicao
sumiu: True` e `o displayorder tem so o {bootmgr}: True`. É o mesmo cuidado que
o ADR-0013 teve ao medir `/addfirst` e conferir a NVRAM no fim.

**A medição do particionamento destruiu um disco de 447 GB de propósito** — o
segundo dispositivo, que existe para isso. O arquivo registra o que havia nele
antes, que é o que a tela de PR-4 mostra a quem vai perder dados.

Três coisas dessas medições não eram óbvias e mudaram o desenho:

- **`New-Partition` cria com `MbrType 6`**, e quem acerta para 7 e 12 é o
  `Format-Volume`. Não há `Set-Partition -MbrType` no caminho: o tipo é efeito
  colateral de outra operação, e é por isso que a releitura de PR-5 importa.
- **As duas partições nascem sem letra**, e o ARCA exige letra. Quem atribui é
  o `Add-PartitionAccessPath -AssignDriveLetter`, que **não é idempotente**: a
  segunda passada recusa e não muda nada — o caso do `bcdedit /deletevalue` do
  ADR-0005.
- **`bcdedit /copy` põe a entrada nova no `displayorder` sozinho**, que é o
  perigo que C-5 nomeia. Ver o [ADR-0017](../../docs/adr/0017-a-entrada-de-firmware-nasce-de-uma-copia-do-bootmgr.md).

> **Um detalhe de codificação, e ele não é do ARCA.** Os quatro arquivos foram
> escritos por scripts `.ps1` sem BOM, e o PowerShell 5.1 lê `.ps1` sem BOM
> como **ANSI**: os travessões saíram como três bytes de mojibake e foram
> corrigidos na gravação aqui. Nada mais foi tocado. O ARCA não passa por isso
> porque fala com o PowerShell por `-EncodedCommand` em UTF-16 — o que
> `src/adaptadores/windows/wmi.rs` já registrava por outro motivo.

### O pacote que o ARCA instala

| Arquivo | O que é |
|---|---|
| `clonezilla-checksums-2026-08-23.txt` | o `CHECKSUMS.TXT` de `free.nchc.org.tw/clonezilla-live/stable/`, o mirror do próprio projeto |
| `grub-clonezilla-do-pacote-3.3.3-15.cfg` | o `boot/grub/grub.cfg` de dentro do `clonezilla-live-3.3.3-15-amd64.zip` |

**O SHA256 tem duas fontes, e é isso que o torna verificação.** O
`CHECKSUMS.TXT` veio do mirror do projeto; o arquivo veio do **SourceForge** e
foi medido com `certutil -hashfile … SHA256`. Servidores diferentes, o mesmo
número — `00cee7700433e63017e2ea9eb40519108829710132364a8028a6c039a6046304`,
561.478.648 bytes.

**E o `grub.cfg` do pacote responde de onde veio o dispositivo desta mesa.**
Comparado com o `grub-clonezilla-original.cfg`, ele difere em duas coisas: o
`noeject` em treze `menuentry`, e **seis segundos** no carimbo do rodapé
(`04:11:28` contra `04:11:22`). Seis segundos é o `ocs-live-dev` gerando o ISO
e o zip na mesma execução — é a mesma build, e o dispositivo veio do ISO. Ver o
[ADR-0018](../../docs/adr/0018-o-pacote-e-o-zip-e-o-prepare-desarma-o-que-instala.md).

### O marco, em duas execuções

| Arquivo | O que é |
|---|---|
| `arca-prepare-2026-08-23-marco.txt` | a tela do primeiro `arca prepare --dispositivo 1`, inteira |
| `arca-prepare-2026-08-23-com-iso.txt` | a segunda execução, com `--iso` (PR-2) e a entrada de firmware **criada** |
| `arca-prepare-2026-08-23-criacao-da-entrada.txt` | o `bcdedit` lido antes e depois da segunda, com o disco relido no fim |
| `arca-status-dois-dispositivos-2026-08-23.txt` | o que o `arca status` responde com os **dois** dispositivos na mesa |
| `arca-backup-num-dispositivo-novo-2026-08-23.txt` | o `arca backup --dry-run` no dispositivo recém-preparado, sozinho na mesa e sem imagem nenhuma: a recusa que mostrou que ele não fazia o primeiro backup, e que a E12 veio resolver |

**A última começa com anotação, como a terceira e a quarta.** As linhas que
começam com `#` foram escritas por quem a gravou, e dizem por que o comando
recusa; o resto é a tela. Ela ficou fora desta página até 10/12/2026 (WPC-701),
e o teste
`um_dispositivo_recem_preparado_nao_faz_o_primeiro_backup_pelo_arca`, em
`tests/e10_preparar_o_dispositivo.rs`, a lê.

**Desde 10/12/2026, a segunda não traz o nome de usuário do Windows desta mesa
(WPC-702).** As duas linhas que dizem de onde veio o zip do `--iso` mostravam o
caminho dele, que passa pela pasta do usuário e por uma pasta temporária com o
mesmo nome dentro. As quatro ocorrências viraram `usuario`, do mesmo tamanho: 28
bytes, e o resto é o que era, inclusive o identificador da sessão que gravou o
zip, que não é do hardware. O tamanho continua 3960 bytes. O SHA256 passou de
`186ef770…73edd41f` a `d3dffd41…aac67eb6`, e o valor antigo continua no histórico
do git, como o da WPC-674.

**Foram duas execuções, e a segunda não é redundância.** A primeira **reusou** a
entrada de firmware que esta máquina já tinha, que é C-4 na letra — e com isso o
caminho da **criação** não foi exercitado pelo código, só pela medição à mão.
Por isso a entrada `ARCA` foi apagada e o comando rodou de novo: ele criou a
`{f4057bd3-…}`, apontou-a para `partition=F:` e a tirou da ordem permanente.

É a diferença entre *"o comando funcionou"* e *"o caminho que a etapa existe
para escrever funcionou"*, e um marco que só exercita o ramo fácil é o caso
construído mais fácil do que o real que o §11 nomeia.

**O que a primeira tela tem e a segunda não:** o aviso `ESTE DISCO JA E UM
DISPOSITIVO ARCA`. O disco que o marco destruiu tinha os dois rótulos — sobra da
medição à mão —, e essa é a única captura desse aviso.

**O que a segunda tem e a primeira não:** o `--iso`, o `criada` no lugar do
`reusada e reapontada`, e o `a entrada saiu da ordem permanente` no lugar do
`ja estava fora`.

**E a captura do `arca status` é de um defeito que o marco criou.** Com o
dispositivo novo pronto, a mesa passou a ter **dois** `ARCAVAULT` — e C-10
recusa, corretamente, todo comando que se localiza pelos rótulos. Inclusive o
de diagnóstico, que é o que se roda quando a situação ficou confusa.

A recusa está certa e não mudou. O que mudou foi a **mensagem**: ela nasceu na
E1, quando ter dois dispositivos ARCA exigia comprá-los, e dizia *"Desconecte os
demais"* sem dizer quais. Desde a E10 o ARCA faz o segundo, e o arquivo guarda a
forma nova — com as letras e com a causa provável nomeada.

## A etapa E12 — `arca sondar` (23/08/2026)

### `arca-sondar-antes-do-marco-2026-08-23.txt`

Três telas do binário da E12 rodando **de dentro do `ARCABOOT`**
(`F:\arca\arca.exe`), no dispositivo que o `arca prepare` criou horas antes e que
está **vazio de imagens**. Nenhuma delas arma nada.

O arquivo existe para fixar o estado **antes** do marco, e o que ele fixa são
três afirmações que o marco confirma ou desmente:

| A tela | O que ela afirma |
|---|---|
| `arca backup … --dry-run` | `Disco de origem … POR DETERMINAR`, e a recusa manda `arca sondar` — não há `blkdev.list` nenhum no dispositivo |
| `arca sondar --dry-run` | a receita que será armada, com o selo de ensaio (dezesseis zeros) |
| `arca status` | a entrada `ARCA` `{f4057bd3-…}` apontando para `partition=F:`, e **`1 entrada(s), nenhuma para o dispositivo`** |

**A terceira linha é a que faz o marco valer por P-26 inteira.** Com a entrada
fora da ordem permanente, o boot único é a **única** forma de a máquina chegar
ao dispositivo: se ela bootar, (a) o dispositivo boota e (b) a entrada que o
`arca prepare` criou leva a ele — as duas metades de uma vez. Um F12 responderia
só (a).

> **Por que o binário foi copiado antes.** O `arca prepare` instala no
> `ARCABOOT` o executável que está rodando, e o que estava lá era o da E10 — ele
> **não conhece** `Operacao::Sondagem`. Armar com o binário novo e colher com
> aquele deixaria o `arca resultado` recusando o `estado.json` do job que ele
> mesmo tem de colher, e mandando rodar `arca desarmar`, que resolve o
> dispositivo e **perde o desfecho**. A E11 já pagou exatamente por isso.
>
> Rodar o `--dry-run` **de lá** é como se confere que a cópia aconteceu, e é o
> que estas três telas fazem: elas saíram do binário do dispositivo, e não do
> `target\release`.

### `arca-sondar-marco-2026-08-24.txt`

O marco. Duas telas do lado Windows, **depois** de a máquina ter bootado pelo
dispositivo, rodado o `lsblk` sozinha e desligado:

| A tela | O que ela mostra |
|---|---|
| `arca resultado` | `Desfecho: concluida`, `Discos vistos: sda (Maxtor Z1 SSD 480GB), nvme0n1 (KINGSTON SNV3S500G)`, selo `354da624e7fa0d21` |
| `arca backup … --dry-run` | `Disco de origem ..... nvme0n1 · lido da sondagem de 24/08 11:58 (carimbo do Clonezilla, P-7)` |

O arquivo traz, no cabeçalho, o conteúdo dos dois arquivos que a receita
escreveu — 50 bytes de `arca-fim.txt` e 852 de `blkdev.list` —, porque a
colheita **desarma e encerra o job**, e a próxima operação vai truncar aquele
`arca-fim.txt`.

> **A segunda tela é a corrigida, e o arquivo diz isso.** A primeira versão dela
> imprimiu duas linhas afirmando fontes diferentes para o mesmo nome: o pré-voo
> dizia `lido da sondagem`, e o ensaio, quatro linhas abaixo, dizia `lido do
> blkdev.list de uma imagem` — uma frase fixa de antes de a sondagem existir. O
> defeito foi corrigido entre uma execução e outra, e o cabeçalho do arquivo o
> registra em vez de escondê-lo.
>
> **É a mesma decisão das capturas do `arca prepare`**, tomada pelo outro lado:
> lá o texto errado ficou preservado porque era o que a tela imprimiu; aqui a
> execução foi refeita porque a captura existe para mostrar o comando **certo**,
> e o registro do errado vive no cabeçalho e no plano de etapas.

### Os três da sondagem que deu certo

`blkdev-list-da-sondagem-2026-08-24.txt`, `arca-fim-sondagem-2026-08-24.txt` e
`estado-sondagem-2026-08-24.json` — cópias byte a byte do que ficou no
dispositivo depois do marco.

**Eles existem porque a pasta da sondagem é fixa e a segunda sondagem escreve por
cima da primeira** (SD-4). Sem estas cópias, a falha forçada de 15:32 teria
apagado o único original do primeiro `ARCA_PROBE=OK` deste projeto — e foi
exatamente isso que ela fez no dispositivo.

O `estado.json` está aqui com `"situacao": "colhido"`, que é o estado **depois**
da colheita: ele é o único lugar que liga o selo `354da624e7fa0d21` ao job, e o
`arca sondar` seguinte o sobrescreveu.

### `arca-sondar-falha-forcada-2026-08-24.txt`

**O primeiro `FALHOU` deste projeto**, e o único arquivo deste diretório que
nasceu de uma execução montada para falhar.

A sondagem foi armada com uma coluna inventada no `lsblk` — `FLAGQUENAOEXISTE` —,
e o dispositivo voltou com 54 bytes de `arca-fim.txt` e 40 de `blkdev.list`:

```text
ARCA_SELO=95772dae07463701      lsblk: unknown column: FLAGQUENAOEXISTE
ARCA_PROBE=FALHOU
ARCA_FIM
```

O arquivo traz as três telas do lado Windows — `arca resultado` (com código de
saída **1**), `arca backup --dry-run` e `arca status` —, e o cabeçalho diz **como
a falha foi montada e como foi desfeita**: a mutação de `FLAGS_DE_SONDAGEM` não
está no repositório, e quem colheu foi o binário normal.

> **É o mesmo movimento do ADR-0017**, em que a entrada de firmware de medição
> foi criada, medida e apagada, e da segunda execução do marco da E10. O que se
> quer é exercitar o caminho que nenhuma execução normal exercita — e desfazer o
> que foi montado para isso, para que o repositório não fique com uma mentira
> compilável dentro.

**O que ele permite conferir, e nenhuma captura anterior permitia:** que o
`if/then/else` de R-5 toma o **ramo do erro** em hardware; que o `2>&1` da
receita guarda a causa no dispositivo em vez de deixá-la sumir com o `poweroff`;
e que as duas telas seguintes **concordam** — `FALHOU` e `POR DETERMINAR` —, que
é exatamente o que a forma com `;` teria tornado contraditório.

### O que este par de arquivos permite conferir, e nenhum outro permitia

**Que o dispositivo boota pela entrada que o ARCA criou.** As três telas do
arquivo de *antes* mostram a entrada `ARCA` `{f4057bd3-…}` apontando para
`partition=F:` e **fora da ordem permanente** — `1 entrada(s), nenhuma para o
dispositivo`. As duas telas do arquivo do *marco* mostram um desfecho escrito
por uma receita que só roda se aquela entrada tiver sido honrada.

Entre um e outro há um reinício e **nenhum F12**, e é isso que fecha as duas
metades de P-26 de uma vez.

## O par que fechou P-22, e o que aparece nele sem que ninguém escreva

Duas leituras do `bcdedit /enum firmware` separadas por um religar limpo, em
24/08/2026 — SSD ARCA conectado, sem job armado, `grub.cfg` conferido inerte
byte a byte (`4b33da61…f947aa3d`). A máquina foi direto ao Windows.

| Arquivo | O que é | SHA256 | O que prova |
|---|---|---|---|
| `bcdedit-enum-firmware-2026-08-24-antes-do-religar.txt` | `bcdedit /enum firmware`, 17:11:50, 1398 bytes | `89ca7ad1…7b8df3b9` | A ordem depois de C-13: `{bootmgr}`, `{f4057bd3}` — **duas** entradas |
| `bcdedit-enum-firmware-2026-08-24-pos-religar.txt` | `bcdedit /enum firmware`, 17:26:14, 2133 bytes | `7ba552b5…4f0599a2` | **P-22.** A mesma ordem com **cinco**, e as três novas só o firmware escreve |
| `arca-status-2026-08-24-antes-do-religar.txt` | `arca status`, 1352 bytes | `58485816…f2f1d086` | A tela lendo a de cima: `dispositivo em 2o de 2` |
| `arca-status-2026-08-24-pos-religar.txt` | `arca status` | `4ffd901c…3668886d` | A tela lendo a de baixo: `dispositivo em 2o de 5` |

**O que o par permite conferir, e nenhum outro permitia.** O `diff` é limpo —
nada removido, nada alterado, três entradas acrescentadas ao `displayorder`:
`UEFI:CD/DVD Drive`, `UEFI:Removable Device` e `UEFI:Network Device`. São
classes de dispositivo que o firmware enumera no POST; não têm `device` nem
`path`, e nada no BCD as originaria. **Logo o `bcdedit` imprime conteúdo que só
existe na NVRAM.** Ver
[ADR-0020](../../docs/adr/0020-o-bcdedit-enum-firmware-le-a-nvram.md).

### Duas coisas que só aparecem cruzando com as capturas antigas

- **As mesmas três já estiveram lá, com outros GUIDs.** O
  `bcdedit-enum-firmware-legado-pt.txt`, de 20/08, traz as três descrições
  idênticas em `{c71136d7/d8/d9-9c6a-11f1-8a41-…}`; as de agora são
  `{6cc093db/dc/dd-9ff9-11f1-8a4e-…}`. São UUIDs versão 1, e o `time_mid`
  avançou: **foram geradas de novo**, e não recuperadas de cache. É o mesmo
  sinal que esta página já registrou quando o número de uma entrada foi de
  `0001` para `0003`.
- **O `node` do UUID separa as duas origens, e o padrão é total.** Em todas as
  capturas de `bcdedit` deste diretório, sem exceção: `806e6f6e6963` é sempre
  uma entrada `Aplicativo de Firmware (101fffff)` — `{687478f2}`, as três de
  20/08, as três de 24/08 —, e `aa4ed9bd2b34` é sempre um objeto do BCD —
  `{f4057bca}`, `{f4057bd0}`, `{f4057bd3}`. O `{f4057bd3}` nasce de
  `bcdedit /copy {bootmgr}` (ADR-0017), que é por que ele fica do lado do BCD.
  **Quem ler uma captura futura separa as duas coisas sem sair do arquivo.**

> **Sobre a codificação, e a regra da E2 não previa este caso.** Esta página
> registra que `Start-Process -RedirectStandardOutput` "não dá console nenhum ao
> filho" e por isso o `bcdedit` sai em UTF-8. Nestas duas ele saiu em **CP850**,
> pelo mesmo comando, com `-Wait` e sem `-NoNewWindow`. Foram convertidas para
> UTF-8 na gravação, como as da E2, e só nisso. A regra continua certa no que
> afirma — a página de código é a do console de quem chama —, e o que não está
> determinado é **quando** esse caminho dá console ao filho.

## O que nenhuma delas contém

**Nenhum `bootsequence`.** As capturas de `bcdedit` deste diretório continuam
sem ele, e continuam certas: não há job armado nesta máquina. A medição do boot
único da E7 está transcrita acima e não foi guardada em arquivo, porque o
comando que a produziu desfez o que fez.

**Nenhuma menção a `Removable Media` ou `External hard disk media`.** Estas
palavras não são do `bcdedit`: são valores de `MediaType` do WMI
(`Win32_DiskDrive`, em `cimwin32.dll`). Nem o `bcdedit.exe` nem os seus
`.mui` contêm qualquer uma delas — procurado nos dois idiomas. Ver o que
`src/firmware.rs` diz sobre C-6.

> **`UEFI:Removable Device` não é uma delas, e a semelhança engana.** Ela é
> `description` de uma entrada de firmware, escrita pelo próprio firmware desta
> placa, e aparece nas capturas de 20/08 e de 24/08. Não tem relação com o
> `MediaType` do WMI nem com o parágrafo acima — o que a torna interessante é
> outra coisa, e é P-28: ela não declara para onde aponta.
>
> **As duas capturas viraram fixture em 24/08/2026**, e é a mesma medição nas
> duas: a `legado-pt` e a `pos-religar` têm cinco entradas na ordem, as três
> `UEFI:*` sem `device` nenhum, e as duas primeiras posições com alvo — que é o
> que impede o aviso de C-14 de sair em toda tela. Ver
> [ADR-0021](../../docs/adr/0021-uma-entrada-sem-alvo-na-ordem-nao-e-seguranca.md).

## O par que fechou P-28, e o terceiro arquivo é o de antes

O experimento das 18:39–18:47 de 24/08/2026: a `{6cc093dc}` `UEFI:Removable
Device` promovida ao **topo** da ordem permanente com um `bcdedit /set … /addfirst`
à mão, `grub.cfg` conferido inerte byte a byte (`4b33da61…9f47aa3d`), sem job
armado, e um reinício com o SSD conectado.

| Arquivo | O que é | SHA256 | O que prova |
|---|---|---|---|
| `bcdedit-enum-firmware-2026-08-24-removable-em-primeiro.txt` | 18:39, 2133 bytes | `82ebe078…32842023` | A entrada opaca em **1º**, o `{bootmgr}` em 2º e o `ARCA` em 3º |
| `arca-status-2026-08-24-removable-em-primeiro.txt` | 18:39, 1846 bytes | `e4b1bf3c…390de091` | **O aviso de C-14 em hardware**, pela primeira vez: `dispositivo em 3o de 5 · UEFI:Removable Device vem antes` seguido do parágrafo |
| `bcdedit-enum-firmware-2026-08-24-pos-boot-removable.txt` | 18:47, 1398 bytes | `89ca7ad1…7b8df3b9` | **P-28.** As três `UEFI:*` sumiram da ordem e da enumeração, e o `{bootmgr}` voltou ao topo |
| `arca-status-2026-08-24-pos-boot-removable.txt` | 18:47, 1380 bytes | `1d015549…0e51db55` | A tela lendo a de cima: `dispositivo em 2o de 2`, sem aviso |

**O terceiro arquivo é o primeiro de novo.** O SHA256 dele é o mesmo do
`bcdedit-enum-firmware-2026-08-24-antes-do-religar.txt`, das 17:11:50: o
firmware desfez, num POST, tudo o que dois eventos tinham feito — as três
entradas que ele mesmo acrescentara às 17:26 e o `/addfirst` das 18:39. **O ARCA
não escreveu nada nesse intervalo**; o `arca resultado` não chegou a rodar.

Quem desfez não está separado: o firmware ao reconstruir no POST, ou o Windows
ao subir. Ver
[ADR-0021](../../docs/adr/0021-uma-entrada-sem-alvo-na-ordem-nao-e-seguranca.md).

> **A escrita à mão fica registrada, porque este diretório distingue as duas
> coisas.** O `/addfirst` das 18:39 foi feito **por uma pessoa**, com o
> `bcdedit` elevado, para produzir o estado a medir — o mesmo método do
> ADR-0013. O que as capturas guardam é o que as ferramentas responderam
> **depois** dele, e o desfecho de 18:47 é do firmware, não de ninguém.

## O experimento de P-19 e P-23 (24/08/2026, à noite)

O roteiro é o `recursos/PASSO-A-PASSO-P19-P23.md`, e quem o rodou foi o
`recursos/experimento-p19-p23.ps1`, passo a passo. Foram três fases: a primeira
bootou pelo dispositivo **pela ordem permanente**, sem `bootsequence`, para
P-19; a segunda fez o backup `2026-08-24_Ciclo`; a terceira o restaurou, para
P-23. O que se concluiu está no
[ADR-0023](../../docs/adr/0023-o-bootsequence-nao-e-o-gatilho-da-reescrita.md),
que tirou de P-19 a hipótese que ela tinha, e no
[ADR-0022](../../docs/adr/0022-o-arca-restore-log-e-truncado-por-baixo.md), que
fechou P-23. Estas capturas ficaram fora desta página até 10/12/2026 (WPC-701).

**As sete leituras do `bcdedit` têm só dois conteúdos**, e o que separa um do
outro é a ordem das duas entradas do `displayorder`. O script as gravou com
`bcdedit /enum firmware | Out-String`, em UTF-8 sem BOM, com as quebras CRLF que
o `bcdedit` escreve, 1398 bytes cada. O primeiro conteúdo é byte a byte o do
`pos-boot-removable` das 18:47, logo acima.

| Arquivo | Passo | O que é | SHA256 |
|---|---|---|---|
| `bcdedit-enum-firmware-2026-08-24-antes-do-boot-pela-ordem.txt` | 1a | Antes de mexer: o `{bootmgr}` em primeiro e o `ARCA` em segundo | `89ca7ad1…7b8df3b9` |
| `bcdedit-enum-firmware-2026-08-24-ordem-suja-antes-do-boot.txt` | 1a | Depois do `/addfirst` feito à mão: o `ARCA` em primeiro, e nenhum `bootsequence` | `0b095f61…5052be03` |
| `bcdedit-enum-firmware-2026-08-24-pos-boot-pela-ordem.txt` | 1b | De volta ao Windows, antes de qualquer comando do ARCA | `0b095f61…5052be03` |
| `bcdedit-enum-firmware-2026-08-24-ordem-desfeita-pos-boot.txt` | 1b | Depois do `/addfirst {bootmgr}` que desfez a sujeira | `89ca7ad1…7b8df3b9` |
| `bcdedit-enum-firmware-2026-08-24-antes-do-backup-ciclo.txt` | 2a | Antes de armar o backup | `89ca7ad1…7b8df3b9` |
| `bcdedit-enum-firmware-2026-08-24-pos-backup-ciclo.txt` | 2b | Depois do backup e antes do `arca resultado`: o ciclo de boot pôs o `ARCA` na frente ([ADR-0009](../../docs/adr/0009-a-ordem-permanente-muda-no-ciclo-de-boot.md)) | `0b095f61…5052be03` |
| `bcdedit-enum-firmware-2026-08-24-pos-restauracao-ciclo.txt` | 3b | Depois da restauração e antes do `arca resultado`: o `ARCA` no topo, e intacto | `0b095f61…5052be03` |

**As outras quatro são cópias byte a byte do que o Clonezilla escreveu**, com
LF. A leitura do live foi gravada no `ARCAVAULT` pelo `cp` do passo 3 do
roteiro, digitado no shell do Clonezilla; as do backup e da restauração, o
script copiou do `ARCAVAULT` nos passos 2b e 3b.

| Arquivo | Passo | O que é | Bytes | SHA256 |
|---|---|---|---|---|
| `nvram-live-2026-08-24-sem-bootsequence.txt` | 1 | O `efibootmgr -v` de dentro do boot pela ordem: `BootOrder: 0001,0000` | 2299 | `218f2487…955827a3` |
| `efi-nvram-2026-08-24_Ciclo.dat` | 2b | O `efi-nvram.dat` que o Clonezilla grava em toda imagem, tirado da `2026-08-24_Ciclo`: a mesma leitura, no boot do backup, com `bootsequence` e `BootOrder: 0000,0001` | 2299 | `59741591…164fb083` |
| `arca-check-2026-08-24_Ciclo.log` | 2b | O `arca-check.log` da imagem, com `ARCA_VEREDITO=APROVADA` | 3832 | `b0118e57…eb2646b1` |
| `arca-restore-2026-08-24_Ciclo.log` | 3b | O `arca-restore.log` da restauração, com NUL do byte 4085 ao 12924 | 16641 | `1414fc4f…3090cc7e` |

**O `.dat` é texto**, apesar da extensão: é o nome que o Clonezilla dá ao
arquivo. As duas leituras de NVRAM são as duas últimas linhas da tabela de seis
leituras do ADR-0023, e o `.dat` é o "braço de brinde" que respondeu contra a
hipótese de P-19.

**A leitura de antes da restauração não está aqui.** O passo 3a copiou esta
pasta para o `D:` e só então gravou o `antes-da-restauracao-ciclo` no `C:`, que
a restauração devolveu ao que era na fase 2. É o que diz a ordem do script; o
arquivo não foi procurado no `D:`.

## A medição do dispositivo em GPT, e ela está pela metade (25/08/2026)

O roteiro de `PRD/marco-em-hardware-gpt-2026-08-25.md` tem nove etapas, e as
**nove** estão feitas. **A sétima é a que decide, e ela passou:** o dispositivo
GPT bootou, o menu do Clonezilla subiu, e o device path foi lido de dentro do
boot. São dois arquivos:

| Arquivo | O que é | SHA256 |
|---|---|---|
| `medicao-gpt-2026-08-25.txt` | As nove etapas em **dois** dispositivos de 238,5 GB, 52 951 bytes | `eecd58a4…75651ed1` |
| `efibootmgr-gpt-2026-08-25.txt` | O que o **Linux** viu de dentro do live, 6145 bytes | `c7a07e73…2e0a54c4` |
| `arca-prepare-2026-08-25-marco-gpt.txt` | O `arca prepare` rodado **pelo código**, e não à mão, 4979 bytes | `db1595b0…e00302e8` |

> **Os quatro NUL da primeira captura viraram espaço, e é a única edição feita
> nela.** O `Get-Partition` imprime o `DriveLetter` de uma partição sem letra
> como `[char]0`, e o arquivo tinha quatro — dois por dispositivo. Era o que
> fazia o git tratar a captura como binária e engolir o diff a cada commit, num
> arquivo cujo valor é justamente poder ser lido linha a linha. O SHA256 acima é
> o de depois da troca.
>
> **Na terceira, o nome de usuário do Windows desta mesa virou `usuario`
> (WPC-702, 10/12/2026).** Ele aparecia duas vezes, no caminho do zip da pasta
> `Downloads`: 14 bytes, do mesmo tamanho, e o resto é o que era. O SHA256
> acima é o de depois da troca; antes dela, `26d8b08b…23bad99a`, que continua no
> histórico do git, como o da WPC-674.

**Os dois são finais: o roteiro acabou.** O primeiro é o que o PowerShell e o
`bcdedit` responderam, escrito etapa a etapa no mesmo arquivo; o segundo é o
`efibootmgr -v`, `parted -l`, `blkid`, `lsblk` e `sgdisk -p` de dentro do boot,
copiado do dispositivo sem edição.

**O segundo existe porque o primeiro não alcança o que ele mede.** O `bcdedit`
lê a NVRAM pela API do Windows; o `efibootmgr` lê as variáveis UEFI de um
sistema que bootou pelo dispositivo. As duas leituras discordaram — e a
discordância está registrada abaixo, porque é o achado, e não um erro de uma
delas.

**São dois dispositivos, e a troca no meio é parte do achado.** O roteiro correu
no Kingston DataTraveler Max até a Etapa 6, emperrou lá, e recomeçou da Etapa 2
num KGSSE100 256 do mesmo tamanho. As Etapas 3, 4 e 5 estão medidas **duas
vezes**, e as duas bateram em tudo — o que faz delas medição repetida, e não
medição refeita.

### O que já está respondido

**Houve MSR, e nos dois dispositivos.** O `Initialize-Disk -PartitionStyle GPT`
criou sozinho uma partição `Reserved` de 16 759 808 bytes no offset 17 408, com
`GptType {e3c9e316-0b5c-4db8-817d-f92df00215ae}` — coisa que em MBR o
`Initialize-Disk` não faz, e que o `arca prepare` não espera. Deixada em pé,
ela empurraria a ARCAVAULT para partição 2 e a ARCABOOT para 3, o device path
da entrada de firmware viraria `HD(3,GPT,…)`, e a releitura que confere a ordem
das duas partições no disco passaria a ver três. Foi removida, e o disco voltou
a zero partições — que é como o MBR sai do `Initialize-Disk`.

Ela apareceu de novo no segundo dispositivo, com os mesmos três números. Isso é
o que separa "aconteceu" de "acontece": `particionador.rs` tem de removê-la
**sempre**, e não "se houver".

**A GPT cobra 1 400 832 bytes, e o `LargestFreeExtent` já os desconta.** Num
disco de 256 060 514 304 bytes, o extent livre depois de remover a MSR é
256 059 113 472. A diferença é a tabela primária no começo e a cópia secundária
no fim — a razão pela qual a Etapa 4 tira as contas do `LargestFreeExtent` lido
na hora, e não de constante.

**A NVRAM desta máquina tem uma entrada só.** `{fwbootmgr}` com `displayorder`
apontando para `{bootmgr}`, e mais nada. Não há entrada `ARCA` nenhuma: o
Windows foi reinstalado, e o que as capturas de 22 a 24/08 mediram nesta NVRAM
não está mais lá. É o número de referência da Etapa 6 — ao final dela devem ser
duas, e a Etapa 9 volta a uma.

**O `GptType` sai pronto do `New-Partition`, e o `Format-Volume` não encosta
nele.** As duas partições nascem `{ebd0a0a2-b9e5-4433-87c0-68b6b72699c7}` e
continuam assim depois de formatadas — medido nos dois dispositivos. É o
contrário do MBR, onde as duas nascem `MbrType 6` e só chegam a 7 e a 12 depois
do `Format-Volume`.

**E a resposta trouxe uma pergunta que ninguém tinha feito: em GPT o tipo não
distingue as duas.** Em MBR, `7` (IFS) e `12` (FAT32 LBA) separavam a ARCAVAULT
da ARCABOOT, e é disso que vivem as constantes de `preparacao.rs:573,576`. Em
GPT as duas têm o mesmo `GptType`. A releitura não perde a conferência — perde o
**critério**: quem quiser saber qual é qual precisa do rótulo, do sistema de
arquivos ou da ordem no disco.

**O `bcdedit` recusa em silêncio o Kingston DataTraveler Max.** O
`/set <id> device partition=E:` responde *"A operação foi concluída com êxito"*,
código 0, e a releitura traz o device antigo. Por caminho de dispositivo, igual.
O `path`, no mesmo comando e na mesma entrada, pega de primeira. Quatro alvos
cercaram a causa: `partition=C:` (NVMe, GPT) pega; `partition=D:` e
`partition=E:` (DataTraveler, GPT) não; `partition=F:` (KGSSE100, MBR) pega; e
`partition=E:` (**o mesmo KGSSE100 convertido para GPT**) pega. Não é o GPT e não
é o USB — é aquele dispositivo.

Isto é o C-6 que `prepare.rs:678` já descrevia sem ter um caso, e é a razão de
`Erro::AlvoDoFirmwareRecusado` existir em `prepare.rs:694`. A releitura de C-3 é
a única coisa entre esse silêncio e um `arca prepare` que diria ter preparado um
dispositivo que não boota.

**Um detalhe de leitura que só o segundo dispositivo esclareceu:** apontar o
device por `\Device\HarddiskVolumeN` é relido como `partition=X:` quando aquele
volume tem letra. É **normalização**, e não recusa — o que confirma o
`Alvo::ParticaoSemLetra` de `firmware.rs:79` como forma de escrita válida.

**O dispositivo GPT bootou, e é isso que o roteiro existia para decidir.** Em
25/08/2026 o boot único levou o firmware ao KGSSE100 e o menu do Clonezilla
subiu — sem tela preta, sem erro de firmware, sem volta direta para o Windows.
Um dispositivo GPT com ARCABOOT FAT32 *Basic Data*, apontado por `partition=E:`
e `\EFI\boot\bootx64.efi`, boota nesta máquina. O ADR-0014 sustentava que a
falha "só se descobre depois de o Windows já ter sido apagado": não só se
descobre antes como não houve falha.

**E o ciclo de boot mexeu na ordem permanente, com o antes e o depois medidos na
mesma noite.** O `bootsequence` foi consumido, como boot único deve ser, mas o
`displayorder` do `{fwbootmgr}` voltou com três entradas a mais —
`{31cc955f-…}` `UEFI:CD/DVD Drive`, `{31cc9560-…}` `UEFI:Removable Device` e
`{31cc9561-…}` `UEFI:Network Device`. As três são `Aplicativo de Firmware
(101fffff)`, têm `description` e **não têm `device`**: são as entradas sem alvo
do [ADR-0021](../../docs/adr/0021-uma-entrada-sem-alvo-na-ordem-nao-e-seguranca.md),
postas na ordem pelo ciclo de boot e não por ninguém — que é o
[ADR-0009](../../docs/adr/0009-a-ordem-permanente-muda-no-ciclo-de-boot.md). A
entrada de teste **não** voltou para o `displayorder`. Nada disso foi desfeito,
nem para rearmar o segundo boot: C-5 vale para o ARCA, que lê e não mexe.

**O device path em GPT, lido de dentro do boot.** É o que dá à mudança a mesma
qualidade de evidência que as seis leituras de NVRAM do ADR-0023:

```text
GPT:  HD(2,GPT,9c86b84a-596f-47e6-b92a-cd5b84b4a1fe,0x1d9d3000,0x320000)/\EFI\BOOT\BOOTX64.EFI
MBR:  HD(2,MBR,0x4049dea9,0x1d9d2000,0x320000)
```

O número da partição continua 2; `MBR` vira `GPT`; a assinatura do **disco** dá
lugar ao PARTUUID da **partição**, que o `blkid` confirma ser o da ARCABOOT; o
tamanho `0x320000` é idêntico nos dois — 3 276 800 setores, os 1600 MiB fixos. O
offset difere, mas os discos são diferentes: essa linha não compara.

**Bootou pela entrada do dispositivo com o Windows à frente da ordem.**
`BootCurrent: 0001` com `BootOrder: 0000,0001` — os mesmos dois números que
`armar.rs:441` registra para o marco em MBR. C-5 continua sustentável em GPT.

**A entrada pela qual se bootou não é a que o `bcdedit` criou.** O `efibootmgr`
viu duas variáveis `Boot####`, e só duas: `Boot0000 Windows Boot Manager` e
`Boot0001 UEFI OS` — esta apontando para o mesmo `HD(2,GPT,…)`, com o caminho em
**maiúsculas**. A entrada `ARCA GPT TESTE`, criada pelo `bcdedit` com o caminho
em minúsculas, não estava na NVRAM naquele momento.

**E o Linux também não distingue as duas partições pelo tipo:** `lsblk` dá
`PARTTYPE ebd0a0a2-…` para as duas, `parted` chama as duas de *Basic data
partition* com flag `msftdata`, `gdisk` dá código `0700` para as duas. O achado
da Etapa 4 é da tabela de partição, e não do PowerShell.

### O achado que não estava previsto: o identificador não é identidade

O `{31cc955f-a0ae-11f1-8a54-806e6f6e6963}` era, antes do segundo boot,
`UEFI:CD/DVD Drive` **sem `device`**. Depois do segundo boot, o **mesmo GUID**
era `ARCA GPT TESTE`, `device partition=E:`, `path \EFI\boot\bootx64.efi`. Ele
nomeia o *slot* `Boot####` da NVRAM, e não a entrada que está nele.

Por isso a Etapa 9 não deletou por lista: releu o firmware a cada passo e
escolheu pelo que a leitura corrente dizia, com recusa de segurança contra
qualquer alvo parecido com o do sistema. Foram **três** entradas apontando para
a ARCABOOT, e não uma. A NVRAM voltou aos dois blocos da Etapa 1, com o
`{bootmgr}` conferido campo a campo.

**E o `displayorder` do `bcdedit` não previu o comportamento do firmware.** Ele
trazia a entrada de teste em primeiro, na frente do `{bootmgr}`, com `timeout 1`;
mesmo assim, com o SSD conectado, a máquina entrou no Windows. O `efibootmgr`
media `BootOrder: 0000,0001` — o Windows primeiro —, e foi ele que acertou.

### O `arca prepare` rodou pelo código, e essa distinção quase passou

O marco acima foi feito **à mão**, com PowerShell. Ele prova que a *estrutura*
GPT boota — não que o *código que a produz* funciona. As três capturas de
execução do `arca prepare` que este diretório guardava eram todas de 23/08, de
quando o código era MBR: um dispositivo preparado pelo comando novo nunca tinha
existido.

`arca-prepare-2026-08-25-marco-gpt.txt` é essa execução, no mesmo KGSSE100,
horas depois. O que ela produziu foi conferido **por fora do ARCA**, com
`Get-Partition` e `bcdedit`, e bate com o que a mão tinha feito:

| | à mão | pelo código |
|---|---|---|
| partições | 2, sem MSR | 2, sem MSR |
| `GptType` | `{ebd0a0a2-…}` nas duas | idem |
| offsets | 1 048 576 · 254 382 440 448 | idem |
| tamanhos | 254 381 391 872 · 1 677 721 600 | idem |
| `IsActive` | `False` nas duas | idem |
| unidade | 4096 | idem |
| entrada de firmware | criada à mão | `criada · ARCA · partition=E:` |
| `displayorder` | intocado | intocado — só o `{bootmgr}` |

E o `grub.cfg` saiu **inerte** — `set default="live-default"` —, que é o
`prepare` desarmando o que instala (ADR-0018), e é exatamente o passo que o
roteiro do marco esquecia de fazer à mão.

### O que ainda não está

**O boot pela entrada que o código criou.** O dispositivo de 25/08 bootou pela
entrada que uma pessoa criou com `bcdedit`; a que o `arca prepare` criou nunca
foi exercitada. A tela do próprio comando diz isso em vez de prometer o
contrário — *"a unica coisa que o `arca prepare` NAO consegue conferir sozinho:
se este dispositivo boota mesmo, pela entrada de firmware que acabou de ser
criada (P-26)"*. Quem fecha isso é um `arca sondar`, que arma o boot único e
reinicia.

**Se o identificador é estável dentro de uma sessão.** Nas seis releituras deste
roteiro, sem reinício, nada mudou; entre boots, mudou. A distinção não foi
medida de propósito. Desde 25/08 ela não tem consequência para este código — o
`armar` e o `prepare` conferem a identidade pela `description` —, mas continua
valendo para quem escrever a próxima coisa que guarde um identificador.

**Se o bloqueio do DataTraveler Max é do modelo ou daquela unidade.** Um
dispositivo só foi testado.

> **A primeira tentativa da Etapa 3 rodou e o registro dela se perdeu.** O
> script foi executado por `powershell.exe` 5.1, que leu o arquivo UTF-8 como
> ANSI: o `—` dos títulos virou `â€"`, e a aspa tipográfica que aparece no meio
> fechou as strings cedo. O `Clear-Disk` chegou a rodar e deixou o disco RAW; o
> `Initialize-Disk` não. A segunda tentativa rodou sob `pwsh` 7.6.5, encontrou
> o disco RAW, e é ela que está no arquivo — com o parágrafo dizendo que o
> `Clear-Disk` do registro é o efeito da primeira. Entre uma e outra nada foi
> escrito no disco.

> **Dois comandos do roteiro não faziam o que diziam, e a captura registra as
> duas coisas — o que eles fizeram e o que os substituiu.** O
> `-replace 'set timeout=\d+'` da Etapa 5 não casa com a linha real do
> `grub.cfg`, que é `set timeout="30"`, com o número entre aspas: respondeu sem
> erro e não mudou nada. E o `bcdedit /displayorder <id> /remove` e o
> `bcdedit /bootsequence <id>` da Etapa 6, sem alvo, operam sobre o `{bootmgr}` —
> o gerenciador do Windows — e não sobre o `{fwbootmgr}`. O segundo chegou a
> escrever um `bootsequence` no `{bootmgr}` apontando para um `bootx64.efi` que a
> ESP do sistema não tem; foi desfeito com `bcdedit /deletevalue` na mesma
> sessão, e a releitura do `{bootmgr}` está no arquivo, sem `bootsequence`.
>
> As duas entradas de firmware criadas no DataTraveler — a de teste e a de
> controle — foram removidas na mesma noite, com a NVRAM relida em ambos os
> casos e voltando às duas entradas da Etapa 1. Deixar entrada morta na ordem é
> o que o [ADR-0021](../../docs/adr/0021-uma-entrada-sem-alvo-na-ordem-nao-e-seguranca.md)
> diz não ser segurança, e vale para entrada de medição também.

## O `bcdedit` que listou tudo e recusou no fim (27/08/2026)

| Arquivo | O que é |
|---|---|
| `bcdedit-enum-fwbootmgr-2026-08-27-dispositivo-inexistente.txt` | `bcdedit /enum {fwbootmgr}` desta máquina, 27/08/2026 por volta das 19:45, **código 1** |
| `bcdedit-enum-firmware-2026-08-27-dispositivo-inexistente.txt` | `bcdedit /enum firmware` da mesma sessão elevada, **código 1** |

São o estado que o [ADR-0026](../../docs/adr/0026-a-recusa-do-bcdedit-nao-apaga-o-que-ele-listou.md)
descreve: a entrada `ARCA` (`{8a1c6901-…}`) com `device unknown`, porque a
`ARCABOOT` para onde ela apontava tinha sido apagada pelo `arca prepare` das
19:03; a listagem **inteira**; e, depois da última linha, *"Foi especificado um
dispositivo inexistente."*. Todo `/enum` da máquina saía assim — `{bootmgr}`,
`all /v`, cada `UEFI:*` — e a mensagem vinha sempre no fim. O código de saída
não está no arquivo; está no `arca.log` daquela noite e na sessão que gravou
estes dois.

**Por onde os bytes passaram, e é diferente das capturas da E2.** O `bcdedit`
foi chamado de um `pwsh` 7 elevado, com `2>&1 | Out-File -Encoding utf8`. A
pipeline do PowerShell decodificou a página de código do console — a mesma
conversão CP850→UTF-8 das capturas de 22/08 — e reescreveu as quebras de linha;
os arquivos aqui as têm de volta em CRLF, que é como o `bcdedit` escreve. Se a
mensagem final saiu por `stdout` ou por `stderr`, a captura não distingue: as
duas foram fundidas pela pipeline, na ordem em que chegaram. O adaptador do
ARCA funde os dois do mesmo jeito, então é isso que o parser recebe em
produção.

### O que estas duas mostram

- **`device unknown` é a forma de uma entrada pendurada.** Não é uma etiqueta
  nova: é o que o `bcdedit` escreve quando o elemento `device` aponta para uma
  partição que não resolve. O parser a lê como `Alvo::Outro("unknown")`.
- **A recusa não é sobre o alvo do `/enum`.** O `/enum {fwbootmgr}` não tem
  `device` e recusou do mesmo jeito. É sobre o repositório.
- **A entrada continua achável pela descrição**, que é como C-4 sempre a
  achou — e é o que permite reusá-la em vez de criar outra.
- **A NVRAM, lida sem `bcdedit`** (variáveis `Boot####`, com
  `SeSystemEnvironmentPrivilege`), tinha `Boot0000 "ARCA"` →
  `HD(part=2, sig=a022ea07-307a-415f-813a-9c47192360ec)`, o GUID do layout
  apagado; depois do `/set device partition=E:`, `sig=a75737e3-240e-451d-8c95-85a0bd2f714d`,
  a `ARCABOOT` atual. A leitura da NVRAM não está aqui como captura porque o
  script que a fez não é ferramenta que outra pessoa tenha — está transcrita
  no ADR.

## O pacote da 3.3.5-3 (WPC-658, 06/12/2026)

O ARCA passou a instalar a `3.3.5-3`, a última estável naquele dia, a pedido do
usuário. Estas quatro capturas são o que a liga ao que o ARCA sabia da
`3.3.3-15`. As capturas da `3.3.3-15` continuam aqui, sem edição: os
dispositivos preparados antes de 06/12/2026 têm aquela versão, e o que elas
provam sobre ela continua verdadeiro.

| Arquivo | O que é | Bytes | SHA256 |
|---|---|---|---|
| `clonezilla-checksums-2026-12-06.txt` | O `CHECKSUMS.TXT` de `free.nchc.org.tw/clonezilla-live/stable/`, igual byte a byte ao de `clonezilla.org/downloads/stable/data/` | 1433 | `5d5e5a3d…2d231f55` |
| `clonezilla-checksums-2026-12-06.txt.gpg` | A assinatura dele, do mesmo mirror | 833 | `0f93b5a3…98e05029` |
| `grub-clonezilla-do-pacote-3.3.5-3.cfg` | O `boot/grub/grub.cfg` de dentro do `clonezilla-live-3.3.5-3-amd64.zip`, extraído com o `bsdtar` do `System32` | 11641 | `f91142dc…e838afcc` |
| `ocs-sr-help-3.3.5-3.txt` | O `ocs-sr --help` da `3.3.5-3`, tirado de dentro do pacote — ver abaixo | 20416 | `3ece980d…aaf44d41` |

### O SHA256 tem três caminhos, e o terceiro é novo

O zip veio do **SourceForge**, 512.345.611 bytes, e o `certutil -hashfile …
SHA256` deu `6383d08d78a903b45573a31f53c95c2ab928ab69f39a5fe18f83d46209a029b5`, o
número que o `CHECKSUMS.TXT` do mirror do projeto publica. É o par de
servidores que a `3.3.3-15` teve em 23/08/2026.

O terceiro é a **assinatura**. O `gpg --verify` do `.gpg` contra o `.txt`
respondeu *Good signature from "DRBL Project (Diskless Remote Boot in Linux)
<drbl@nchc.org.tw>"*, chave `54C0 821A 4871 5DAF D61B FCAF 6678 57D0 4559 9AFD`,
assinado em 26/11/2026. A chave pública veio de `drbl.org/GPG-KEY-DRBL`, um
terceiro servidor, num chaveiro descartável. O `gpg` avisa que ninguém
certificou a chave, e é verdade: o que ela prova é que o `CHECKSUMS.TXT` foi
assinado pela mesma chave que `drbl.org` publica, e não quem a guarda.

### O help saiu de dentro do zip, e não de um boot

O `ocs-sr-help.txt` da `3.3.3-15` saiu do live, escrito por uma receita de
teste em 20/08/2026. O da `3.3.5-3` não podia sair assim: nenhum dispositivo
tinha a versão, e o boot que a põe num dispositivo é o marco que esta captura
precede.

Ele saiu do próprio pacote. O `live/filesystem.squashfs` do zip, que é o
sistema que o live monta, foi extraído com o `unsquashfs` no WSL, e o
`/usr/sbin/ocs-sr --help` rodou **dentro dele**, num chroot sem root:

```text
unshare --map-root-user --mount --pid --fork chroot <raiz> \
  /usr/bin/env -i PATH=/usr/sbin:/usr/bin:/sbin:/bin TERM=dumb \
  bash -c "/usr/sbin/ocs-sr --help" > ocs-sr-help.txt 2>&1
```

O `bash`, o `ocs-sr` e as funções que ele carrega são os do pacote; do WSL só
vieram o kernel e o `unshare`.

**O método foi conferido antes de ser usado.** O mesmo comando, sobre o
`squashfs` do zip da `3.3.3-15`, deu um arquivo **idêntico byte a byte** ao
`ocs-sr-help.txt` que saiu do live — 20154 bytes, as duas primeiras linhas
inclusive (`Setting the TERM as linux` e `--help: invalid option`). É isso que
faz do arquivo da `3.3.5-3` uma captura, e não uma reprodução.

### O que as duas versões mostram, lado a lado

- **O help só ganhou.** Entraram `-z10p` (zxc), `-z11p` (kanzi) e `-ruoab`, e o
  `--net-filter` passou a listar os dois compressores novos. Nenhuma opção
  sumiu ou mudou de forma, e todas as que as receitas de backup e de
  restauração passam estão nas duas versões — há teste em `src/receita.rs`.
- **O `ocs-chkimg --help` não mudou nada**, tirado pelo mesmo método. Não está
  aqui como captura porque é igual nas duas.
- **O `grub.cfg` mudou em quatro pontos.** O `live-toram`, de onde o bloco do
  ARCA deriva ([ADR-0007](../../docs/adr/0007-o-bloco-do-arca-deriva-do-live-toram.md)),
  ganhou `pci=pcie_bus_perf` e foi de 479 para 496 bytes, dentro da reserva de
  512 do §10.2.3. O `efitextmode 0` passou a rodar só fora de Secure Boot. O
  `insmod efi_gop` foi comentado. E a resolução preferida passou de `auto` para
  `1024x768,640x480,auto`. São 216 linhas, contra 210, e o `set default="0"`
  continua lá — o `arca prepare` o desarma igual
  ([ADR-0018](../../docs/adr/0018-o-pacote-e-o-zip-e-o-prepare-desarma-o-que-instala.md)).
- **O kernel do live foi do 7.0.14 para o 7.3.6**, lidos de `/lib/modules` dos
  dois `squashfs`.
- **O zip extraído encolheu**, de 571 MB para 522 MB, somados da listagem do
  `bsdtar`. Os 356 arquivos continuam 356.

### O que estas capturas não são

**Prova de que a `3.3.5-3` funciona com o ARCA.** Elas provam que o que o ARCA
supõe do Clonezilla continua escrito no Clonezilla novo. Quem prova que ele
boota, faz o backup, confere e restaura é o marco em hardware da WPC-658 — e
a correção da 3.3.4-16 no `restoredisk`, que liga a criação da tabela de
partição, só uma restauração de verdade mostra.

### O primeiro dispositivo preparado com a 3.3.5-3 (marco da WPC-658)

| Arquivo | O que é | Bytes | SHA256 |
|---|---|---|---|
| `grub-inerte-arcaboot-3.3.5-3.cfg` | `E:\boot\grub\grub.cfg` — o `ARCABOOT` que o `arca prepare` deixou às 11:29 de 06/12/2026, no disco `SANDISK SANDISK SSD` de 931,5 GB, copiado minutos depois | 11652 | `13243ef7…86b9d8a7` |

Conferido por SHA256 contra o dispositivo depois de gravado. O preparo rodou
com `--iso`, sobre o zip baixado do SourceForge nesta mesma WPC.

**É o pacote desarmado, byte a byte.** A `3.3.3-15` chegou a esta mesa pelo
ISO, preparado à mão, e o inerte dela difere do zip em duas coisas de origem.
Este nasceu do zip, pelo próprio ARCA, e não difere em nada: há teste em
`tests/e10_preparar_o_dispositivo.rs`. É a captura que o ADR-0018 pedia para
quando a versão mudasse, e é ela que `src/pacote.rs` usa para exigir que a
versão fixada seja a que boota nesta mesa.

**O que ela ainda não prova: que o dispositivo boota.** O `grub.cfg` é o que
o firmware vai ler, e quem diz se o Clonezilla sobe com ele são os passos
seguintes do marco.

## O teste da ordem de boot (WPC-661, 06/12/2026)

De manhã, dois dispositivos armaram com a releitura de C-6 limpa, e o computador
voltou direto para o Windows. A suspeita era a ordem permanente: um boot pelo
F8 tinha posto a entrada "UEFI OS" no `displayorder`, e tudo passou a bootar
depois disso. À tarde, com o SanDisk SDSSDE10 conectado, a entrada foi tirada
da ordem com `bcdedit /set {fwbootmgr} displayorder {b6d56a37-…} /remove`, a
releitura mostrou só o `{bootmgr}`, e o `arca sondar` rodou o Clonezilla do
mesmo jeito.

`bcdedit /enum firmware` numa sessão elevada, redirecionado para arquivo pelo
usuário e convertido de CP850 para UTF-8 na gravação.

**Desde 07/12/2026 as duas são anonimizadas (WPC-674).** Elas foram publicadas
como saíram, e só no marco do WPC-669 se viu que os identificadores que o
Windows cria para as entradas do BCD terminam em doze dígitos próprios de cada
computador, que costumam ser o endereço da placa de rede dele (não conferido
contra a placa). Esses doze dígitos foram trocados por `ba9876543210` nos cinco
identificadores de cada arquivo: 60 bytes, e o resto é o que era. O valor
original continua no histórico do git, até o commit anterior a este. Os SHA256
abaixo são os de depois da troca; antes dela, as duas eram `0180fd9d…364dec67`.

| Arquivo | O que é | Bytes | SHA256 |
|---|---|---|---|
| `bcdedit-enum-firmware-2026-12-06-antes-do-teste-da-hipotese.txt` | Antes do `/remove`: `{bootmgr}` e a "UEFI OS" na ordem | 1681 | `39d34262…37809a1e` |
| `bcdedit-enum-firmware-2026-12-06-depois-do-teste-da-hipotese.txt` | Depois do reinício da sondagem | 1681 | `39d34262…37809a1e` |

**As duas são iguais byte a byte, e é isso que elas provam.** O `/remove`
aconteceu entre elas e foi conferido na tela, mas não foi capturado: o
firmware recolocou a "UEFI OS" no mesmo lugar durante o boot. Então a ordem de
boot que o Windows lê não explica a falha da manhã, e uma conferência dela
antes de reiniciar recusaria um boot que funciona.

## O `Info-dmi.txt` de uma imagem (WPC-667, 07/12/2026)

A WPC-666 passou a ler de qual computador cada imagem é pela linha `UUID` do
bloco `System Information` do `Info-dmi.txt`, e não havia um arquivo real para
o teste: o parser foi escrito contra um texto montado no formato do
`dmidecode`. A restauração depende dessa leitura, porque uma leitura errada
recusaria a imagem no próprio computador de onde ela saiu. Esta é a primeira
captura.

**Foi a primeira captura anonimizada desta pasta, e a razão é o que ela
carrega.** Não é mais a única: as que vieram depois dizem, cada uma na sua
seção, o que foi trocado e quando. O arquivo traz o número único da
placa-mãe, o número de série dela e o de cada pente de memória, e este
repositório é público. Decidido em 07/12/2026: nada
que identifique o hardware desta mesa vai para o GitHub. Os seis valores foram
trocados por outros **do mesmo tamanho**, e o resto é o arquivo byte a byte —
25380 bytes nos dois, 74 deles diferentes:

| Onde | O que entrou no lugar |
|---|---|
| `UUID` do bloco `System Information` | `5e1c0a2b-7d39-4f60-9a8e-3b2c1d0e4f57`, inventado, em minúscula como o `dmidecode` escreve |
| `Serial Number` do bloco `Base Board Information` | `SERIAL-REMOVIDO` |
| `Serial Number` de cada um dos quatro `Memory Device` | `REMOVIDO` |

| Arquivo | O que é | Bytes | SHA256 |
|---|---|---|---|
| `info-dmi-05_2026-12-06__TOTAL-anonimizado.txt` | `D:\05_2026-12-06__TOTAL\Info-dmi.txt` — o backup inteiro desta mesa de 06/12/2026, gravado pelo Clonezilla 3.3.5-3 às 17:59 (`dmidecode 3.7`) —, com os seis valores trocados | 25380 | `07426233…588426af` |

O original, que fica só no dispositivo, tinha SHA256 `73add71e…e39a46cd`.

**O que a cópia prova é a forma, e a forma é o que o parser lê.** A primeira
linha, na coluna zero, é do Clonezilla e não do `dmidecode` (*"This image was
saved from this machine with DMI info at 2026-1206-2059:"*). O bloco do BIOS
se chama `Platform Firmware Information`, e não `BIOS Information`, porque o
`dmidecode 3.7` mudou o nome. E há outros números de série — o da placa e um
por pente de memória —, que a leitura tem de deixar de fora.
`src/computador.rs` cobra as três coisas a cada execução da suíte.

**O que ela não prova mais é o número, e isso passou para o hardware.** No
original, o `UUID` era o que o `Win32_ComputerSystemProduct` desta mesa
responde, em minúscula, conferido em 07/12/2026. Essa comparação mora agora em
`tests/e1_dispositivo_conectado.rs`: com o dispositivo conectado, todo
`Info-dmi.txt` que traga o número desta placa tem de ser lido como ela, e o
número nunca sai deste computador.

## O marco com dois computadores (WPC-669, 07/12/2026)

Até este dia, toda captura desta pasta vinha de um computador só. O marco do
ADR-0030 levou o mesmo dispositivo a um segundo, um notebook Lenovo com SSD
SAMSUNG MZVLW256HEHP-000L2 e o Windows em inglês, que nunca tinha visto o ARCA
e que já teve Linux instalado antes do Windows atual. Ele foi apresentado ao
dispositivo com o nome `CARR`. As cinco capturas abaixo são dele.

### O firmware de um computador novo, antes e depois do `arca sondar`

`bcdedit /enum firmware` numa sessão elevada, redirecionado para arquivo pelo
`cmd` (`cmd /c "bcdedit /enum firmware > ..."`), que grava os bytes como o
`bcdedit` os escreve. O Windows é em inglês e a saída é ASCII puro: não houve
conversão.

**As duas são anonimizadas, pela decisão de 07/12/2026 (WPC-667).** Os
identificadores que o Windows cria para as entradas do BCD terminam em doze
dígitos que são os mesmos em todas as entradas de um computador, e que
costumam ser o endereço da placa de rede dele (não conferido contra a placa).
Esses doze dígitos foram trocados por `0123456789ab` em cada identificador, e
o resto é o arquivo byte a byte. Os identificadores que o firmware cria
terminam em `806e6f6e6963` em qualquer computador, e ficaram como estavam.

| Arquivo | O que é | Bytes | Trocados | SHA256 | SHA256 do original |
|---|---|---|---|---|---|
| `bcdedit-enum-firmware-2026-12-07-computador-novo-antes-do-sondar.txt` | Antes de qualquer `arca sondar` nele: `{bootmgr}` e três entradas do firmware na ordem, nenhuma `ARCA` | 1365 | 84 | `4a694ef3…f881a5c1` | `f7f187ee…41a27a80` |
| `bcdedit-enum-firmware-2026-12-07-computador-novo-depois-do-sondar.txt` | Quinze minutos depois: o `arca sondar` criou a entrada, o boot único rodou a sondagem, o computador foi religado e o `arca resultado` colheu | 2178 | 108 | `fa5bed0a…32254efe` | `4496461b…82e702fa` |

Os originais ficam só no dispositivo, em `ARCAVAULT\ARCA-LOGS\marco-wpc-669\`.

**O que a segunda prova, e era o que se queria:** a entrada `ARCA` existe,
aponta para o `ARCABOOT` (`partition=E:`, `\EFI\boot\bootx64.efi`) e **não
está na ordem permanente**, depois do ciclo de boot inteiro. É C-4 medido no
firmware de outro fabricante, com a entrada criada pelo `arca sondar` e não
pelo `arca prepare`.

**O que ela mostra, e ninguém tinha pedido:** entre as duas, o firmware criou
por conta própria uma entrada `Linpus lite`, apontando para o
`\EFI\Boot\grubx64.efi` da mesma partição, e a pôs em **segundo lugar da ordem
permanente**. Não houve F12 nem menu: bastou o boot único. É o caminho 2 do
WPC-662 noutro fabricante. Nesta mesa a entrada equivalente se chama `UEFI OS`
e apareceu depois de um F8. `src/firmware.rs` cobra as três coisas a cada
execução da suíte.

O firmware desta mesa também foi capturado, antes e depois do primeiro comando
na volta do dispositivo. As duas saídas são iguais byte a byte, porque o
`{bootmgr}` já estava no topo e não houve o que devolver. Elas têm a mesma
forma das capturas de 06/12/2026 e não vieram para cá.

### A sondagem e o backup de um disco com marca de outro sistema

Cópias byte a byte do dispositivo, sem conversão e sem troca: nenhuma das três
traz número de série, nem número de placa.

| Arquivo | O que é | Bytes | SHA256 |
|---|---|---|---|
| `blkdev-list-da-sondagem-2026-12-07-disco-com-zfs-member.txt` | O `blkdev.list` que a sondagem do `CARR` gravou, na pasta `sondagem-<número da placa>` dele | 869 | `fc0d79bf…3af9024b` |
| `arca-check-2026-12-07-MARCO_SCI-reprovada.log` | `ARCAVAULT\MARCO_SCI\arca-check.log`: o `ocs-chkimg` da receita de backup, e o marcador que ela acrescenta | 841 | `5f83c4df…f9f993fd` |
| `saving-error-2026-12-07-MARCO_SCI.txt` | `ARCAVAULT\MARCO_SCI\saving-error-202612071904`, que o Clonezilla grava sozinho quando uma partição falha | 1920 | `91631504…4a9dc01d` |

**A linha do disco inteiro diz `zfs_member`.** Em todo `blkdev.list` visto até
aqui, a coluna `FSTYPE` da linha de um disco vinha vazia. Nesta, o
`nvme0n1` traz a marca de um ZFS que sobrou do Linux e sobreviveu à instalação
do Windows. A coluna ficou mais larga que o `squashfs` que a dimensionava, e o
`MODEL` começa duas colunas adiante: o parser de `src/blkdev.rs` acha o modelo
porque tira o deslocamento do cabeçalho de cada arquivo.

**O Clonezilla tratou o disco como partição.** O `saving-error` mostra o
`partclone.zfs` chamado sobre `/dev/nvme0n1`, a recusa (`not a readable ZFS
stripe pool`) e `Failed to save partition /dev/nvme0n1`. Na tela isso parou
duas vezes pedindo Enter, apesar do `-batch`. Depois ele salvou as quatro
partições de verdade, **não salvou a tabela de partição** (a pasta tem o
`nvme0n1-mbr` e nenhum `-pt.parted`, `-pt.sf` ou `-gpt.*`), e o `ocs-sr` saiu
com êxito: o `arca-fim.txt` diz `ARCA_BACKUP=OK`.

**É a primeira reprovação que ninguém forçou, e só o marcador a diz.** O
`ocs-chkimg` não escreveu resumo nenhum: parou em `Unknown partition table
format` e `Program terminated`, sem o `not restorable` que o ADR-0003 esperava
como segunda forma de reprovar. Quem escreveu `ARCA_VEREDITO=REPROVADA` foi o
ramo `else` da receita, pelo código de saída. Sem essa linha, o arquivo seria
um log sem veredito. `tests/e8_colher_o_desfecho.rs` cobra isso.

A sondagem já estava colhida quando o backup foi armado, às 18:58 do relógio
do Windows: a captura do `bcdedit` de depois dela é das 18:50. O `mtime` do
`blkdev.list` diz 15:41, que é P-7 pelo lado de sempre, e por isso o intervalo
não é contado em minutos aqui. O aviso estava no arquivo de onde o ARCA tira o
nome do disco, na coluna que ele não lê. O que fazer com isso está no WPC-673.

## A recusa por outro computador (WPC-676, 08/12/2026)

O marco das travas do ADR-0031. Uma verificação armada no `WPC` foi levada,
sem rodar, a um terceiro computador que o dispositivo nunca tinha visto (ele
não rodou `arca sondar`). Lá a trava 2 recusou, e a receita gravou os dois
arquivos abaixo, na pasta `ARCA-LOGS\verificacao-TRAVAS_WPC\`. A mesma recusa,
antes, no `CARR`, gravou na mesma pasta, e o arquivo dela foi truncado pelo
`>` da receita seguinte: os dois que ficaram são os do terceiro computador.

| Arquivo | O que é | Bytes | SHA256 | SHA256 do original |
|---|---|---|---|---|
| `arca-fim-verificacao-2026-12-08-recusada-noutro-computador.txt` | O `arca-fim.txt` da recusa, byte a byte: o selo, `ARCA_COMPUTADOR=OUTRO` e `ARCA_FIM` | 58 | `2c7506da…2fba9032` | o mesmo |
| `arca-placa-2026-12-08-recusada-noutro-computador-anonimizado.txt` | O `arca-placa.txt`, a saída do `dmidecode -s system-uuid` no boot, com o número trocado | 37 | `4884fa12…06577432` | `1286aaa8…ac670504` |

**O `arca-placa.txt` é anonimizado, pela decisão de 07/12/2026 (WPC-667).** O
número da placa-mãe do terceiro computador foi trocado por
`6b2e9d14-3c80-4a57-b1f6-0d9e8c7a5b23`, inventado, do mesmo tamanho e em
minúscula, como o `dmidecode` escreve. O resto é o arquivo byte a byte: uma
linha só, terminada em LF. O `arca-fim.txt` não traz identificador nenhum, e
entrou como está.

**O que os dois provam.** O julgamento da recusa tinha sido escrito contra um
`arca-fim.txt` montado à mão na WPC-675. Este é o que o Clonezilla escreveu, e
o `arca resultado` daquele computador o julgou `recusada`.
`tests/e8_colher_o_desfecho.rs` cobra o julgamento e o nome que a tela dá aos
dois computadores: o `WPC` pelo nome, e o computador desconhecido pelo número,
lido do `arca-placa.txt` como o `dmidecode` o deixou.

Os `grub.cfg` armados não vieram: o `arca resultado` os desarma ao colher, e a
receita de cada um está inteira nas transcrições do WPC-676 e nos testes de
`src/receita.rs`.

## A bancada do pendrive (WPC-684, 09/12/2026)

Em 25/08/2026 o `bcdedit` recusou em silêncio o Kingston DataTraveler Max, e
desde então o ARCA só existe em SSD externo. O mapa WPC-681 quis saber se há
caminho para o pendrive, e a primeira bancada dele repetiu a medição antes de
procurar outro caminho. **A recusa não se repetiu.** Estas oito são o que essa
bancada deixou.

O computador é o `WPC` (placa ASUS TUF GAMING X870-PLUS WIFI, firmware AMI
1805, datado de 17/09/2026) e o pendrive é um Kingston DataTraveler Max de
256 060 514 304 bytes, o mesmo modelo e o mesmo tamanho do de 25/08. É a mesma
unidade, e quem diz é o usuário, no mesmo dia: número de série não entra em
captura, e nenhum arquivo daqui o confere.

**Não são a saída do `bcdedit` byte a byte.** Quem escreveu os arquivos foram
três roteiros de PowerShell 7 rodados pelo usuário numa sessão elevada: eles
leem a saída do `bcdedit` linha a linha e a gravam com `Set-Content` em UTF-8
sem BOM. As quebras são CRLF porque o PowerShell as escreve assim, e não porque
o `bcdedit` as mandou. O texto de cada linha é o que o `bcdedit` respondeu.

**As oito são anonimizadas como as de 06/12 (WPC-674).** Os doze dígitos finais
dos identificadores que o Windows cria foram trocados por `ba9876543210`; os
que o firmware cria terminam em `806e6f6e6963` em qualquer computador, e
ficaram. O tamanho não muda. Os originais ficam só neste computador, em
`.tasks/bancada-pendrive/capturas/`, que o git ignora.

| Arquivo | O que é | Bytes | Trocados | SHA256 | SHA256 do original |
|---|---|---|---|---|---|
| `bancada-pendrive-2026-12-09-passo-1-antes.txt` | 14:01. O computador, a NVRAM resumida e os discos, antes de tudo | 1908 | 0 | `275f6f87…25b5543a` | o mesmo |
| `bcdedit-enum-firmware-2026-12-09-pendrive-antes-do-prepare.txt` | 14:01. `bcdedit /enum firmware` antes do `arca prepare` | 1505 | 12 | `f7337a15…9d06bfbb` | `34b7939b…ad44b372` |
| `bcdedit-enum-firmware-2026-12-09-pendrive-depois-do-prepare.txt` | 14:15. Depois do `arca prepare` das 14:11, que criou a entrada `ARCA` | 2069 | 36 | `a3d9027f…2530a92c` | `bebcdd76…368f627f` |
| `bancada-pendrive-2026-12-09-passo-3-formas.txt` | 14:15. O que o Windows diz do pendrive, cada `bcdedit` rodado com a resposta e o código, e a releitura depois de cada gravação | 7170 | 132 | `a3129270…5bc320f4` | `b0eb2e23…69ac6771` |
| `bcdedit-enum-firmware-2026-12-09-pendrive-armada.txt` | 14:16. Com a entrada de teste apontada para o pendrive e o `bootsequence` nela | 2712 | 72 | `7c9e46b3…60ff08a9` | `69e9c0f0…6671c764` |
| `bcdedit-enum-firmware-2026-12-09-pendrive-depois-do-religar.txt` | 14:22. Depois do boot único e de religar, antes de apagar a entrada de teste | 2231 | 60 | `3101c016…ce841d71` | `e9b01682…7584c1b9` |
| `bancada-pendrive-2026-12-09-passo-5-depois.txt` | 14:21. A comparação com o passo 1 e a limpeza | 4349 | 84 | `b2c87976…afbd59ed` | `805fe6d6…063c10b8` |
| `bcdedit-enum-firmware-2026-12-09-pendrive-final.txt` | 14:22. Depois de apagada a entrada de teste | 1652 | 36 | `864378d4…9f2d5e43` | `a8d9535e…cb4179c1` |

### O que elas mostram

**O `partition=` gravou no DataTraveler Max.** Na entrada de teste, cópia do
`{bootmgr}` como manda o ADR-0017, o controle no `C:` foi relido como
`partition=C:` e o pendrive como `partition=E:`, duas vezes. O `arca prepare`
tinha feito o mesmo minutos antes, pelo código: o `arca.log` das 14:11 diz
"entrada criada", e a captura das 14:15 mostra a `ARCA` com `partition=E:`. É o
contrário de 25/08, com o mesmo comando e o mesmo modelo de pendrive.

**Por que mudou não está determinado.** O pendrive é o mesmo, então a diferença
não é dele: a pergunta que 25/08 deixou, se o bloqueio era do modelo ou daquela
unidade, perdeu o objeto. O firmware da placa é de 17/09/2026, posterior à
medição de 25/08; o Windows de então e o de agora não foram comparados. Nenhum
dos dois foi isolado. A hipótese que o mapa tinha para a
recusa, o protocolo USB, sai enfraquecida: o serviço do controlador hoje é o
`UASPStor`, e gravou. O protocolo de 25/08 não foi medido.

**O Windows continua sem chamar esse pendrive de removível**: `External hard
disk media` no disco e `Fixed` nos dois volumes, igual a 25/08.

**O boot único levou ao pendrive.** Reiniciado com o `bootsequence` na entrada
de teste, o `WPC` parou no menu do GRUB 2.14-5 do Clonezilla live 3.3.5-3, sem
F12. O usuário fotografou a tela; a foto não está aqui. Religado, o Windows
subiu sozinho, e o `bootsequence` tinha sido consumido.

**O firmware criou a entrada dele, e desta vez com `device`.** Depois do boot
há uma `UEFI OS` com `partition=E:` e `\EFI\BOOT\BOOTX64.EFI` em maiúsculas, a
escrita que o marco de 22/08 já atribuía ao firmware. Ela entrou na ordem
permanente depois do `{bootmgr}`, no lugar das três entradas sem alvo
(`UEFI:CD/DVD Drive`, `UEFI:Removable Device`, `UEFI:Network Device`), que
sumiram. Ninguém mexeu nessa ordem: é o
[ADR-0009](../../docs/adr/0009-a-ordem-permanente-muda-no-ciclo-de-boot.md) de
novo. E o identificador `{59fd5611-…}` era `UEFI:CD/DVD Drive` às 14:01 e é a
`UEFI OS` às 14:22, que é o achado de 25/08 repetido: ele nomeia a vaga, e não
a entrada.

**As duas entradas criadas pelo `bcdedit` atravessaram esse boot.** A `ARCA` e
a de teste estavam lá depois de religar, com o mesmo `device` e o mesmo `path`.

**A entrada `ARCA` do SSD não estava na NVRAM no começo.** Às 07:17 do mesmo
dia o `arca.log` registra um `prepare` do KGSSE100 com "entrada reusada"; o
Windows foi reiniciado às 13:18; às 14:01 não há `ARCA` nem `UEFI OS`. Se o SSD
estava desconectado nesse reinício não foi conferido, e a causa fica em aberto.

### O que elas não mostram

- **O ciclo no pendrive.** A prova é o menu subir. Backup, verificação e
  restauração gravando no `ARCAVAULT` de um pendrive não rodaram.
- **Um boot sem o pendrive conectado**, e o que sobra das entradas depois dele.
- **O `hd_partition=` e o provedor WMI do BCD.** O roteiro só passava a eles se
  o `partition=` não gravasse.
- **Outro computador e outro pendrive.** O `CARR` não foi testado, nem um
  pendrive que o Windows chame de `Removable media`.

**Uma linha do passo 1 engana quem lê depressa:** "Windows 10 Pro". É o
`ProductName` do registro, que continua dizendo Windows 10 no Windows 11; o
build `26320` é que identifica o sistema.

## Os boots sem dispositivo, lidos do log do Windows (WPC-691, 09/12/2026)

A bancada do pendrive começou sem a entrada `ARCA` na NVRAM, e a suspeita que
ficou foi a que o
[ADR-0012](../../docs/adr/0012-a-restauracao-devolve-a-ordem-permanente-de-dentro-da-imagem.md)
já tinha deixado nomeada em 24/08: a de que o firmware apaga, ao ligar, a
entrada de um disco que não está conectado. Um pendrive passa quase todos os
boots fora do computador, e o mapa WPC-681 abriu um ticket para medir isso com
dois religares. **A medição não rodou, porque o `WPC` já a tinha feito sem
ninguém pedir**: o log System do Windows guarda cada boot e cada volume
montado, e o `arca.log` diz se a entrada estava lá no comando seguinte. O
usuário decidiu, no mesmo dia, fechar o ticket com essa leitura.

**Não é saída de ferramenta nenhuma, byte a byte.** Quem escreveu o arquivo foi
um roteiro descartável de PowerShell 7, sem privilégio, que só lê. Ele junta
numa linha do tempo quatro eventos do log System (`Kernel-General 12`, o
Windows iniciou; `Kernel-Power 109`, como ele tinha parado; `Ntfs 98`, um
volume NTFS foi montado; `TPM-WMI 1808`, que traz a versão do firmware) e as
linhas do `%LOCALAPPDATA%\ARCA\arca.log` que dizem de preparar, de armar ou da
entrada. As quebras são CRLF porque o PowerShell as escreve assim. O roteiro
fica em `.tasks/bancada-pendrive/`, que o git ignora.

**Dois identificadores já saem mascarados do roteiro**, e por isso não há
original com eles: o da entrada de firmware vira `{…}`, e o número único da
placa-mãe, que dá nome à pasta da sondagem, vira `<PLACA>`. Os selos ficam: são
sorteados a cada job, e não dizem nada do hardware.

| Arquivo | O que é | Bytes | SHA256 |
|---|---|---|---|
| `boots-sem-dispositivo-2026-12-09.txt` | 15:13. Cada boot do `WPC` desde 03/12, o volume NTFS externo montado nele ou depois dele, e as linhas do `arca.log` | 9734 | `d42a99ca…6edc9f7b` |

### Como um log de volumes diz se o dispositivo estava conectado

O `ARCAVAULT` é NTFS, e o Windows registra um `Ntfs 98` cada vez que monta um
volume NTFS. Com o dispositivo conectado no boot, o evento sai entre 9 e 37
segundos depois do início do sistema: é o que se vê nos boots que voltam de uma
sondagem ou de um backup, em que o dispositivo estava lá por força. Um boot sem
volume NTFS externo nos primeiros 90 segundos é lido como boot sem dispositivo.
O `ARCABOOT` é FAT32 e não deixa esse evento, então quem responde pelo
dispositivo inteiro é o `ARCAVAULT`.

Dois dos boots têm prova que não depende dessa leitura. Em 08/12, às 16:49 e às
17:03, uma verificação foi armada no `WPC` e o dispositivo foi levado a outro
computador sem rodar, que era o marco da WPC-676 ("A recusa por outro
computador", acima). Nas duas vezes o `WPC` reiniciou com o boot único marcado
e o Windows voltou em 25 segundos, sem passar pelo Clonezilla.

### O que ela mostra

**A entrada `ARCA` atravessou seis boots sem dispositivo.** Em cada um, a linha
seguinte do `arca.log` que fala da entrada a encontrou no firmware:

| Boot sem dispositivo | A entrada apontava para | Quem a encontrou depois |
|---|---|---|
| 06/12 12:03:51 | KGSSE100, preparado às 11:53 | `arca status` das 12:24:37: "entrada do ARCA: ARCA (Propria)" |
| 08/12 14:40:09 | SanDisk, preparado em 07/12 às 17:12 | o armar das 16:13:36: "(ja era do ARCA)" |
| 08/12 16:49:40 | o mesmo | o armar das 17:03:41 |
| 08/12 17:04:19, 08/12 18:42:43 e 09/12 03:47:07 | o mesmo | `arca prepare` das 07:17:56: "reusada" |

O armar não cria entrada (C-4), e a única linha "criada" do `arca.log` inteiro
é a das 14:11 de 09/12. Nenhuma das seis é uma entrada refeita no caminho.

**O firmware é o mesmo em todos**: 1805, do primeiro boot do log ao último. A
placa não foi atualizada no meio.

**A única perda é a de 09/12 às 13:18.** O `arca prepare` das 07:17 disse
"reusada"; o `WPC` foi desligado às 09:39 e ligado às 13:18, sem dispositivo; a
leitura das 14:01 não tem `ARCA`
(`bcdedit-enum-firmware-2026-12-09-pendrive-antes-do-prepare.txt`, na seção de
cima), e o `arca prepare` das 14:11 disse "criada".

**O que separa essa perda das seis sobrevivências é um boot.** Nas seis, o
dispositivo para o qual a entrada apontava já tinha passado por pelo menos um
boot conectado ao `WPC` depois de preparado. Na perda, não: o KGSSE100 foi
preparado às 07:17 com o Windows ligado, a entrada foi reapontada para as
partições novas, e o primeiro boot depois disso já foi sem ele. É um padrão com
um caso só do lado da perda, e não uma causa medida.

### O que ela não mostra

- **O pendrive.** Os seis boots são de SSD em caixa USB. A entrada do pendrive
  tem a mesma forma, uma cópia do `{bootmgr}` apontada para o `ARCABOOT`, mas
  ele mesmo não passou por um boot fora do computador. Quem mede isso é o marco
  no `CARR` (WPC-690), cujo ciclo religa sem o dispositivo depois do backup.
- **A causa da perda de 09/12.** Ninguém tentou repeti-la. O que foi feito ao
  ligar o `WPC` às 13:18, antes de o Windows subir, não está em log nenhum.
- **Antes de 03/12.** O log System começa em 03/12 às 20:22, e os quatro backups
  de 28/11 ficam fora dele. Entre 03/12 e 06/12 há boots sem dispositivo, mas o
  `arca.log` não tem linha nesses dias que diga da entrada.
- **A NVRAM.** Nenhuma linha daqui é leitura do firmware: a presença da entrada
  é o que o `arca` disse dela ao rodar.

## O pendrive que o Windows chama de removível (WPC-690, 09/12/2026)

O marco do ciclo inteiro num pendrive começou no `WPC`, pelo `arca prepare`, e
parou no primeiro passo que grava. O pendrive é um Kingston DataTraveler 70 novo.
O `Get-Disk` do `WPC`, lido pelo agente antes do preparo, deu a ele
123 983 626 240 bytes, e o Windows o chama de `Removable Media` no disco e de
`Removable` no volume. É o primeiro disco assim a passar pelo ARCA: até a
WPC-693, ele seria recusado antes da confirmação.

| Arquivo | O que é | Bytes | Trocados | SHA256 | SHA256 do original |
|---|---|---|---|---|---|
| `arca-log-wpc-2026-12-09-prepare-do-pendrive-anonimizado.txt` | As linhas 242 a 260 do `arca.log` do `WPC`, das 19:14:06 às 19:30:15: os dois preparos recusados, um `--version` e o preparo com o conserto | 6415 | 33 | `35ff4086…47d2cd19` | `0879d264…603b4673` |

É um recorte, e não o arquivo inteiro: as linhas são as do `arca.log`, byte a
byte, com LF. As duas linhas de recusa trazem dentro delas um CRLF, porque a
mensagem do PowerShell veio com um. Os doze dígitos finais do identificador da
entrada `ARCA` do `WPC` viraram `ba9876543210`, como nas capturas desta mesa de
06/12 (WPC-674). O `Activity ID` das recusas é do provedor de armazenamento do
Windows, e não do hardware, e ficou como veio.

**O nome de usuário do Windows desta mesa escapou da primeira troca, e saiu em
10/12/2026 (WPC-702).** Ele está nas três linhas do pacote guardado, no caminho
do `%LOCALAPPDATA%`, e virou `usuario`, do mesmo tamanho: são os 21 que a coluna
de trocados soma aos doze dígitos. Até essa data, o SHA256 publicado era
`2b605f85…24fdebcd`, e esse arquivo continua no histórico do git.

O `arca.log` das 19:14:25 registra a recusa: *"o particionamento do disco 1
falhou"*, com o `Initialize-Disk` respondendo *"The disk has already been
initialized"*. O `Clear-Disk` já tinha rodado. Lido logo depois, o disco estava
em MBR e sem partição nenhuma: o `Clear-Disk` tirou a partição de fábrica e
deixou a tabela. Nos dois dispositivos de 25/08 ele deixava o disco `RAW`, e o
script contava com isso. Um deles era um pendrive, o DataTraveler Max, mas o
Windows o chama de `External hard disk media`: o que separa os casos é a
etiqueta, e não o tipo do aparelho.

### A medição à mão, antes do conserto

**Não é saída de ferramenta nenhuma, byte a byte.** Quem escreveu o arquivo foi
um roteiro descartável de PowerShell, rodado pelo usuário num terminal de
administrador, sob o `powershell.exe` 5.1, que é o que o ARCA chama. Antes de
cada passo que grava, ele conferia o modelo e o tamanho do disco 1. Depois de
cada passo, escrevia o estilo da tabela, as partições e o `MediaType`. O roteiro
fica em `.tasks/wpc-690/`, que o git ignora. Entre a recusa e a medição, o
pendrive foi trocado de porta, e o Windows continuou a chamá-lo de
`Removable Media`.

As quebras são CRLF porque o PowerShell as escreve assim. **O original começava
com um BOM**, os três bytes que o `Out-File -Encoding utf8` do 5.1 põe no
começo. Eles saíram, e o resto é o arquivo byte a byte. O BOM é do roteiro, que
escolheu esse `Out-File`, e não do que se mediu, e o repositório guarda texto em
UTF-8 sem BOM. O SHA256 do original fica na tabela. Não há identificador:
nenhum número de série, e o único GUID é o tipo de partição de dados básicos,
que é o mesmo em qualquer disco.

| Arquivo | O que é | Bytes | SHA256 | SHA256 do original |
|---|---|---|---|---|
| `medicao-gpt-removivel-2026-12-09.txt` | 19:21. Converter para GPT, apagar de novo, e o resto do script do `arca prepare` à mão | 2342 | `64390ad3…d5a18250` | `d7b3abb8…44e48ae8` |

**As partições sem letra aparecem com um byte zero** depois de `letra=`. É o
`DriveLetter` que o `Get-Partition` devolve para uma partição sem letra, escrito
como veio. O leitor do ARCA só aceita letra de A a Z, e não o confunde com uma.

### O que ela mostra

**O `Set-Disk -PartitionStyle GPT` converte o MBR vazio, e não cria MSR.**
Depois dele, o disco é GPT com zero partições. Nos dispositivos de 25/08, quem
fazia o GPT era o `Initialize-Disk`, e ele criava uma MSR sozinho. Por isso a
captura salta do passo 1 para o 3: o passo 2 era o `diskpart`, que o roteiro só
tentaria se o `Set-Disk` não convertesse.

**O `Clear-Disk` de um GPT removível o deixa GPT**, e não `RAW`. Aqui o GPT
estava vazio. Somado à recusa das 19:14, isso diz que, nas duas vezes em que se
mediu, num disco `Removable Media`, o `Clear-Disk` tirou as partições e deixou a
tabela.

**O resto do script funciona nele.** As duas partições, o NTFS e o FAT32 com os
rótulos, e as letras, `D:` e `E:`. Os dois volumes saem `Removable`.

**A GPT deste pendrive cobrou 2 MiB, e não 1,4 MB.** O `LargestFreeExtent` ficou
2 097 152 bytes abaixo do tamanho do disco, contra os 1 400 832 que os discos de
256 GB mediram em 25/08. O `New-Partition` arredondou para cima, até o MiB, a
`ARCAVAULT` que o plano pediu. A `ARCABOOT` ficou com o resto:
1 676 673 024 bytes, 1599 MiB, um a menos que os 1600 do plano. A releitura não
confere tamanho, e o Clonezilla cabe com folga.

### O conserto

O script do `arca prepare` olha o estilo que o `Clear-Disk` deixou. No `RAW`,
roda o `Initialize-Disk`. No MBR, o `Set-Disk`. No GPT, nada. Num estilo que
ninguém mediu, recusa. Os testes de `src/adaptadores/windows/particionador.rs`
cobram cada estilo, e o
[ADR-0025](../../docs/adr/0025-o-arca-particiona-em-gpt.md) ganhou a nota.

O `arca prepare` com o conserto rodou no mesmo pendrive às 19:28. O `arca.log`
diz `apagando 2 particao(oes)`, as da medição, e às 19:30 `preparado o disco 1 ·
ARCAVAULT em D: · ARCABOOT em E: · Clonezilla 3.3.5-3 · entrada {…} reusada`. O
disco entrou em GPT, com as partições da medição, e pela medição o `Clear-Disk`
de um GPT removível o deixa GPT. Então o ramo que rodou deve ter sido o do GPT. O
script não registra qual ramo tomou, e o do `RAW` deixaria as mesmas linhas no
`arca.log`. O ramo do MBR, o de todo pendrive que sai da fábrica, rodou só pela
medição à mão: dentro do ARCA, não.

### O ciclo no `CARR`, e as seis capturas que ele deixou

Com o pendrive preparado, o resto do marco rodou no `CARR`, o notebook do marco
de 07/12. O Windows dele foi reinstalado na manhã de 09/12 (WPC-680) e agora é
em português: a saída do `bcdedit` traz os acentos na página de código do
console, como as desta mesa. O usuário rodou cada comando num terminal de
administrador e gravou as leituras numa pasta do próprio dispositivo,
`ARCAVAULT\ARCA-LOGS\marco-wpc-690\`. Os originais ficam lá e em
`.tasks/wpc-690/originais/`, que o git ignora.

O ciclo inteiro passou. A sondagem, o backup `PENDRIVE_CARR`, de 15,2 GB, a
verificação completa e a restauração terminaram com desfecho concluída. O backup
e a verificação deram veredito aprovado. As telas do `arca resultado` estão
transcritas nos comentários do WPC-690.

| Arquivo | O que é | Bytes | Trocados | SHA256 | SHA256 do original |
|---|---|---|---|---|---|
| `carr-2026-12-09-o-windows-ve-o-pendrive.txt` | 19:47. O `Win32_DiskDrive` e o `Get-Volume` do `CARR` com o pendrive conectado | 939 | 0 | `1dee8eba…029e2545` | o mesmo |
| `bcdedit-enum-firmware-2026-12-09-carr-pendrive-antes-do-sondar.txt` | 19:48. Antes do `arca sondar` | 2298 | 132 | `436ff325…1e9615a4` | `4e37b760…64156749` |
| `bcdedit-enum-firmware-2026-12-09-carr-pendrive-depois-do-sondar.txt` | 19:52. Depois da sondagem e do `arca resultado` | 2308 | 132 | `05e16b83…a75d7212` | `09ecbc1c…fe81d010` |
| `bcdedit-enum-firmware-2026-12-09-carr-pendrive-depois-do-boot-sem-ele.txt` | 20:27. O backup desligou o `CARR`, que foi religado sem o pendrive. O pendrive voltou com o Windows de pé, e a leitura veio antes de qualquer comando do ARCA | 2308 | 132 | `05e16b83…a75d7212` | `09ecbc1c…fe81d010` |
| `arca-log-carr-2026-12-09-marco-pendrive-anonimizado.txt` | 20:36. O `%LOCALAPPDATA%\ARCA\arca.log` do `CARR`, copiado pelo Explorer antes da restauração, que o troca pelo de dentro da imagem | 4545 | 108 | `985625e7…c294827f` | `9078b54d…1fd9dcb3` |
| `blkdev-list-da-sondagem-2026-12-09-pendrive.txt` | O `blkdev.list` que a sondagem gravou na pasta do `CARR`, com o carimbo das 16:50 do relógio do Clonezilla (P-7) | 856 | 0 | `a37a12fa…84f1f272` | o mesmo |

**Como cada uma foi escrita.** A primeira saiu do PowerShell 7.7.1, com
`Format-List` e `Out-File -Encoding ascii`, e as quebras são CRLF por causa dele.
As do `bcdedit` saíram pelo `cmd /c "bcdedit /enum firmware > …"`, que grava os
bytes como o `bcdedit` os escreve. O `arca.log` e o `blkdev.list` são cópias byte
a byte, com LF.

**O que foi trocado**, pela decisão de 07/12/2026 (WPC-667):

- **Nos identificadores do BCD**, os doze dígitos finais, que são os mesmos em
  todas as entradas deste Windows, viraram `0123456789ab`, como nas capturas do
  `CARR` de 07/12. Neste `CARR` reinstalado, até as entradas que o firmware
  criou terminam nesses doze dígitos, e nenhuma em `806e6f6e6963`.
- **No `arca.log`**, o mesmo nos três identificadores da entrada `ARCA`. O número
  da placa-mãe, que dá nome à pasta da sondagem, virou
  `C4A7E1D2-9B30-4F68-A215-7E0B3D9C6F81`, inventado, do mesmo tamanho e em
  maiúsculas, como o Windows o escreve.

O tamanho de nenhum arquivo muda.

**O `arca.log` termina antes da restauração**, porque foi copiado antes dela. O
que prova a restauração são os registros que a receita gravou no dispositivo,
byte a byte e sem identificador nenhum:

| Arquivo | O que é | Bytes | SHA256 |
|---|---|---|---|
| `arca-fim-sondagem-2026-12-09-pendrive.txt` | O `arca-fim.txt` da sondagem: `ARCA_PROBE=OK` | 50 | `c7a97312…d5ea6199` |
| `arca-fim-backup-2026-12-09-pendrive.txt` | O do backup `PENDRIVE_CARR`: `ARCA_BACKUP=OK` | 51 | `58031558…10b9b627` |
| `arca-fim-verificacao-2026-12-09-pendrive.txt` | O da verificação completa: `ARCA_VERIFY=OK` | 51 | `a0349e08…65092592` |
| `arca-fim-restauracao-2026-12-09-pendrive.txt` | O da restauração: `ARCA_RESTORE=OK`, com o selo `9b6e3b21bc890f9f` | 52 | `cb8e5871…7bed912b` |
| `arca-restore-2026-12-09-PENDRIVE_CARR.log` | O `arca-restore.log` da restauração, com os escapes de terminal do Clonezilla, até `Ending /usr/sbin/ocs-sr at 2026-12-09 20:48:27 UTC` | 16614 | `74a49653…cf877aed` |

Os selos das três primeiras são os que o `arca.log` registra ao armar e ao
colher. Os `arca-placa.txt` de cada pasta trazem o número da placa do `CARR`, e
ficaram no dispositivo, junto com o `arca-check.log` da imagem.

**O que só a palavra do usuário prova.** Que o `CARR` voltou sozinho ao Windows
depois da sondagem e da restauração, e que o boot das 20:27 aconteceu sem o
pendrive conectado. As telas de cada `arca resultado` foram fotografadas e
transcritas nos comentários do WPC-690, e as fotos não vieram para cá. O log do
Windows do `CARR`, que diria dos boots, foi trocado pela restauração.

#### O que elas mostram

**O Windows do `CARR` também chama o pendrive de removível**: `Removable Media`
e `USB` no disco, e `Removable` nos dois volumes. O `Win32_DiskDrive` dá
123 979 645 440 bytes, menos que os 123 983 626 240 do `Get-Disk`, que é a régua
do ADR-0010.

**A entrada `ARCA` já existia, e a sondagem a reapontou.** Às 19:48 ela estava
com `device unknown`. O `arca.log` diz que o `arca sondar` das 08:32 a criou
com `partition=E:`. Naquela hora, na conferência da manhã (WPC-680), o
dispositivo conectado era o HD dela, e às 19:48 esse HD estava desconectado. Às 19:52 ela tinha `partition=E:`, o `ARCABOOT` do dispositivo, e
continuava fora da ordem permanente (C-4). A linha do `arca.log` que arma a
sondagem não diz o que fez com a entrada, e só a do backup diz.

**A entrada atravessou um boot sem o pendrive.** A leitura das 20:27 é byte a
byte igual à das 19:52: as duas têm o mesmo SHA256 antes e depois da troca. É o
caso que a WPC-691 não tinha medido, porque os seis boots dela eram de SSD.
Depois dessa leitura, o `arca verify --completo` armou sem a recusa "perdeu a
entrada de boot do ARCA".

**O firmware apontou para o pendrive a entrada que ele mesmo criou.** A
`Linpus lite`, segunda na ordem permanente, estava com `device unknown` às 19:48
e com `partition=E:` às 19:52, para o `\EFI\Boot\grubx64.efi` do pendrive. É o
mesmo comportamento que o marco de 07/12 registrou no `CARR`, agora com um
pendrive.

**Para o Linux, o pendrive é o `sda`**, com a `ARCAVAULT` montada em
`/home/partimag` e a `ARCABOOT` em `vfat`. O `arca backup` nomeou o `nvme0n1`
pelo modelo, como sempre faz.

## O `stderr` de um erro do PowerShell (WPC-703, 10/12/2026)

Cópia byte a byte, sem conversão: o que o `powershell.exe` escreveu no
`stderr` deste computador, na página de código do console (850), com o
`stdout` e o `stderr` redirecionados, como o `Command::output()` dos
adaptadores os redireciona. Não tem identificador nenhum desta mesa: o disco
pedido não existe.

| Arquivo | O que é | Bytes | SHA256 |
|---|---|---|---|
| `powershell-stderr-de-um-erro-2026-12-10.txt` | O `stderr` de `powershell.exe -NoProfile -NonInteractive -EncodedCommand`, com o script abaixo. Saiu com código 1 e `stdout` vazio | 764 | `02365f22…23c9d817` |

O script tem as duas primeiras linhas do de particionamento
(`src/adaptadores/windows/particionador.rs`) e falha sem tocar em disco
nenhum:

```powershell
$ProgressPreference='SilentlyContinue'
$ErrorActionPreference='Stop'
$n = 9999
$estilo = [string](Get-Disk -Number $n).PartitionStyle
"nao devia chegar aqui"
```

**O erro chega em CLIXML.** O `$ProgressPreference` zera o progresso, como o
`wmi.rs` registra desde a E6, mas não o erro: ele vem num `<Objs>` com uma
`<S S="Error">` por linha, e as quebras de linha viram `_x000D__x000A_`. Só a
primeira linha, `#< CLIXML`, termina em CRLF. Era o que os dois `rodar` dos
adaptadores passavam à tela até a WPC-705, no mesmo dia. Desde então o
`rodar` é um só, em `wmi.rs`, e o `de_clixml` de
`src/adaptadores/windows/texto.rs` desfaz o envelope antes de o motivo chegar
à tela. Esta captura é o oráculo do teste dele.
