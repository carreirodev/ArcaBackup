# A limpeza é a segunda operação que grava no disco do computador

Decidido e construído em 08/12/2026 (WPC-677). Cria **LP-1 a LP-4**, acrescenta
uma quinta `Operacao` (`limpeza`, marcador `ARCA_CLEAN`) e um décimo comando,
`arca clean`. S-1 não muda; B-10 não é tocado. **A receita, e o `wipefs` dentro
dela, ainda não rodou em hardware** — ver *"O que não está medido"*.

## O contexto: uma recusa que não dizia o que fazer

A WPC-673 (07/12/2026) fez o `arca backup` recusar um disco de origem que traz
uma **sobra de outro sistema** na linha do disco inteiro: no notebook `CARR`, o
`blkdev.list` da sondagem mostrava `zfs_member` em `nvme0n1`, deixado por um
Linux que existiu antes do Windows. Com ela o Clonezilla trata o disco como
partição, para duas vezes pedindo Enter apesar do `-batch`, não salva a tabela
de partição, e a imagem sai reprovada. A recusa nasceu sem receita de cura, e
isso foi dito na época: *"ninguém mediu um jeito que não toque no Windows"*.

Mediu-se no mesmo dia. Em 07/12/2026, à mão, no terminal do Clonezilla 3.3.5-3
do próprio dispositivo, no `CARR`:

```text
sudo wipefs --all --types zfs_member /dev/nvme0n1
```

O `wipefs` apagou **16 bytes num ponto só**, no deslocamento `0x3b9e604000`. A
tabela de partição ficou — a listagem seguinte ainda mostrava as duas `gpt` e o
`PMBR` —, o Windows subiu, um novo `arca sondar` mostrou a linha do disco sem
sobra, e o backup seguinte, `CARR_SEM_MARCA` (33,2 GB), saiu **APROVADA**. O
usuário pediu então que o ARCA fizesse isso sozinho (WPC-677).

## A decisão

**`arca clean` arma um boot único cuja receita roda esse mesmo `wipefs` e volta
ao Windows.** A forma dentro da receita é a de todo miolo do projeto, com o `if`
de R-5:

```text
if wipefs --all --types zfs_member /dev/<disco> > <log>/arca-wipefs.log 2>&1;
then echo ARCA_CLEAN=OK >> <desfecho>; else echo ARCA_CLEAN=FALHOU >> <desfecho>; fi;
mkdir -p <pasta da sondagem>; lsblk <as flags da sondagem> > <pasta da sondagem>/blkdev.list 2>&1
```

dentro das duas travas de S-7, como toda receita.

- **O alvo sai da sondagem deste computador, e de mais nada.** O disco é o do
  Windows, achado pelo modelo exatamente como o `arca backup` o acha, mas com
  **uma fonte só**: o `blkdev.list` da sondagem do computador que arma. Uma
  imagem antiga descreve o disco de quando o backup foi feito, e foi uma imagem
  reprovada por esta sobra que trouxe o caso à tona. Sem sondagem, recusa (LP-2).
- **Três recusas, antes da confirmação e também no `--dry-run`** (LP-2): sem
  lista de discos deste computador; o disco sem sobra (*nada a tirar*); e o disco
  com outra sobra que não `zfs_member`. Nenhuma arma nada.
- **A confirmação é o nome do disco, digitado por extenso** (LP-4): `nvme0n1`,
  que está na tela logo acima, comparação exata, uma tentativa só. É S-2, pelo
  argumento do `arca prepare`, que pede o modelo do disco que vai apagar: o alvo
  por extenso, e custa lê-lo.
- **Nunca `--all` sem `--types`** (LP-1). O `--all` sozinho apaga **toda**
  assinatura que o `wipefs` acha, e as três linhas que sobraram no `CARR`
  depois do comando medido eram exatamente a GPT, a cópia dela no fim do disco e
  o MBR de proteção. Quem faz desta a menor gravação possível é o `--types`, e há
  teste cobrando a string.
- **Só `zfs_member`.** É a única sobra que alguém mediu: outra teria outro
  tamanho, outro lugar e outro vizinho, e nenhuma foi olhada. O `--types` não a
  alcançaria, e o `wipefs` sairia com êxito sem ter apagado nada — por isso a
  recusa vem antes de armar, e a constante (`SOBRA_QUE_SE_TIRA`) é a mesma que a
  receita grava.
- **Quem julga é a sondagem de depois, e nunca o texto do `wipefs`** (LP-3). O
  `--no-act` imprime a mesma frase *"were erased"* do comando de verdade, e o
  código de saída diz que ele rodou, e não o que ficou no disco. A mesma receita
  sonda de novo, com as mesmas flags de `arca sondar`, e o `arca resultado` lê o
  disco na lista nova: **saiu**, **não saiu** ou **não se sabe**. O `desfecho` é
  `ARCA_CLEAN=OK` ou `FALHOU` pelo código de saída (R-5), e os dois sinais
  aparecem, como o desfecho e o veredito do backup (S-5).
- **A sondagem nova substitui a velha.** O `lsblk` grava em
  `ARCA-LOGS\sondagem-<placa>\blkdev.list`, e não na pasta da limpeza: é ali que
  o `arca backup` procura o nome e a sobra do disco, e a limpeza existe para ele
  passar sem um `arca sondar` no meio. A regra é a de SD-4 — a medição nova
  substitui a anterior da mesma pergunta. O `lsblk` vem depois do `fi`, e roda
  com o `wipefs` dando certo ou não.
- **Pasta própria**, `ARCA-LOGS\limpeza-<número da placa>\`, com `arca-fim.txt`,
  `arca-placa.txt` e `arca-wipefs.log`. A operação não nomeia imagem, e o sujeito
  dela é o computador, como na sondagem.

## O que isto faz com as regras que o projeto já tinha

- **S-1 não muda.** O ARCA continua sem abrir disco em acesso raw: quem grava os
  16 bytes é o `wipefs`, dentro do Clonezilla, do outro lado do reinício. Nenhuma
  porta ganhou método, e as assinaturas de `portas/` seguem sem entregar handle,
  caminho bruto ou deslocamento.
- **B-10 não é tocado.** Ele fala de imagens e arquivos do `ARCAVAULT`, e o teste
  `b10_nada_e_apagado` varre `src/` atrás de `remove_file` e afins, não do
  `wipefs`. Uma assinatura de sistema de arquivos no disco do computador não é
  imagem, resíduo, `estado.json` nem log.
- **O ARCA passa a ter uma segunda operação que grava no disco do computador.**
  A primeira é a restauração, e é o ponto que este ADR existe para registrar.
  O que separa as duas é o tamanho do que cada uma pode errar: a restauração
  reescreve o disco inteiro por cima do Windows; a limpeza apaga **16 bytes, num
  ponto só**, e o `--types` a restringe a essa assinatura — a tabela de partição
  e os arquivos ficam onde estão, medido no `CARR`. Por isso a limpeza não herda
  nenhuma das defesas da restauração (R-7 e a medição de setores): não há imagem
  nem disco de destino a provar, e o disco é o que a sondagem acabou de mostrar.

## O fim da receita: reinicia, e o issue dizia que desligava

O texto do issue, de 07/12/2026, dizia que a máquina **desligava** ao terminar.
A regra do [ADR-0032](0032-a-receita-volta-ao-windows-menos-no-backup.md) — todas
as operações menos o backup reiniciam de volta ao Windows — veio **um dia
depois**, e a limpeza entra nela: quem arma uma limpeza está na frente do
computador, como quem sonda, e o que ele quer em seguida é o Windows, para
colher o resultado e fazer o backup que a sobra impedia. O backup é o único que
desliga porque quem o arma vai embora (ADR-0030), e este não é o caso.

Decisão tomada durante a construção, e não pelo texto do issue. Vale tudo o que o
ADR-0032 diz do `reboot; exit`: só o ramo do miolo reinicia, as duas recusas de
S-7 continuam desligando, e `ARCA_FIM` e a espera de 20 s vêm antes do `reboot`.
`Operacao::reinicia_ao_terminar` é quem responde, e o aviso de C-9 sai dela.

## O que a tela diz

Depois do cabeçalho, do desarme (C-1) e de C-6 e C-10, a tela mostra o disco, a
sobra e de quando é a lista, e diz o que acontece:

```text
  Disco ........................... nvme0n1 · <modelo>
  Sobra de outro sistema .......... zfs_member · no disco inteiro
  Lista de discos ................. sondagem de 07/12 20:51

O Clonezilla apaga so a sobra (zfs_member) do disco nvme0n1.
A tabela de particao e os arquivos nao sao tocados.
O computador reinicia e volta ao Windows sozinho. Salve o que estiver aberto.

Digite o nome do disco para confirmar:
```

No `arca resultado`, uma linha `Sobra: saiu`, `Sobra: nao saiu · o disco ainda tem
zfs_member` ou `Sobra: nao se sabe · a lista de discos nova nao mostra o disco`,
só quando a receita chegou ao miolo. O código de saída segue a sobra: uma
limpeza `concluida` com a sobra ainda no disco, ou sem como saber, sai com erro.

A recusa do `arca backup`, o aviso do pré-voo e o `arca resultado` de uma
sondagem com sobra passam a mandar `arca clean` quando a sobra é `zfs_member`, e
continuam mandando tirá-la fora do ARCA para qualquer outra
(`limpeza::como_tirar`). O pré-voo dizia *"restos de outro sistema"*, palavra que
o `GLOSSARY.md` manda evitar, e passou a dizer *"uma sobra de outro sistema"*.

## O que cabe na linha do kernel

`cargo run --example orcamento_da_linha_do_kernel` mede a limpeza: os cinco
parâmetros ocupam 1423 caracteres, a receita sozinha 1295 e a linha armada
1816, contra o teto de 2048 do `COMMAND_LINE_SIZE` e o orçamento de 1536 dos
parâmetros. Sobram 232. Ela não tem nome de imagem, e por isso não tem pior
caso variável.

## O que não está medido

- **O `wipefs` dentro de uma receita nunca rodou em hardware.** O que rodou, à
  mão, foi o comando; a forma com `if`, `ARCA_CLEAN=`, `arca-wipefs.log` e o
  `lsblk` depois é código novo (ADR-0004). `recursos/ensaio-da-receita.sh` prova
  em bash o que cada ramo chama e escreve — o êxito, o `wipefs` que falha com o
  `lsblk` rodando assim mesmo, e o segundo boot que não apaga de novo —, e não o
  que o live do Clonezilla faz com a chamada.
- **A sobra já foi tirada do `CARR` à mão.** Rodar a limpeza de verdade pede
  repor a sobra no disco, e isso ainda não foi combinado com o usuário. O marco
  em hardware fica pendente, junto com o `reboot` do ADR-0032, para a conferência
  final num outro HD.
- **O `reboot` de dentro do live** é o do ADR-0032, e continua sem ter rodado.

## O que fica de fora

- **Outras sobras.** `ext4`, `ntfs`, `LVM2_member` e as demais são recusadas, com
  a mensagem dizendo que o ARCA só sabe tirar `zfs_member`. Acrescentar uma é
  medir antes: o que ela apaga, onde, e o que fica ao lado.
- **Sobra em partição.** O caso é o da linha do disco inteiro; uma assinatura
  dentro de uma partição é o sistema de arquivos dela, e não é sobra.
- **Argumento no comando.** `arca clean` não aceita disco nem sobra, como o
  `arca sondar`: `nvme0n1` é um nome do Linux, e no Windows não há contra o que
  conferi-lo. Os dois saem da sondagem, e a confirmação os mostra.
