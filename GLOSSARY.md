# ARCA

Automatizador de Clonezilla para backup e restauração de imagem de disco, de uso pessoal. O ARCA nunca lê nem escreve disco: ele prepara o ambiente, monta a receita, dispara o boot único e colhe o que o Clonezilla deixou escrito.

## Language

**As listas _Evitar_ valem para o código e os documentos, e não para o texto que o usuário lê.** A tela continua com o termo simples — "ordem de boot", "PC", "Verificacao:" —, e quem lê o código e os documentos usa o termo daqui. Decidido pelo usuário em 10/12/2026 (WPC-701), quando a análise do app achou esses três na tela e perguntou quem estava certo.

### O dispositivo

**Dispositivo**:
O disco externo (SSD, HD ou pendrive) que carrega o Clonezilla e as imagens juntos, com as partições `ARCABOOT` e `ARCAVAULT`. **Desde a E10 o ARCA faz um**: `arca prepare` particiona um disco qualquer, rotula as duas partições, instala o Clonezilla e cria a entrada de boot. O que separa um disco de um dispositivo é isso — e não haver sido comprado como tal. **O tipo do aparelho não faz outro conceito**: pendrive, SSD e HD são o que se tem na mão, e dispositivo é o que o `arca prepare` faz de qualquer um deles. Decidido em 09/12/2026 (WPC-687), quando um pendrive preparado bootou sozinho no Clonezilla; até ali a definição dizia "o SSD externo". Os dispositivos são intercambiáveis para a receita, que só cita o `ARCAVAULT`, e não precisam ser iguais para quem os usa: o `ARCABOOT` de cada um pode levar um nome, `ARCA-<texto>` (C-16).
_Evitar_: pendrive, mídia, unidade, drive

**Preparar**:
Transformar um disco num dispositivo: apagar a tabela de partição, criar as duas, rotulá-las, instalar o Clonezilla e criar a entrada de boot. É a **única** operação do ARCA que destrói dados sem reiniciar o computador, e a única que roda antes de existirem os rótulos pelos quais todas as outras se localizam.
_Evitar_: formatar, instalar, inicializar

**Pacote guardado**:
A cópia conferida do zip do Clonezilla neste PC, em `%LOCALAPPDATA%\ARCA\`, na mesma pasta do `arca.log`, nomeada pela versão: `clonezilla-live-3.3.5-3-amd64.zip`. É de onde o `arca prepare` sem `--iso` tira o Clonezilla desde PR-7, e só existe com esse nome depois de passar no SHA256 compilado — o download em andamento mora ao lado, num `.parcial`, que se retoma. Guardado não é confiado: o SHA256 é conferido a cada uso, no pré-voo e de novo no passo 7.

**Dois caminhos o alimentam, e dão o mesmo pacote.** Um é o download do pré-voo. O outro, desde 23/10/2026, é o `--iso` que passa no SHA256 compilado, copiado pelo mesmo `.parcial` e conferido antes de ganhar o nome. O arquivo do `--iso` fica onde está, e o preparo daquela vez continua saindo dele. O que faz do arquivo o pacote é o SHA256, e não de onde ele veio. Antes disso, quem baixava pelo navegador e passava o `--iso` copiava o arquivo à mão a cada preparo ([ADR-0029](docs/adr/0029-a-fonte-lenta-perde-a-vez-e-o-iso-fica-guardado.md)).

**Não é a cópia de PR-3.** Aquela mora no dispositivo, no `ARCAVAULT`, para o dispositivo se reconstruir sozinho, e o passo 5 do próximo preparo a apaga junto com o resto. O pacote guardado mora fora do dispositivo justamente por isso: o que o leva embora é uma restauração do `C:`, e ela custa um download, nada mais ([ADR-0028](docs/adr/0028-nenhum-download-depois-do-ponto-sem-volta.md)).
_Evitar_: cache, cópia local, pacote baixado, ISO

**ARCABOOT**:
A partição FAT32 do dispositivo, de onde o computador boota. Guarda o Clonezilla, o `grub.cfg` e o estado do job. Está sempre fora da imagem. **O nome é o papel, e o rótulo pode ser outro**: o `arca prepare` grava `ARCABOOT`, e o usuário pode renomeá-lo no Explorer para `ARCA-<texto>`, com até 6 caracteres depois do hífen (C-16). Um volume cujo rótulo tem uma dessas duas formas é um **volume de boot**. Ele só é o `ARCABOOT` do dispositivo quando é o único na mesa e está no mesmo disco físico do `ARCAVAULT`. Um pendrive qualquer rotulado `ARCA-...`, que o `arca prepare` não preparou, é um volume de boot, e não é o `ARCABOOT` de ninguém (C-10).
_Evitar_: partição de boot, EFI

**ARCAVAULT**:
A partição NTFS do dispositivo, onde as imagens e os logs ficam. É o que o Clonezilla monta como `/home/partimag`.
_Evitar_: repositório, storage, cofre

**Imagem**:
Uma pasta no `ARCAVAULT` contendo o resultado de um `savedisk`. Nomeada pelo usuário, nunca sobrescrita.
_Evitar_: backup, snapshot, ponto de restauração

**Resíduo**:
Pasta de imagem sem `MD5SUMS` — rastro de um backup interrompido. Não é imagem, e o ARCA nunca escreve por cima de uma.
_Evitar_: imagem corrompida, imagem parcial

**Descrição**:
O que uma pasta do `ARCAVAULT` diz sobre si, num `arca-descricao.txt` dentro dela (L-3). **O ARCA nunca a escreve** — quem escreve é o usuário, num bloco de notas, e não há comando para isso. É a única coisa no dispositivo cuja fonte é essa, e daí vem o resto: ela nunca entra numa receita, então acento é livre onde o nome da imagem não pode ter; ausência do arquivo é ausência de descrição, jamais erro; e nada julga por ela — nem recusa, nem veredito, nem restauração. Um arquivo por pasta, e não um índice, pela mesma razão que L-1 proíbe o catálogo: um índice central afirma coisas sobre pastas que ninguém olhou.

**Não é o veredito nem o desfecho**: os dois são julgamentos que o ARCA colhe do que o Clonezilla escreveu, e esta é a única linha da listagem que uma pessoa escreveu para outra ler. Por isso ela aparece só no `arca list`, e não nas telas de diagnóstico.
_Evitar_: comentário, nota, legenda, rótulo, anotação

### O computador

**Computador**:
Aquilo de onde uma imagem sai e para onde ela volta. Cada imagem, cada sondagem e cada job é de um computador só, e um dispositivo serve a vários. Decidido em 05/12/2026 (WPC-657): até ali o dispositivo só servia ao computador que o preparou, e nada nele dizia de quem era cada coisa.

**Quem ele é vem da placa-mãe, e não do nome nem do Windows.** É o número único dela, que o Clonezilla grava no `Info-dmi.txt` de toda imagem e que o Windows responde igual — medido em 05/12/2026. Reinstalar o Windows ou renomeá-lo não faz dele outro computador, e trocar a placa-mãe faz. Um computador cuja placa não informa número único não pode ser apresentado.

**O nome é o que o usuário deu ao apresentá-lo, e vale naquele dispositivo.** O nome do Windows é só a sugestão. Dois computadores não levam o mesmo nome no mesmo dispositivo.

**Só a restauração fica presa a ele.** Uma imagem só restaura no computador de onde saiu. Listar, conferir e verificar valem para a imagem de qualquer um. A estimativa de espaço do backup também só olha as imagens dele, porque a de outro computador diz quanto ocupou o disco de lá (WPC-672).
_Evitar_: máquina, PC, host, estação

**Apresentar**:
Fazer um dispositivo conhecer um computador: dar-lhe um nome, criar no firmware dele a entrada de boot que falta e guardar a sondagem em nome dele. É o que o `arca sondar` faz, uma vez por computador em cada dispositivo, e os comandos que armam o exigem antes de qualquer confirmação. **Não apaga nada, e é isso que o separa de preparar**: preparar faz um dispositivo, e apresentar o leva a mais um computador.
_Evitar_: adotar, registrar, cadastrar, parear

### A operação

**Receita**:
A string que o Clonezilla executa sozinho no boot desatendido, gravada no `grub.cfg` a cada operação. Um pipe dentro dela invalida a string inteira.
_Evitar_: script, comando, configuração

**Trava**:
Uma das duas conferências que a receita faz antes de rodar a operação, do outro lado do reinício (S-7). A primeira não roda o job cujo selo já está no `arca-fim.txt`; a segunda não roda num computador que não seja o que armou. Recusando, a receita não lê nem grava disco nenhum: mostra uma linha na tela e desliga — mesmo nas operações que, depois do miolo, reiniciam (ADR-0032). A operação que as travas envolvem é o **miolo** da receita ([ADR-0031](docs/adr/0031-a-receita-se-recusa-a-rodar-de-novo-ou-noutro-computador.md)).
_Evitar_: guarda, bloqueio, proteção

**Job**:
Uma operação armada e ainda não colhida. Existe entre o reinício e a leitura do desfecho.
_Evitar_: tarefa, execução, operação pendente

**Operação**:
O que a receita executa, e o que dá nome à pasta do desfecho: **backup**, **restauração**, **verificação**, **sondagem** ou **limpeza**. Cada uma nova nasceu pelo mesmo motivo — toda receita começa truncando o próprio `arca-fim.txt`, e duas operações que dividissem a pasta apagariam o desfecho uma da outra.

**Duas coisas as separam, e são eixos independentes**: nomear um **disco** e nomear uma **imagem**. Backup e restauração nomeiam as duas; a verificação não nomeia disco e nomeia imagem; a limpeza nomeia disco e não nomeia imagem; a sondagem não nomeia nenhuma das duas — e é a única assim. As duas que não nomeiam imagem têm a pasta do desfecho pelo **computador**.
_Evitar_: comando, ação, tarefa

**Sondagem**:
A operação que descobre os discos deste computador: um boot único que roda `lsblk`, grava a saída no `ARCAVAULT` e volta ao Windows (WPC-671). **Cada computador tem a sua, e a de um não substitui a de outro**: é ela que **apresenta** o computador ao dispositivo (WPC-657). Mora em `ARCA-LOGS\sondagem-<número da placa>\`, ao lado do `computador.txt` com o nome que o usuário deu a ele, e a pasta é achada pelo número, nunca pelo nome (WPC-663). A sondagem de `ARCA-LOGS\sondagem\`, de antes disso, não tem dono e é ignorada. **Ela não chama programa nenhum do Clonezilla** — nem `ocs-sr`, nem `ocs-chkimg` — e nada escreve fora do `ARCAVAULT`, o que faz dela a operação mais barata do ARCA e a única cujo pior caso não envolve gravação.

Existe por uma consequência do §4.5: o nome que o Linux dá ao disco vem de um `blkdev.list`, e um dispositivo recém-preparado não tem imagem de onde lê-lo. A sondagem é a **segunda fonte** para aquele arquivo, e ela não depende de imagem nenhuma ([ADR-0019](docs/adr/0019-a-sondagem-e-a-quarta-operacao.md)).
_Evitar_: scan, detecção, descoberta, inventário

**Limpeza**:
A operação do `arca clean`: um boot único em que o `wipefs` tira do disco de origem a **sobra de outro sistema** que a sondagem mostrou, e o `lsblk` sonda de novo, gravando por cima do `blkdev.list` da sondagem do computador. Só tira `zfs_member`, a única sobra medida, e sempre com `--types`: sem ele, o `wipefs --all` apagaria a tabela de partição. É a **segunda operação que grava no disco do computador**, depois da restauração, e a menor: no `CARR`, em 07/12/2026, foram 16 bytes num ponto só. Quem diz se deu certo é a lista de discos nova, e não o que o `wipefs` escreveu — a sobra **saiu**, **não saiu**, ou **não se sabe** (WPC-677, [ADR-0033](docs/adr/0033-a-limpeza-e-a-segunda-operacao-que-grava-no-disco.md)). O comando se chama `clean`, em inglês, por decisão do usuário em 07/12/2026; a operação, como as outras, tem nome em português.
_Evitar_: formatação, wipe, apagar o disco, faxina, reparo

**Oráculo**:
O `blkdev.list` de onde sai o nome que o **Linux** dá ao disco — um par nome-modelo que o Windows não conhece e que o ARCA não inventa. Há **duas fontes**: o de dentro de cada imagem, que descreve o computador de quando o backup foi feito, e o da sondagem, que descreve o de agora. Havendo as duas, a sondagem ganha, e a divergência é dita na tela. **Só valem as fontes deste computador**: o que outro computador deixou no dispositivo descreve os discos dele, e não os daqui (WPC-657).
_Evitar_: mapa de discos, tabela, cache

**Sobra de outro sistema**:
Um sistema de arquivos na linha do **disco inteiro** do oráculo, e não numa partição, como o `zfs_member` que um Linux deixou no disco de um notebook e que sobreviveu à instalação do Windows. Com ela o Clonezilla trata o disco como partição, para pedindo Enter e não salva a tabela de partição, e a imagem sai reprovada (WPC-673). Por isso o `arca backup` recusa um disco de origem com sobra. Desde a WPC-677 o `arca clean` a tira, quando é um `zfs_member` — ver **Limpeza**; outra sobra continua tendo de sair fora do ARCA. Nome decidido pelo usuário em 07/12/2026.
_Evitar_: marca (que é a do boot único), assinatura, resto

**Colher**:
Ler o que há no lugar do desfecho, julgá-lo pelo selo e dizer o que era. Encerra o job — inclusive quando o que se encontra é nada, que é uma resposta. O que não encerra é não ter conseguido ler.

**Qualquer computador colhe o job de outro, e uma parte fica para o dono.** O backup da noite termina desligando, e o dispositivo sai dali para outro computador antes de alguém colher. As outras operações voltam ao Windows desde a WPC-671 ([ADR-0032](docs/adr/0032-a-receita-volta-ao-windows-menos-no-backup.md)). Quem o recebe colhe e diz de quem era o job. Devolver o Windows ao topo da ordem permanente só o computador que armou pode fazer, e ele o faz no próximo comando que rodar (WPC-657).
_Evitar_: verificar, conferir, finalizar

**Armar**:
Gravar a receita no `grub.cfg` e marcar o boot único no firmware. É o ponto sem volta.
_Evitar_: agendar, disparar, configurar

**Desarmar**:
Devolver o `grub.cfg` ao estado inerte e limpar a marca de boot único. Acontece incondicionalmente como primeiro passo de todo comando que arma, e é tudo o que o `arca desarmar` faz. Fora deles, só colher desarma: o `arca resultado`, e a colheita do job de outro computador, que roda antes de todo comando menos o `prepare` (WPC-668).
_Evitar_: cancelar, limpar, resetar

**Boot único**:
O `bootsequence` do `{fwbootmgr}`: a marca que manda o firmware bootar por uma entrada **no próximo reinício, uma vez só**. O firmware a consome ao usá-la. É o único jeito pelo qual o ARCA leva o computador ao dispositivo, e funciona sobre uma entrada que não está na ordem permanente — medido em 22/08/2026.
_Evitar_: BootNext, boot temporário, agendamento de boot

**Ordem permanente**:
O `displayorder` do `{fwbootmgr}`: por onde o computador boota quando ninguém pediu nada. **Ela é a `BootOrder` da NVRAM, e não um espelho dela no disco** — medido em 24/08/2026, quando um religar limpo acrescentou a ela três entradas que só o firmware escreve ([ADR-0020](docs/adr/0020-o-bcdedit-enum-firmware-le-a-nvram.md)). Tem **quatro donos**, e nenhum deles é quem se supunha: o ciclo de boot pelo dispositivo põe a entrada dele na frente ([ADR-0009](docs/adr/0009-a-ordem-permanente-muda-no-ciclo-de-boot.md)); **o firmware acrescenta as classes de dispositivo que enumera no POST** — `UEFI:CD/DVD Drive`, `UEFI:Removable Device`, `UEFI:Network Device` —, e um religar limpo basta; o Windows a espelha do BCD ao subir; e uma **restauração a devolve ao que está dentro da imagem**, porque o BCD mora na partição EFI e ela é restaurada junto ([ADR-0012](docs/adr/0012-a-restauracao-devolve-a-ordem-permanente-de-dentro-da-imagem.md)).

**Nem toda entrada dela diz para onde aponta.** As que o firmware acrescenta trazem só `identificador` e `description` — sem `device` nem `path` —, e o ARCA lia a ausência de alvo como *não leva ao dispositivo*. **Desde 24/08/2026 ele lê como não sei** (C-14, [ADR-0021](docs/adr/0021-uma-entrada-sem-alvo-na-ordem-nao-e-seguranca.md)): o julgamento tem três estados, e `não se sabe` não autoriza afirmação de segurança em nenhuma tela. O discriminante é a falta de `device` — o `{bootmgr}` aponta para `partition=\Device\HarddiskVolume1`, que é alvo concreto, e tratá-lo como opaco faria o aviso disparar sempre. **P-28 fechou no mesmo dia**: posta em **primeiro** na ordem, `UEFI:Removable Device` não levou ao dispositivo — o computador subiu o Windows —, e no POST seguinte o firmware **apagou as três**, da ordem e da enumeração, devolvendo o `bcdedit /enum firmware` byte a byte ao que era antes de elas aparecerem. C-14 não dependia dessa resposta e não mudou com ela.

**O ARCA a toca em dois lugares, e nunca para acrescentar caminho**: ao colher, ele põe o `{bootmgr}` no topo (C-13, [ADR-0013](docs/adr/0013-colher-devolve-o-bootmgr-ao-topo-da-ordem.md)) — sem remover nada; e ao **preparar** e ao **apresentar**, tira dela a entrada de firmware que acabou de criar, porque o `bcdedit /copy` a acrescenta sozinho ([ADR-0017](docs/adr/0017-a-entrada-de-firmware-nasce-de-uma-copia-do-bootmgr.md)). As duas conferem com uma releitura, e nenhuma acrescenta caminho para o dispositivo. Armar e desarmar continuam proibidos de mexer nela (C-5), e releem para provar que não mexeram.

**O "ao colher" inclui o job que outro computador colheu.** Quem colhe noutro computador o job deste não alcança a NVRAM daqui, e o `{bootmgr}` volta ao topo no próximo comando que rodar neste — qualquer um menos o `prepare`, o `arca status` e o `arca list` inclusive (WPC-668). Fora isso, o `arca status` só lê a ordem e avisa.
_Evitar_: BootOrder, ordem de boot, boot padrão

**Estado inerte**:
O `grub.cfg` sem nenhum `menuentry --id arca-backup` e com `set default="live-default"`, e o `{fwbootmgr}` sem `bootsequence`. Um dispositivo inerte boota no menu do Clonezilla e espera alguém. Não é uma cópia guardada: é o que sai de aplicar a regra ao `grub.cfg` que está no dispositivo.

**E não é o estado em que o Clonezilla o entrega.** O pacote traz `set default="0"`, que aponta por **posição** — e a posição muda quando o bloco do ARCA entra antes do `live-default`. Um dispositivo assim está armado no instante em que alguém insere o bloco, sem que ninguém toque no `set default`: é um estado que *parece* inerte. Por isso `arca prepare` desarma o que acaba de instalar ([ADR-0018](docs/adr/0018-o-pacote-e-o-zip-e-o-prepare-desarma-o-que-instala.md)).
_Evitar_: estado limpo, estado original, estado padrão

**`set default`**:
A diretiva do `grub.cfg` que decide em que entrada o computador boota sozinho. É ela que faz o boot ser desatendido — o `menuentry` da receita, sozinho, só põe mais uma linha no menu.
_Evitar_: entrada padrão, boot padrão

**Selo**:
Identificador aleatório gerado ao armar, embutido na receita e devolvido pelo Clonezilla junto do desfecho. É o que liga um desfecho ao job que o produziu — o relógio do Clonezilla não serve para isso.
_Evitar_: id, timestamp, marca de tempo

**Job fantasma**:
Um desfecho encontrado no dispositivo que não pertence ao job pendente. Reconhecível porque o selo não bate.
_Evitar_: job órfão, estado sujo

### O que se colhe

**Desfecho**:
Se a operação terminou ou não: `ARCA_BACKUP=OK`, `ARCA_RESTORE=FALHOU`, `ARCA_PROBE=OK`. Escrito pelo Clonezilla em arquivo, nunca em tela. Desde a WPC-675 a operação também pode sair **recusada**: a trava do computador escreveu `ARCA_COMPUTADOR=OUTRO`, e ela nem começou.
_Evitar_: resultado, status, saída

**Veredito**:
O parecer do `ocs-chkimg` sobre a integridade de uma imagem: aprovada ou reprovada. É independente do desfecho — um backup pode terminar e a imagem ser reprovada.
_Evitar_: verificação, checagem, validação

**Conferência**:
O que `arca verify` faz sem reiniciar: somar cada arquivo listado no `MD5SUMS` e comparar. Responde **"os bytes que estão aqui são os que o Clonezilla gravou?"** — e nunca "esta imagem é restaurável?", que é o que o veredito responde. Um `.zst` intacto byte a byte que carregue dentro de si um NTFS inconsistente **passa na conferência e reprova no veredito**.

Por isso a conferência não escreve no `arca-check.log` e não muda a coluna do `arca list`: as duas palavras nomeiam julgamentos sobre perguntas diferentes, e misturá-las faria a listagem afirmar algo que o `ocs-chkimg` não disse ([ADR-0016](docs/adr/0016-a-verificacao-armada-e-a-terceira-operacao.md)).
_Evitar_: verificação, validação, checksum
