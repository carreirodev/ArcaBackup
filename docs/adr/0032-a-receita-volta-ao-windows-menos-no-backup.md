# A receita volta ao Windows, menos no backup

Decidido e construído em 08/12/2026 (WPC-671). Muda o fim de três das quatro
receitas, muda o texto de C-9 e acrescenta ao
[ADR-0031](0031-a-receita-se-recusa-a-rodar-de-novo-ou-noutro-computador.md)
um ramo que reinicia. C-1 não muda.

## O pedido

Do usuário, em 07/12/2026: *"toda vez que eu rebooto o micro depois de uma
atividade do Clonezilla (sondar, backup, etc...), mesmo sem retirar o SSD, ele
boota no Windows. Será que não seria válido (não sei se é possível), após
terminar o Clonezilla, automaticamente ele rebootar, considerando que esta
sempre voltando pro windows?"*

Toda receita terminava em `poweroff`. Depois de um `arca sondar` a máquina
desligava, e o usuário a ligava só para voltar ao Windows e rodar o
`arca resultado`.

## Por que não bastava trocar `poweroff` por `reboot`, e por que agora basta

O dispositivo continua **armado** depois que o Clonezilla termina, até o
`arca resultado` desarmá-lo. Se o reinício bootasse o dispositivo em vez do
Windows — e isso já aconteceu, em 22/08/2026, sem causa achada (§5.2 do PRD);
o ADR-0009 mediu que a ordem permanente muda sozinha —, a receita rodaria de novo,
e uma restauração apagaria o disco por cima do Windows que acabou de voltar.

O issue propunha a receita **se desarmar antes de reiniciar**: montar o
`ARCABOOT` gravável de dentro do live do Clonezilla e devolver o `grub.cfg` ao
estado inerte. Nada disso foi medido.

Entre o issue e a construção entrou a trava 1 de S-7 (WPC-675), provada em
hardware no WPC-676: um boot pelo dispositivo depois do job vê o selo no
`arca-fim.txt`, não roda nada e desliga. É exatamente o caso que o desarme
dentro da receita existia para cobrir.

## A decisão

Perguntado entre dispensar o desarme e mantê-lo, o usuário **dispensou**. E
entre quatro formas de escolher quem reinicia — todas menos o backup; isso e
uma flag `--reiniciar` no backup; reiniciar tudo e uma flag `--desligar` no
backup; reiniciar sempre —, escolheu **todas menos o backup**.

| Operação | Depois do miolo | Nas recusas de S-7 |
|---|---|---|
| Backup | `poweroff`, como rodou no WPC-676 | `poweroff` |
| Restauração | `reboot` | `poweroff` |
| Verificação | `reboot` | `poweroff` |
| Sondagem | `reboot` | `poweroff` |

O backup fica de fora porque é o da noite, o caso comum que o ADR-0030
descreve: quem o arma vai embora. Que o computador fique desligado depois
dele é a decisão do usuário de 08/12/2026. A receita dele não mudou um byte.

Nas outras três, o ramo em que o miolo rodou passa a ser:

```
if grep -qi <placa> arca-placa.txt;
then <miolo>; echo ARCA_FIM >> arca-fim.txt; sleep 20; reboot; exit;
else ...
```

- **Só o ramo do miolo reinicia.** As duas recusas continuam no
  `sleep 20; poweroff` do fim. Uma recusa que reiniciasse, num firmware que
  insiste no dispositivo, viraria um ciclo: boot, "já rodou", reinício, boot.
- **O `exit` depois do `reboot`**, porque o `reboot`, como o `poweroff`, pede o
  reinício e devolve o controle ao bash. Sem ele o shell seguiria para o
  `ARCA_FIM` comum e para o `poweroff`, e um desligamento disputaria o
  reinício. `recursos/ensaio-da-receita.sh` pega isso: rodado em 08/12/2026
  numa cópia sem o `exit`, ele falhou com o `arca-fim.txt` saindo com dois
  `ARCA_FIM` e o `poweroff` chamado.
- **O `ARCA_FIM` e a espera vêm antes do `reboot`**, pelo mesmo motivo de
  sempre: sem `ARCA_FIM` o desfecho seria lido como truncado (§5.5).
- **Sem variável guardando o comando do fim**, que evitaria repetir o
  `ARCA_FIM` e a espera. O `$` é recusado pelo porteiro de C-2, e com razão: o
  GRUB expande `$` dentro da aspa dupla do `ocs_live_run` antes de o bash vê-lo.
  E `||` cai na recusa do pipe.

A receita continua escrevendo só no `ARCAVAULT`, e só o Windows desarma (C-1).

## O que cabe na linha do kernel

O fecho novo tem 55 caracteres. Com o nome de 40, o mais longo que B-2 aceita,
os cinco parâmetros da verificação ocupam 1450 e os da restauração 1304, contra
1536 de orçamento. O backup, que não mudou, continua o maior: 1510.
`cargo run --example orcamento_da_linha_do_kernel` mede os três.

## O que muda na tela

C-9 dizia, nos quatro comandos que armam, *"AO TERMINAR: remova o SSD antes de
religar"*. Ninguém remove o SSD antes de um reinício que a máquina faz sozinha.
O aviso passou a sair de `armar::montar_o_fim`, que pergunta à receita
(`Operacao::reinicia_ao_terminar`) em vez de repetir a decisão:

- no backup: a máquina desliga sozinha, remova o SSD antes de religar;
- nas outras três: a máquina reinicia sozinha e volta ao Windows; se bootar de
  novo no Clonezilla, a receita vê que o job já rodou, não faz nada e desliga,
  e aí se remove o SSD, religa e reconecta para colher.

Os quatro avisos da ordem permanente do `arca restore` diziam que religar com o
SSD conectado *"RESTAURARIA DE NOVO"*. Isso deixou de ser verdade com a trava 1,
e agora dizem onde o reinício do fim tende a bootar e que, bootando no
dispositivo, ele **não restaura de novo**.

## O que não está medido

O `reboot` de dentro do live do Clonezilla nunca rodou neste projeto. O help do
`ocs-sr` diz que reiniciar é a pós-ação padrão dele, o que diz que o live
reinicia, e não que este `reboot` rodou. O ensaio em bash prova o que cada ramo
chama, e não o que o live faz com a chamada. A primeira execução — sondagem e
restauração voltando ao Windows, e um boot forçado no dispositivo logo depois
mostrando a linha da trava 1 e desligando — fica para a conferência final em
hardware.

## O que fica de fora

- **A receita se desarmar.** Fica registrada como a saída se a trava 1 um dia
  deixar de bastar, com o custo dela: montar o `ARCABOOT` gravável no live, sem
  original medido.
- **Uma flag por comando.** A opção oferecida dizia o custo de ficar sem ela —
  depois de um backup de dia, a máquina ainda se liga na mão —, e o usuário
  preferiu isso a uma opção a mais na linha de comando.
