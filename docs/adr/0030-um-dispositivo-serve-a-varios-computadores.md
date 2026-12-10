# Um dispositivo serve a vários computadores, e o `ARCAVAULT` continua um só

Decidido em 05/12/2026 (WPC-657). Muda C-4 e revê em parte o
[ADR-0017](0017-a-entrada-de-firmware-nasce-de-uma-copia-do-bootmgr.md) e o
[ADR-0019](0019-a-sondagem-e-a-quarta-operacao.md). Completa o
[ADR-0015](0015-a-restauracao-so-restaura-no-disco-de-origem.md).

**Este ADR registrou a decisão antes do código, e o código a cumpre desde
07/12/2026.** O que faltava, listado no fim, foi construído da WPC-663 à
WPC-668, e a lista ficou como estava no dia da decisão.

## O pedido

> *"uma coisa que me incomoda é não poder usar o mesmo HD para dois
> computadores diferentes. [...] Eu gostaria de implementar uma função que após
> eu particionar esse HD externo, poder usar parte dele para o meu computador
> pessoal e parte para o meu computador de trabalho."*

E, no meio da conversa: *"teoricamente, esse app deve servir para qualquer tipo
de computador"*. Vale para qualquer quantidade de computadores.

## O que amarrava o dispositivo a um computador só

O pedido falava em dividir o disco, e nenhuma das três amarras é o
particionamento. Lido no código em 05/12/2026:

1. **A entrada de firmware `ARCA` mora na NVRAM de um computador.** Só o
   `arca prepare` a cria, e ele começa apagando o disco. No segundo computador
   o armar recusa com `SemEntradaDeFirmware` (`armar.rs`), depois da
   confirmação digitada, e a mensagem manda preparar: o que apagaria as imagens
   do primeiro.
2. **A sondagem é uma, numa pasta fixa, e não diz de quem é.** Com modelo de
   disco diferente, o backup recusa dizendo que *"o que há ali foi escrito
   noutra máquina"* (`blkdev.rs`), e o `arca sondar` que resolve isso apaga a
   sondagem do outro. Com o mesmo modelo, a sondagem de um é aceita no outro
   sem aviso.
3. **Nada no dispositivo registra o computador.** Nem a imagem, nem o estado do
   job, nem o desfecho. A restauração reconhece o disco de origem por modelo e
   por número exato de setores (ADR-0015), e dois computadores com SSDs
   idênticos aceitariam a imagem um do outro. A única barreira seria o nome
   digitado.

## A decisão

1. **Um `ARCAVAULT` só, compartilhado.** As imagens de todos os computadores
   ficam lado a lado na raiz dele. *"Sim, um ArcVault só compartilhado, mas
   muito bem identificado qual computador é qual."*
2. **O computador é reconhecido pelo número único da placa-mãe**, e não pelo
   nome nem pelo Windows instalado. Reinstalar o Windows ou renomeá-lo não faz
   dele outro computador. Trocar a placa-mãe faz.
3. **O `arca sondar` apresenta o computador ao dispositivo.** Ele pergunta o
   nome, sugerindo o do Windows, cria a entrada de firmware quando ela falta e
   guarda a sondagem em nome daquele computador, sem tocar na dos outros. É uma
   vez por computador em cada dispositivo.
4. **Quem arma recusa o computador que não foi apresentado, antes de qualquer
   confirmação**, e manda rodar o `arca sondar`.
5. **Uma imagem só restaura no computador de onde saiu, sem contorno.**
   *"Sim, recusa é definitiva."* Listar, conferir e verificar valem para a
   imagem de qualquer computador, porque nenhuma das três nomeia disco.
6. **O `arca list` mostra tudo, agrupado por computador**, com as imagens
   deste em primeiro lugar. O espaço é um só, e quem o usa precisa ver o que o
   ocupa.
7. **Nome de imagem repetido é recusado dizendo de quem é a que existe.**
8. **O job que ficou sem colher é colhido onde o dispositivo for conectado**, e
   a tela diz de qual computador ele era. Devolver o `{bootmgr}` ao topo da
   ordem permanente (C-13) só o computador que armou pode fazer, e ele faz no
   próximo comando que rodar.
9. **Nada antigo é migrado.** *"Não se preocupe com nada antigo, ok? Trate como
   se fosse um novo app."* A sondagem sem dono e as imagens de antes desta
   decisão não ganham tratamento.

## O que se mediu, e o que a medição decidiu

No dispositivo conectado a esta mesa, na imagem
`04-2026-11-28__AllAppsWSL_LessAIAdobe`:

- **O `UUID` do bloco `System Information` do `Info-dmi.txt` é igual ao que o
  `Win32_ComputerSystemProduct` responde**, sem diferenciar caixa, e o arquivo
  tem uma linha `UUID` só. É o Clonezilla quem grava esse arquivo, em toda
  imagem, sem que a receita peça. A identidade do computador chega à imagem
  pelo mesmo caminho do veredito e do desfecho: o ARCA colhe o que outro
  programa escreveu.
- **O número de série do disco não se compara assim.** Para o mesmo NVMe, o
  `Info-smart.txt` traz 16 caracteres, e `MSFT_Disk`, `Win32_DiskDrive` e
  `Get-PhysicalDisk` respondem 40, noutro formato.
- **O `Product Name` desta placa é `System Product Name`.** O hardware não dá
  nome que sirva numa tela, e por isso o nome é perguntado.

## O que foi rejeitado

- **Uma partição de imagens por computador**, que era o pedido. Não resolve
  nenhuma das três amarras: com o disco dividido, o segundo computador
  continuaria sem entrada de firmware e a sondagem continuaria sendo uma. E
  cobra dois preços próprios. Uma metade enche com a outra vazia, e mudar o
  tamanho é preparar de novo. E a receita cita `LABEL=ARCAVAULT` (S-3), que
  C-10 exige ser único: duas partições de imagens obrigariam a mexer nas duas
  regras.
- **O número de série do disco como identidade.** A medição acima: comparar os
  dois lados exigiria uma conversão que ninguém mediu.
- **A placa de rede.** Muda com um adaptador ou um dongle.
- **Um identificador que o ARCA gravasse no `C:`.** Volta numa restauração e
  some numa reinstalação do Windows, e a partir dali as imagens antigas do
  computador seriam de outro. Fica como saída para o computador cuja placa não
  informa número único, **se um aparecer**: até lá o `arca sondar` o recusa, e
  isso acontece na primeira sondagem, antes de existir backup.
- **O nome do Windows como nome obrigatório.** *"Mas, se esse usuário não
  quiser renomear o computador dele?"* O ADR-0027 mandou renomear o `ARCABOOT`
  no Explorer porque o Explorer já fazia isso sem custo. Renomear um computador
  no Windows tem custo fora do ARCA.
- **Um comando próprio para apresentar.** A sondagem já era obrigatória antes
  do primeiro backup num dispositivo recém-preparado, e seria obrigatória logo
  depois do comando novo.
- **Uma pasta de imagens por computador.** Mudaria onde o Clonezilla grava e
  lê, que é a parte da receita transcrita do que rodou (ADR-0004).
- **Recusar o job de outro computador e mandar colher lá.** Toda receita
  termina em `poweroff`. O caso comum é o backup da noite, o computador
  desligado e o dispositivo levado embora de manhã: a recusa mandaria o usuário
  de volta para casa.

## O que muda nas regras escritas

- **C-4 ganha um segundo criador.** O ADR-0017 fechou dizendo que só o
  `arca prepare` cria entrada de firmware. Passa a ser o `prepare` e o
  `sondar`. A criação é a mesma, com o mesmo original medido: a cópia do
  `{bootmgr}`, o identificador achado pela forma e a retirada da ordem
  permanente com releitura. `backup`, `restore`, `verify`, `resultado` e
  `status` continuam sem criar entrada.
- **A pasta da sondagem deixa de ser fixa.** O ADR-0019 dizia que *"a sondagem
  anterior é substituída"*. Continua valendo dentro de um computador, e deixa
  de valer entre computadores.
- **O oráculo só lê as fontes deste computador.** A sondagem e o `blkdev.list`
  de dentro das imagens de outro descrevem os discos de outro.
- **O ARCA passa a escrever um nome no dispositivo, e isso não é o catálogo que
  L-1 proíbe.** L-1 recusa um índice que afirme coisas sobre pastas que ninguém
  olhou. O nome é de um computador, e não de uma pasta: a qual computador cada
  imagem pertence continua sendo lido de dentro da imagem, a cada listagem.
- **O ADR-0015 ganha a metade que lhe faltava.** Ele amarrou a restauração ao
  disco de origem, e a régua era modelo e setores. A régua continua, e ganha a
  pergunta anterior a ela: *é o computador de origem?*

## O que fica como estava

- **B-1 e S-3.** O dispositivo se localiza pelo rótulo, e o destino da receita
  é sempre `LABEL=ARCAVAULT`.
- **C-10.** Um dispositivo conectado por vez.
- **B-10.** O ARCA não apaga nada. Tirar um computador de um dispositivo é
  apagar as pastas dele à mão, como já é com o resíduo.
- **R-7 e R-8**, inteiros.
- **O `arca prepare`** continua fazendo o `ARCABOOT` e o `ARCAVAULT` com o
  disco todo. Preparar por cima apaga as imagens de todos os computadores, e a
  tela de aviso passa a mostrá-las agrupadas.

## O que isto custa no código, e não foi feito aqui

- o `sondar` perguntando o nome, criando a entrada e gravando por computador;
- a recusa do computador não apresentado, no pré-voo de quem arma;
- o computador de origem lido do `Info-dmi.txt`, no `list` e no `restore`;
- o estado do job dizendo de quem é, e a colheita feita noutro computador;
- a ordem permanente devolvida pelo dono no comando seguinte.

A atualização do Clonezilla (WPC-658) vem antes: pôr o pacote novo num
dispositivo é prepará-lo de novo, e feito nessa ordem cada dispositivo é
preparado uma vez só.
