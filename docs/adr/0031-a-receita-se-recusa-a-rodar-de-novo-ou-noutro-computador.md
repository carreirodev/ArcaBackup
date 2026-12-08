# A receita se recusa a rodar de novo, ou noutro computador

Decidido em 07/12/2026 (WPC-675), construído em 08/12/2026. Cria S-7, baixa o
limite de B-2 de 48 para 40 caracteres e acrescenta ao
[ADR-0004](0004-a-receita-transcreve-o-que-rodou.md) uma camada de código novo
em volta do que ele chama de transcrição.

## O problema

Depois de qualquer operação, o dispositivo continua **armado** até alguém
rodar um comando do `arca` no Windows. A receita gravada no `grub.cfg` não
conferia nada antes de rodar. Dois casos reais, com os computadores do marco
do WPC-669:

1. **Restauração armada no `WPC`, HD levado ao `CARR`.** Se o `CARR` desse boot
   pelo HD, o `restoredisk` gravaria a imagem do `WPC` por cima do disco do
   notebook. R-9 não protege: é conferida no Windows, antes de armar. E o
   firmware do `CARR` já pôs o HD em segundo lugar da ordem de boot, sozinho.
2. **Backup da noite no `WPC`, sem `arca resultado` de manhã.** Um segundo
   boot pelo HD rodaria o backup de novo por cima da pasta que já existe.

Perguntado entre quatro saídas — as duas travas, só a do computador, só um
aviso na tela, deixar para depois —, o usuário escolheu **as duas travas**.

## A decisão

Toda receita passa a ter a mesma forma: o **miolo**, que é a operação, dentro
de duas travas.

```
mkdir -p <log>; cd <log>;
if grep -qs <selo> arca-fim.txt; then echo <ja rodou>;                trava 1
else echo ARCA_SELO=<selo> > arca-fim.txt;
     dmidecode -s system-uuid > arca-placa.txt 2>&1;
     if grep -qi <placa de quem armou> arca-placa.txt; then <miolo>;  trava 2
     else echo ARCA_COMPUTADOR=OUTRO >> arca-fim.txt; echo <outro>; fi;
     echo ARCA_FIM >> arca-fim.txt;
fi; sleep 20; poweroff
```

- **Trava 1** procura o selo do job no `arca-fim.txt`. Achando, não faz nada,
  mostra uma linha na tela e desliga. Olha o selo, e não o `ARCA_FIM`: um job
  cortado por queda de energia também não roda de novo sozinho.
- **Trava 2** compara o número da placa-mãe que o `dmidecode` lê com o do
  computador que armou, sem diferenciar caixa. Sendo outro, grava
  `ARCA_COMPUTADOR=OUTRO`, mostra uma linha e desliga. Um `dmidecode` que
  falha cai aqui também: na dúvida, nada roda.
- O `if/else` em volta do miolo, e nunca um `poweroff` antecipado: o `poweroff`
  não interrompe o shell, e o `ocs-sr` começaria com a máquina desligando.
- O `arca-placa.txt` fica na pasta do log, e é dele que o `arca resultado`
  tira o nome do computador em que o dispositivo deu boot. Ele carrega o número
  da placa e nunca vai para `recursos/capturas/` sem a troca da decisão de
  07/12/2026.

Do lado do Windows, o desfecho com `ARCA_COMPUTADOR=OUTRO` é julgado como
**recusa**, depois da conferência do `ARCA_FIM` e antes de qualquer `OK` ou
`FALHOU`. O `arca resultado` e o `arca status` dizem
`recusada · o dispositivo deu boot em CARR, e este job foi armado em WPC`, o
job se encerra e fica gasto: para rodar, arma-se de novo.

O número da placa passou a ser obrigatório em todo pedido de receita. Até aqui
só a sondagem o levava, para dar nome à pasta dela (WPC-663); agora o tipo do
`Pedido` impede uma receita sem ele.

## O que custou caber na linha do kernel

Na forma proposta no issue, as travas citavam o caminho inteiro do
`arca-fim.txt` a cada vez. Com o nome de imagem mais longo que B-2 aceitava
(48), a receita de backup passava de 1271 para **1993** caracteres, contra os
1536 do orçamento (§10.2.3 do PRD). Encurtar as frases da tela não bastava.

Duas mudanças fizeram caber:

1. **O `cd` para a pasta do log**, com as travas citando os arquivos pelo
   nome. O miolo continua com os caminhos inteiros, byte a byte como antes.
   Isso trouxe o backup para 1582.
2. **O limite de B-2 caiu de 48 para 40.** Entre isso e encurtar as frases que
   a receita mostra na tela, o usuário escolheu baixar o limite em 08/12/2026.
   Com 40, os cinco parâmetros do backup ocupam 1510. Os nomes de verdade
   ficam longe: `2026-12-05_Completo` tem 19.

O `cd` deixa o diretório corrente dentro do `ARCAVAULT` enquanto o `ocs-sr`
roda, o que nenhuma receita tinha feito. O repositório não é desmontado no
fim do `ocs-sr` — os desfechos de 22/08 e de 23/08 foram escritos depois
dele —, mas não está medido que nada mais muda.

## O que isto muda no ADR-0004

O ADR-0004 separa o que é transcrição do que é código novo. As travas são
**código novo inteiro**: nenhuma receita real fez `cd`, chamou o `dmidecode`,
procurou o selo antes de rodar ou escreveu `ARCA_COMPUTADOR=OUTRO`. O que ele
chama de transcrição continua transcrição, e é por isso que o miolo não mudou
um byte: os testes comparam o miolo de cada receita com o de antes, e não mais
a receita inteira com a captura.

Até o marco em hardware do WPC-676, o que se sabe das travas vem de dois
lugares: dos testes de `src/receita.rs`, que provam o que a string contém, e de
`recursos/ensaio-da-receita.sh`, que prova num bash de verdade o que cada
trava faz — o segundo boot que não roda, o job cortado que não roda, o
computador errado que não roda, e o `dmidecode` que falha e também não roda.
O que nenhum dos dois prova é que o `dmidecode` do Clonezilla responde o mesmo
número que o Windows, e que a linha aparece na tela antes de a máquina
desligar.

**Medido em 08/12/2026, no marco do WPC-676.** O backup do `WPC` rodou: o
`dmidecode` do Clonezilla respondeu o número que o Windows dele responde, e o
`cd` não atrapalhou o `ocs-sr` nem o `ocs-chkimg` (a imagem saiu aprovada).
Um segundo boot pelo dispositivo, sem colher, mostrou a linha da trava 1 e não
tocou no `arca-fim.txt`. Uma verificação armada no `WPC`, levada a dois outros
computadores — um apresentado ao dispositivo, outro nunca visto por ele —,
mostrou a linha da trava 2 nos dois, sem chamar o `ocs-chkimg`. Nas três
recusas a linha apareceu na tela e ficou lá o bastante para ser fotografada. As telas estão no WPC-676, e o
`arca-fim.txt` de uma das recusas está em `recursos/capturas/`.

## O que fica de fora

Um job armado que **ainda não rodou** — o boot único ignorado do WPC-661 —
continua podendo rodar num boot posterior do **mesmo** computador. Segue no
WPC-662.

Fazer a recusa no próprio GRUB, para o computador errado seguir para o
Windows em vez de desligar, depende de módulos (`smbios`, leitura de NTFS) que
ninguém mediu no GRUB do Clonezilla.
