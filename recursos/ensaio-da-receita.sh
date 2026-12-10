#!/bin/bash
# Roda as receitas do ARCA num bash de verdade, com o Clonezilla substituido
# por comandos falsos que saem com o codigo que se pedir.
#
# Existe porque os testes de `src/receita.rs` provam o que a *string* contem,
# e nao o que o *bash* faz com ela. A receita e um `if/then/else` aninhado
# dentro de um `bash -c '...'` — e o aninhamento e codigo novo, que nenhuma
# execucao real exercitou (P-16 do PRD). A pergunta que so o bash responde e
# se cada desfecho escreve o rastro certo.
#
# Desde a WPC-675 as quatro receitas levam as duas travas de S-7 em volta do
# miolo: a trava 1 nao roda de novo um job cujo selo ja esta no
# `arca-fim.txt`, e a trava 2 nao roda num computador que nao seja o que armou.
# O `dmidecode` falso responde a placa do computador em que a receita "deu
# boot", em minuscula, como o de verdade.
#
# Desde a WPC-677 ha uma quinta, a limpeza: o `wipefs` tira a sobra de outro
# sistema do disco inteiro, e o `lsblk` sonda de novo na pasta da sondagem. O
# `wipefs` falso anota com que argumentos foi chamado e sai com o codigo pedido.
#
# Desde a WPC-671 a restauracao, a verificacao e a sondagem reiniciam depois do
# miolo, com `reboot; exit`, e as recusas continuam desligando. O `reboot` e o
# `poweroff` falsos so anotam que foram chamados: e assim que o ensaio sabe
# como cada receita terminou.
#
# Uso: bash recursos/ensaio-da-receita.sh
# Precisa de bash. No Windows, o Git Bash serve.
#
# Ao mudar a receita em `src/receita.rs`, atualize as strings das receitas abaixo com
# o que `cargo run --example receita_ao_lado_da_que_rodou` imprimir, e rode
# isto de novo.

set -u

BACKUP='mkdir -p /home/partimag/ARCA-LOGS/backup-ARCA-TESTE-02; cd /home/partimag/ARCA-LOGS/backup-ARCA-TESTE-02; if grep -qs a3f1c9e07b2d4856 arca-fim.txt; then echo ARCA: este job ja rodou e nada foi feito agora. Rode arca resultado no Windows.; else echo ARCA_SELO=a3f1c9e07b2d4856 > arca-fim.txt; dmidecode -s system-uuid > arca-placa.txt 2>&1; if grep -qi 3A8E6B41-37C9-4A05-B1F8-5C0E92D7A3B6 arca-placa.txt; then if ocs-sr -q2 -j2 -z9p -i 4096 -gm -sfsck -senc -batch -p true savedisk ARCA-TESTE-02 nvme0n1; then echo ARCA_BACKUP=OK >> /home/partimag/ARCA-LOGS/backup-ARCA-TESTE-02/arca-fim.txt; if ocs-chkimg -b -or /home/partimag ARCA-TESTE-02 > /home/partimag/ARCA-TESTE-02/arca-check.log 2>&1; then echo ARCA_VEREDITO=APROVADA >> /home/partimag/ARCA-TESTE-02/arca-check.log; else echo ARCA_VEREDITO=REPROVADA >> /home/partimag/ARCA-TESTE-02/arca-check.log; fi; else echo ARCA_BACKUP=FALHOU >> /home/partimag/ARCA-LOGS/backup-ARCA-TESTE-02/arca-fim.txt; fi; else echo ARCA_COMPUTADOR=OUTRO >> arca-fim.txt; echo ARCA: este job foi armado noutro computador e nada foi feito neste.; fi; echo ARCA_FIM >> arca-fim.txt; fi; sleep 20; poweroff'

RESTAURACAO='mkdir -p /home/partimag/ARCA-LOGS/restauracao-ARCA-TESTE-02; cd /home/partimag/ARCA-LOGS/restauracao-ARCA-TESTE-02; if grep -qs a3f1c9e07b2d4856 arca-fim.txt; then echo ARCA: este job ja rodou e nada foi feito agora. Rode arca resultado no Windows.; else echo ARCA_SELO=a3f1c9e07b2d4856 > arca-fim.txt; dmidecode -s system-uuid > arca-placa.txt 2>&1; if grep -qi 3A8E6B41-37C9-4A05-B1F8-5C0E92D7A3B6 arca-placa.txt; then if ocs-sr -e1 auto -e2 -batch -j2 -k0 -iefi -p true restoredisk ARCA-TESTE-02 nvme0n1 > /home/partimag/ARCA-LOGS/restauracao-ARCA-TESTE-02/arca-restore.log 2>&1; then echo ARCA_RESTORE=OK >> /home/partimag/ARCA-LOGS/restauracao-ARCA-TESTE-02/arca-fim.txt; else echo ARCA_RESTORE=FALHOU >> /home/partimag/ARCA-LOGS/restauracao-ARCA-TESTE-02/arca-fim.txt; fi; echo ARCA_FIM >> arca-fim.txt; sleep 20; reboot; exit; else echo ARCA_COMPUTADOR=OUTRO >> arca-fim.txt; echo ARCA: este job foi armado noutro computador e nada foi feito neste.; fi; echo ARCA_FIM >> arca-fim.txt; fi; sleep 20; poweroff'

# A terceira, da etapa E11. Ela e a menor, e o que ela tem de proprio e o
# `>>` no `arca-check.log`: a de backup usa `>`, porque a imagem acabou de
# nascer e o log nao existe; aqui ele existe, e e o veredito do backup que a
# criou. Ver `montar_verificacao` em `src/receita.rs`.
VERIFICACAO='mkdir -p /home/partimag/ARCA-LOGS/verificacao-ARCA-TESTE-02; cd /home/partimag/ARCA-LOGS/verificacao-ARCA-TESTE-02; if grep -qs a3f1c9e07b2d4856 arca-fim.txt; then echo ARCA: este job ja rodou e nada foi feito agora. Rode arca resultado no Windows.; else echo ARCA_SELO=a3f1c9e07b2d4856 > arca-fim.txt; dmidecode -s system-uuid > arca-placa.txt 2>&1; if grep -qi 3A8E6B41-37C9-4A05-B1F8-5C0E92D7A3B6 arca-placa.txt; then if ocs-chkimg -b -or /home/partimag ARCA-TESTE-02 >> /home/partimag/ARCA-TESTE-02/arca-check.log 2>&1; then echo ARCA_VEREDITO=APROVADA >> /home/partimag/ARCA-TESTE-02/arca-check.log; echo ARCA_VERIFY=OK >> /home/partimag/ARCA-LOGS/verificacao-ARCA-TESTE-02/arca-fim.txt; else echo ARCA_VEREDITO=REPROVADA >> /home/partimag/ARCA-TESTE-02/arca-check.log; echo ARCA_VERIFY=FALHOU >> /home/partimag/ARCA-LOGS/verificacao-ARCA-TESTE-02/arca-fim.txt; fi; echo ARCA_FIM >> arca-fim.txt; sleep 20; reboot; exit; else echo ARCA_COMPUTADOR=OUTRO >> arca-fim.txt; echo ARCA: este job foi armado noutro computador e nada foi feito neste.; fi; echo ARCA_FIM >> arca-fim.txt; fi; sleep 20; poweroff'

# A quarta, da etapa E12. Ela nao chama programa nenhum do Clonezilla — so o
# `lsblk` —, e e a unica cujo arquivo de saida e lido depois por outro comando
# do ARCA. Ver `montar_sondagem` em `src/receita.rs`.
#
# **Ela nao leva nome de imagem**: a sondagem nao opera sobre imagem nenhuma, e
# a pasta do log dela leva o numero da placa-mae do computador sondado (WPC-663)
# — aqui, o do `WPC` dos duplos (`PLACA_DO_WPC`, em `src/duplos.rs`). Isto e o
# que faz a substituicao `ARCA-TESTE-02` das outras tres nao ter o que trocar
# aqui.
SONDAGEM='mkdir -p /home/partimag/ARCA-LOGS/sondagem-3A8E6B41-37C9-4A05-B1F8-5C0E92D7A3B6; cd /home/partimag/ARCA-LOGS/sondagem-3A8E6B41-37C9-4A05-B1F8-5C0E92D7A3B6; if grep -qs a3f1c9e07b2d4856 arca-fim.txt; then echo ARCA: este job ja rodou e nada foi feito agora. Rode arca resultado no Windows.; else echo ARCA_SELO=a3f1c9e07b2d4856 > arca-fim.txt; dmidecode -s system-uuid > arca-placa.txt 2>&1; if grep -qi 3A8E6B41-37C9-4A05-B1F8-5C0E92D7A3B6 arca-placa.txt; then if lsblk -i -o KNAME,NAME,SIZE,TYPE,FSTYPE,MOUNTPOINT,MODEL > /home/partimag/ARCA-LOGS/sondagem-3A8E6B41-37C9-4A05-B1F8-5C0E92D7A3B6/blkdev.list 2>&1; then echo ARCA_PROBE=OK >> /home/partimag/ARCA-LOGS/sondagem-3A8E6B41-37C9-4A05-B1F8-5C0E92D7A3B6/arca-fim.txt; else echo ARCA_PROBE=FALHOU >> /home/partimag/ARCA-LOGS/sondagem-3A8E6B41-37C9-4A05-B1F8-5C0E92D7A3B6/arca-fim.txt; fi; echo ARCA_FIM >> arca-fim.txt; sleep 20; reboot; exit; else echo ARCA_COMPUTADOR=OUTRO >> arca-fim.txt; echo ARCA: este job foi armado noutro computador e nada foi feito neste.; fi; echo ARCA_FIM >> arca-fim.txt; fi; sleep 20; poweroff'

# A forma que foi PROPOSTA na mesa para a sondagem, e que nao foi escrita.
#
# Ela encadeia com `;` em vez de pôr o `lsblk` dentro de um `if`. Nao esta no
# codigo, e nunca esteve: existe aqui para que o caso "o `lsblk` falhou" mostre,
# num bash de verdade, o que o `;` faz — escrever `OK` sobre um comando que nao
# deu certo. E R-5, e e o passo 3 de `montar_backup` desde a E3. Desde a
# WPC-675 ela vem dentro das mesmas travas que a receita de hoje.
#
# **E ela tem um efeito colateral que a falsificacao da E12 mediu**, e que vale
# saber antes de confiar no teste errado: `o_ensaio_em_bash_ensaia_a_receita_de_hoje`
# confere que a receita de hoje aparece neste script, e esta linha e literalmente
# a receita mutada. Trocar o `if` pelo `;` em `src/receita.rs` **passa** por
# aquele teste, e e pego por outros tres —
# `a_sondagem_poe_o_lsblk_dentro_de_um_if`,
# `as_quatro_receitas_sao_o_miolo_de_antes_dentro_das_duas_travas` e o
# `sd3_...` de `tests/e12_sondar_o_computador.rs`.
SONDAGEM_COM_PONTO_E_VIRGULA='mkdir -p /home/partimag/ARCA-LOGS/sondagem-3A8E6B41-37C9-4A05-B1F8-5C0E92D7A3B6; cd /home/partimag/ARCA-LOGS/sondagem-3A8E6B41-37C9-4A05-B1F8-5C0E92D7A3B6; if grep -qs a3f1c9e07b2d4856 arca-fim.txt; then echo ARCA: este job ja rodou e nada foi feito agora. Rode arca resultado no Windows.; else echo ARCA_SELO=a3f1c9e07b2d4856 > arca-fim.txt; dmidecode -s system-uuid > arca-placa.txt 2>&1; if grep -qi 3A8E6B41-37C9-4A05-B1F8-5C0E92D7A3B6 arca-placa.txt; then lsblk -i -o KNAME,NAME,SIZE,TYPE,FSTYPE,MOUNTPOINT,MODEL > /home/partimag/ARCA-LOGS/sondagem-3A8E6B41-37C9-4A05-B1F8-5C0E92D7A3B6/blkdev.list 2>&1; echo ARCA_PROBE=OK >> /home/partimag/ARCA-LOGS/sondagem-3A8E6B41-37C9-4A05-B1F8-5C0E92D7A3B6/arca-fim.txt; echo ARCA_FIM >> arca-fim.txt; sleep 20; reboot; exit; else echo ARCA_COMPUTADOR=OUTRO >> arca-fim.txt; echo ARCA: este job foi armado noutro computador e nada foi feito neste.; fi; echo ARCA_FIM >> arca-fim.txt; fi; sleep 20; poweroff'

# A quinta, da WPC-677. Ela nao leva nome de imagem, como a sondagem, e
# nomeia o disco, como o backup: e nele que o `wipefs` grava. Ver
# `montar_limpeza` em `src/receita.rs`.
LIMPEZA='mkdir -p /home/partimag/ARCA-LOGS/limpeza-3A8E6B41-37C9-4A05-B1F8-5C0E92D7A3B6; cd /home/partimag/ARCA-LOGS/limpeza-3A8E6B41-37C9-4A05-B1F8-5C0E92D7A3B6; if grep -qs a3f1c9e07b2d4856 arca-fim.txt; then echo ARCA: este job ja rodou e nada foi feito agora. Rode arca resultado no Windows.; else echo ARCA_SELO=a3f1c9e07b2d4856 > arca-fim.txt; dmidecode -s system-uuid > arca-placa.txt 2>&1; if grep -qi 3A8E6B41-37C9-4A05-B1F8-5C0E92D7A3B6 arca-placa.txt; then if wipefs --all --types zfs_member /dev/nvme0n1 > /home/partimag/ARCA-LOGS/limpeza-3A8E6B41-37C9-4A05-B1F8-5C0E92D7A3B6/arca-wipefs.log 2>&1; then echo ARCA_CLEAN=OK >> /home/partimag/ARCA-LOGS/limpeza-3A8E6B41-37C9-4A05-B1F8-5C0E92D7A3B6/arca-fim.txt; else echo ARCA_CLEAN=FALHOU >> /home/partimag/ARCA-LOGS/limpeza-3A8E6B41-37C9-4A05-B1F8-5C0E92D7A3B6/arca-fim.txt; fi; mkdir -p /home/partimag/ARCA-LOGS/sondagem-3A8E6B41-37C9-4A05-B1F8-5C0E92D7A3B6; lsblk -i -o KNAME,NAME,SIZE,TYPE,FSTYPE,MOUNTPOINT,MODEL > /home/partimag/ARCA-LOGS/sondagem-3A8E6B41-37C9-4A05-B1F8-5C0E92D7A3B6/blkdev.list 2>&1; echo ARCA_FIM >> arca-fim.txt; sleep 20; reboot; exit; else echo ARCA_COMPUTADOR=OUTRO >> arca-fim.txt; echo ARCA: este job foi armado noutro computador e nada foi feito neste.; fi; echo ARCA_FIM >> arca-fim.txt; fi; sleep 20; poweroff'

# As placas dos dois computadores dos duplos (`src/duplos.rs`), em minuscula,
# como o `dmidecode` as escreve. A receita acima foi armada no `WPC`.
NO_WPC=3a8e6b41-37c9-4a05-b1f8-5c0e92d7a3b6
NO_NOTE=6f1d2a90-5b3e-11ec-8d3d-0242ac130003

# Um job novo do mesmo comando: so o selo muda. E o que o ARCA faz ao armar de
# novo, e o que a trava 1 tem de deixar passar.
OUTRO_SELO=7e02b4d1af963c85
com_outro_selo() { echo "${1//a3f1c9e07b2d4856/$OUTRO_SELO}"; }

RAIZ=$(mktemp -d)
trap 'rm -rf "$RAIZ"' EXIT
falhas=0

# Um Clonezilla de mentira que sai com o codigo pedido. O `savedisk` que da
# certo cria a pasta da imagem — que e o que faz o redirecionamento do
# `ocs-chkimg` ter para onde apontar.
preparar() {                      # $1=ocs-sr  $2=ocs-chkimg  $3=lsblk  $4=placa do dmidecode, ou FALHA  $5=wipefs
  rm -rf "$RAIZ/palco" && mkdir -p "$RAIZ/palco/bin"
  local palco="$RAIZ/palco"
  cat > "$palco/bin/ocs-sr" <<FIM
#!/bin/bash
echo "ocs-sr \$*" >> "$palco/chamadas.txt"
[ "$1" = "0" ] && mkdir -p "$palco/home/partimag/ARCA-TESTE-02"
exit $1
FIM
  cat > "$palco/bin/ocs-chkimg" <<FIM
#!/bin/bash
echo "ocs-chkimg \$*" >> "$palco/chamadas.txt"
exit $2
FIM
  # O `lsblk` de mentira escreve na saida padrao quando da certo e no erro
  # padrao quando falha — que e o que um `lsblk` de verdade faz com uma flag
  # que ele nao conhece. O `2>&1` da receita e o que manda a mensagem para
  # dentro do proprio `blkdev.list`, e e assim que a proxima sessao descobre
  # **qual** flag foi recusada em vez de achar um arquivo vazio.
  cat > "$palco/bin/lsblk" <<FIM
#!/bin/bash
echo "lsblk \$*" >> "$palco/chamadas.txt"
if [ "${3:-0}" = "0" ]; then
  echo "KNAME     NAME          SIZE TYPE FSTYPE   MOUNTPOINT     MODEL"
  echo "nvme0n1   nvme0n1     465.8G disk                         KINGSTON SNV3S500G"
  exit 0
fi
echo "lsblk: unknown column: FLAGQUENAOEXISTE" >&2
exit ${3:-0}
FIM
  # O `dmidecode` de mentira responde a placa do computador em que a receita
  # "deu boot", ou falha dizendo por que, no erro padrao.
  cat > "$palco/bin/dmidecode" <<FIM
#!/bin/bash
echo "dmidecode \$*" >> "$palco/chamadas.txt"
if [ "${4:-$NO_WPC}" = "FALHA" ]; then
  echo "/dev/mem: Permission denied" >&2
  exit 1
fi
echo "${4:-$NO_WPC}"
FIM
  # O `wipefs` de mentira escreve o que o de verdade escreveu no `CARR`, em
  # 07/12/2026, e sai com o codigo pedido.
  cat > "$palco/bin/wipefs" <<FIM
#!/bin/bash
echo "wipefs \$*" >> "$palco/chamadas.txt"
if [ "${5:-0}" = "0" ]; then
  echo "/dev/nvme0n1: 16 bytes were erased at offset 0x3b9e604000 (zfs_member): 01 01 00 00 00 00 00 00 00 00 00 01 00 00 00 24"
  exit 0
fi
echo "wipefs: error: /dev/nvme0n1: probing initialization failed: Device or resource busy" >&2
exit ${5:-0}
FIM
  printf '#!/bin/bash\nexit 0\n' > "$palco/bin/sleep"
  printf '#!/bin/bash\necho poweroff >> "%s/chamadas.txt"\nexit 0\n' "$palco" > "$palco/bin/poweroff"
  # Como o de verdade, o `reboot` pede o reinicio e devolve o controle ao
  # bash. E isso que torna o `exit` depois dele necessario (WPC-671).
  printf '#!/bin/bash\necho reboot >> "%s/chamadas.txt"\nexit 0\n' "$palco" > "$palco/bin/reboot"
  chmod +x "$palco"/bin/*
}

# Roda a receita com `/home/partimag` trocado pelo palco, e nada mais trocado.
# A saida padrao vai para `tela.txt`: e o que o Clonezilla mostraria.
executar() {                      # $1=a receita
  local palco="$RAIZ/palco"
  ( export PATH="$palco/bin:$PATH"; bash -c "${1//\/home\/partimag/$palco\/home\/partimag}" ) \
    >> "$palco/tela.txt" 2>&1
}

conferir() {                      # $1=rotulo  $2=arquivo  $3...=linhas esperadas
  local rotulo=$1 relativo=$2 arquivo="$RAIZ/palco/$2"; shift 2
  local esperado; esperado=$(printf '%s\n' "$@")
  local obtido; obtido=$(cat "$arquivo" 2>/dev/null)

  if [ "$obtido" = "$esperado" ]; then
    echo "  ok   $rotulo · $relativo"
  else
    echo "  FALHOU $rotulo · $relativo"
    echo "    esperado: $(echo "$esperado" | tr '\n' '|')"
    echo "    obtido:   $(echo "$obtido" | tr '\n' '|')"
    falhas=$((falhas + 1))
  fi
}

ausente() {                       # $1=rotulo  $2=arquivo
  if [ -e "$RAIZ/palco/$2" ]; then
    echo "  FALHOU $1 · $2 existe, e nao devia"
    falhas=$((falhas + 1))
  else
    echo "  ok   $1 · $2 nao existe, como se quer"
  fi
}

contem() {                        # $1=rotulo  $2=arquivo  $3=trecho esperado
  if grep -qF "$3" "$RAIZ/palco/$2" 2>/dev/null; then
    echo "  ok   $1 · $2"
  else
    echo "  FALHOU $1 · $2 nao contem: $3"
    echo "    obtido:   $(cat "$RAIZ/palco/$2" 2>/dev/null | tr '\n' '|')"
    falhas=$((falhas + 1))
  fi
}

# Quantas vezes o programa foi chamado, contando todas as receitas rodadas
# desde o ultimo `preparar`.
chamou() {                        # $1=rotulo  $2=programa  $3=quantas vezes
  local vezes; vezes=$(grep -c "^$2\b" "$RAIZ/palco/chamadas.txt" 2>/dev/null)
  if [ "${vezes:-0}" = "$3" ]; then
    echo "  ok   $1 · $2 chamado $3 vez(es)"
  else
    echo "  FALHOU $1 · $2 chamado ${vezes:-0} vez(es), e nao $3"
    falhas=$((falhas + 1))
  fi
}

echo "A receita parseia?"
bash -n -c "$BACKUP"      && echo "  ok   backup"
bash -n -c "$RESTAURACAO" && echo "  ok   restauracao"
bash -n -c "$VERIFICACAO" && echo "  ok   verificacao"
bash -n -c "$SONDAGEM"    && echo "  ok   sondagem"
bash -n -c "$LIMPEZA"     && echo "  ok   limpeza"
echo

# Os dois desfechos moram em pastas diferentes de proposito: as duas receitas
# comecam truncando o proprio `arca-fim.txt` com um `>`, e um caminho que so
# dependesse do nome da imagem faria a restauracao apagar o desfecho de um
# backup ainda nao colhido.
FIM_BACKUP=home/partimag/ARCA-LOGS/backup-ARCA-TESTE-02/arca-fim.txt
FIM_RESTAURACAO=home/partimag/ARCA-LOGS/restauracao-ARCA-TESTE-02/arca-fim.txt
FIM_VERIFICACAO=home/partimag/ARCA-LOGS/verificacao-ARCA-TESTE-02/arca-fim.txt
FIM_SONDAGEM=home/partimag/ARCA-LOGS/sondagem-3A8E6B41-37C9-4A05-B1F8-5C0E92D7A3B6/arca-fim.txt
PLACA_RESTAURACAO=home/partimag/ARCA-LOGS/restauracao-ARCA-TESTE-02/arca-placa.txt
BLKDEV=home/partimag/ARCA-LOGS/sondagem-3A8E6B41-37C9-4A05-B1F8-5C0E92D7A3B6/blkdev.list
FIM_LIMPEZA=home/partimag/ARCA-LOGS/limpeza-3A8E6B41-37C9-4A05-B1F8-5C0E92D7A3B6/arca-fim.txt
WIPEFS=home/partimag/ARCA-LOGS/limpeza-3A8E6B41-37C9-4A05-B1F8-5C0E92D7A3B6/arca-wipefs.log
CHECK=home/partimag/ARCA-TESTE-02/arca-check.log

echo "Backup: o savedisk deu certo e a imagem passou"
preparar 0 0 0; executar "$BACKUP"
conferir "desfecho" "$FIM_BACKUP" ARCA_SELO=a3f1c9e07b2d4856 ARCA_BACKUP=OK ARCA_FIM
conferir "veredito" "$CHECK" ARCA_VEREDITO=APROVADA
echo

echo "Backup: o savedisk deu certo e a imagem foi reprovada"
preparar 0 1 0; executar "$BACKUP"
conferir "desfecho" "$FIM_BACKUP" ARCA_SELO=a3f1c9e07b2d4856 ARCA_BACKUP=OK ARCA_FIM
conferir "veredito" "$CHECK" ARCA_VEREDITO=REPROVADA
echo

echo "Backup: o savedisk falhou — nao ha imagem para verificar"
preparar 1 0 0; executar "$BACKUP"
conferir "desfecho" "$FIM_BACKUP" ARCA_SELO=a3f1c9e07b2d4856 ARCA_BACKUP=FALHOU ARCA_FIM
ausente  "verificacao" "$CHECK"
echo

echo "Restauracao: deu certo"
preparar 0 0 0; executar "$RESTAURACAO"
conferir "desfecho" "$FIM_RESTAURACAO" ARCA_SELO=a3f1c9e07b2d4856 ARCA_RESTORE=OK ARCA_FIM
echo

echo "Restauracao: falhou"
preparar 1 0 0; executar "$RESTAURACAO"
conferir "desfecho" "$FIM_RESTAURACAO" ARCA_SELO=a3f1c9e07b2d4856 ARCA_RESTORE=FALHOU ARCA_FIM
echo

echo "Verificacao: o ocs-chkimg aprovou"
preparar 0 0 0; mkdir -p "$RAIZ/palco/home/partimag/ARCA-TESTE-02"; executar "$VERIFICACAO"
conferir "desfecho" "$FIM_VERIFICACAO" ARCA_SELO=a3f1c9e07b2d4856 ARCA_VERIFY=OK ARCA_FIM
conferir "veredito" "$CHECK" ARCA_VEREDITO=APROVADA
echo

echo "Verificacao: o ocs-chkimg reprovou"
preparar 0 1 0; mkdir -p "$RAIZ/palco/home/partimag/ARCA-TESTE-02"; executar "$VERIFICACAO"
conferir "desfecho" "$FIM_VERIFICACAO" ARCA_SELO=a3f1c9e07b2d4856 ARCA_VERIFY=FALHOU ARCA_FIM
conferir "veredito" "$CHECK" ARCA_VEREDITO=REPROVADA
echo

# O que o `>>` compra, e a razao de ele nao ser `>` como no backup: o
# `arca-check.log` ja existe quando a verificacao roda — e o veredito do backup
# que criou a imagem —, e um `>` o destruiria. Com `>>` as duas marcas ficam no
# arquivo, e o leitor do ADR-0003 lê **toda forma de reprovar antes de toda
# forma de aprovar**: uma imagem que ja reprovou continua reprovada.
#
# A segunda verificacao e um job novo, com outro selo: com o mesmo, a trava 1
# a recusaria, que e o caso logo abaixo.
echo "Verificacao: o veredito antigo sobrevive, e a reprovacao vence"
preparar 0 1 0; mkdir -p "$RAIZ/palco/home/partimag/ARCA-TESTE-02"
executar "$VERIFICACAO"                     # reprova, e escreve REPROVADA
# So o `ocs-chkimg` muda: `preparar` apagaria o palco inteiro, e com ele o log
# que este caso existe para ver sobreviver.
printf '#!/bin/bash\nexit 0\n' > "$RAIZ/palco/bin/ocs-chkimg"
executar "$(com_outro_selo "$VERIFICACAO")" # aprova, e ACRESCENTA APROVADA
conferir "as duas marcas no mesmo log" "$CHECK" ARCA_VEREDITO=REPROVADA ARCA_VEREDITO=APROVADA
echo

echo "Sondagem: o lsblk deu certo"
preparar 0 0 0; executar "$SONDAGEM"
conferir "desfecho" "$FIM_SONDAGEM" ARCA_SELO=a3f1c9e07b2d4856 ARCA_PROBE=OK ARCA_FIM
contem   "a lista de discos" "$BLKDEV" "nvme0n1   nvme0n1     465.8G disk"
echo

# **O caso que decidiu a forma da receita**, e ele so se vê num bash de
# verdade. O `lsblk` falha — uma flag que esta versao do util-linux nao conheca
# basta —, e a pergunta e o que cada forma escreve no desfecho.
echo "Sondagem: o lsblk falhou — o if diz FALHOU e o ; diria OK"
preparar 0 0 1; executar "$SONDAGEM"
conferir "desfecho com o if" "$FIM_SONDAGEM" ARCA_SELO=a3f1c9e07b2d4856 ARCA_PROBE=FALHOU ARCA_FIM
# E o erro do `lsblk` fica DENTRO do proprio blkdev.list, por causa do `2>&1`:
# e assim que a proxima sessao descobre qual flag foi recusada, em vez de achar
# um arquivo vazio e nao saber por quê.
contem   "o erro do lsblk ficou no arquivo" "$BLKDEV" "unknown column"
echo

echo "Sondagem: a forma com ; escreveria OK sobre um lsblk que falhou (R-5)"
preparar 0 0 1; executar "$SONDAGEM_COM_PONTO_E_VIRGULA"
conferir "a forma proposta na mesa mente" "$FIM_SONDAGEM" ARCA_SELO=a3f1c9e07b2d4856 ARCA_PROBE=OK ARCA_FIM
echo "  ^ esta e a forma que NAO esta no codigo. O desfecho diz OK, o blkdev.list"
echo "    nao tem lista nenhuma, e o \`arca backup\` seguinte diria POR DETERMINAR."
echo

echo "As quatro receitas nao dividem o mesmo arca-fim.txt"
preparar 0 0 0; executar "$BACKUP"; executar "$RESTAURACAO"; executar "$VERIFICACAO"; executar "$SONDAGEM"
conferir "backup sobreviveu as outras tres" "$FIM_BACKUP" ARCA_SELO=a3f1c9e07b2d4856 ARCA_BACKUP=OK ARCA_FIM
conferir "restauracao tem o seu"            "$FIM_RESTAURACAO" ARCA_SELO=a3f1c9e07b2d4856 ARCA_RESTORE=OK ARCA_FIM
conferir "verificacao tem o seu"            "$FIM_VERIFICACAO" ARCA_SELO=a3f1c9e07b2d4856 ARCA_VERIFY=OK ARCA_FIM
conferir "sondagem tem o seu"               "$FIM_SONDAGEM" ARCA_SELO=a3f1c9e07b2d4856 ARCA_PROBE=OK ARCA_FIM
echo

# SD-4 medido, e nao argumentado. A pasta da sondagem e uma POR COMPUTADOR — ela
# nao tem nome de imagem —, entao a segunda sondagem do mesmo computador escreve
# por cima da primeira. Aqui isso e o comportamento certo: a medicao mais
# recente e a que vale, e uma sondagem velha descrevendo um computador que mudou
# e pior do que nenhuma. A segunda e um job novo, com outro selo.
echo "Sondagem: a segunda substitui a primeira, e o desfecho nao acumula"
preparar 0 0 0; executar "$SONDAGEM"; executar "$(com_outro_selo "$SONDAGEM")"
conferir "um selo so, e nao dois" "$FIM_SONDAGEM" ARCA_SELO=$OUTRO_SELO ARCA_PROBE=OK ARCA_FIM
echo

# ─────────────── as duas travas de S-7, da WPC-675 ───────────────

# O caso 2 do WPC-675: o backup da noite rodou, ninguem colheu, e o WPC deu
# boot pelo dispositivo de novo. A receita nao roda outra vez.
echo "Trava 1: o job ja rodou, e o segundo boot nao faz nada"
preparar 0 0 0; executar "$BACKUP"; executar "$BACKUP"
conferir "o desfecho de verdade continua intacto" "$FIM_BACKUP" ARCA_SELO=a3f1c9e07b2d4856 ARCA_BACKUP=OK ARCA_FIM
chamou   "o savedisk rodou uma vez so" ocs-sr 1
chamou   "e o computador desligou nas duas" poweroff 2
contem   "a tela diz por que" tela.txt "ARCA: este job ja rodou e nada foi feito agora. Rode arca resultado no Windows."
echo

# A trava olha o selo, e nao o `ARCA_FIM`: um job cortado pela energia tambem
# nao roda de novo sozinho, e o `arca resultado` o julga Truncado.
echo "Trava 1: o job cortado no meio tambem nao roda de novo"
preparar 0 0 0
mkdir -p "$RAIZ/palco/home/partimag/ARCA-LOGS/restauracao-ARCA-TESTE-02"
echo ARCA_SELO=a3f1c9e07b2d4856 > "$RAIZ/palco/$FIM_RESTAURACAO"
executar "$RESTAURACAO"
conferir "o desfecho cortado fica como estava" "$FIM_RESTAURACAO" ARCA_SELO=a3f1c9e07b2d4856
chamou   "o restoredisk nao rodou" ocs-sr 0
echo

echo "Trava 1: um job novo do mesmo comando roda"
preparar 0 0 0; executar "$RESTAURACAO"; executar "$(com_outro_selo "$RESTAURACAO")"
conferir "o desfecho e o do job novo" "$FIM_RESTAURACAO" ARCA_SELO=$OUTRO_SELO ARCA_RESTORE=OK ARCA_FIM
chamou   "o restoredisk rodou nas duas" ocs-sr 2
echo

# O caso 1 do WPC-675: restauracao armada no WPC, HD levado ao CARR (aqui, o
# NOTE dos duplos). Sem a trava, o restoredisk gravaria a imagem do WPC por
# cima do disco do notebook.
echo "Trava 2: a restauracao do WPC da boot noutro computador"
preparar 0 0 0 "$NO_NOTE"; executar "$RESTAURACAO"
conferir "o desfecho e a recusa" "$FIM_RESTAURACAO" ARCA_SELO=a3f1c9e07b2d4856 ARCA_COMPUTADOR=OUTRO ARCA_FIM
conferir "e diz onde deu boot" "$PLACA_RESTAURACAO" "$NO_NOTE"
chamou   "o restoredisk nao rodou" ocs-sr 0
chamou   "e o computador desligou" poweroff 1
contem   "a tela diz por que" tela.txt "ARCA: este job foi armado noutro computador e nada foi feito neste."
echo

echo "Trava 2: o job recusado fica gasto, e nao roda depois no WPC"
# O mesmo palco, agora no WPC: so o `dmidecode` muda, porque `preparar`
# apagaria a recusa que este caso existe para ver ficar.
printf '#!/bin/bash\necho %s\n' "$NO_WPC" > "$RAIZ/palco/bin/dmidecode"
executar "$RESTAURACAO"
conferir "a recusa continua la" "$FIM_RESTAURACAO" ARCA_SELO=a3f1c9e07b2d4856 ARCA_COMPUTADOR=OUTRO ARCA_FIM
chamou   "o restoredisk continua sem rodar" ocs-sr 0
echo

echo "Trava 2: vale para as cinco receitas"
preparar 0 0 0 "$NO_NOTE"
executar "$BACKUP"; executar "$RESTAURACAO"; executar "$VERIFICACAO"; executar "$SONDAGEM"; executar "$LIMPEZA"
for fim in "$FIM_BACKUP" "$FIM_RESTAURACAO" "$FIM_VERIFICACAO" "$FIM_SONDAGEM" "$FIM_LIMPEZA"; do
  conferir "recusa" "$fim" ARCA_SELO=a3f1c9e07b2d4856 ARCA_COMPUTADOR=OUTRO ARCA_FIM
done
chamou   "nenhum ocs-sr" ocs-sr 0
chamou   "nenhum ocs-chkimg" ocs-chkimg 0
chamou   "nenhum lsblk" lsblk 0
chamou   "nenhum wipefs" wipefs 0
echo

# Na duvida, nada roda: um `dmidecode` que falha deixa a mensagem dele no
# `arca-placa.txt` e cai na recusa.
echo "Trava 2: o dmidecode falhou, e a receita recusa"
preparar 0 0 0 FALHA; executar "$RESTAURACAO"
conferir "o desfecho e a recusa" "$FIM_RESTAURACAO" ARCA_SELO=a3f1c9e07b2d4856 ARCA_COMPUTADOR=OUTRO ARCA_FIM
contem   "o erro ficou no arquivo" "$PLACA_RESTAURACAO" "Permission denied"
chamou   "o restoredisk nao rodou" ocs-sr 0
echo

# ─────────────── o fim de cada receita, da WPC-671 ───────────────

# Sondagem, verificacao e restauracao voltam ao Windows sozinhas; o backup da
# noite desliga. O `ARCA_FIM` sai uma vez so no ramo que reinicia: sem o
# `exit`, o bash seguiria para o `ARCA_FIM` comum e para o `poweroff`.
echo "Fim: o backup desliga depois de rodar"
preparar 0 0 0; executar "$BACKUP"
chamou   "desligou" poweroff 1
chamou   "e nao reiniciou" reboot 0
echo

echo "Fim: a restauracao reinicia depois de rodar, e nao desliga"
preparar 0 0 0; executar "$RESTAURACAO"
conferir "um ARCA_FIM so" "$FIM_RESTAURACAO" ARCA_SELO=a3f1c9e07b2d4856 ARCA_RESTORE=OK ARCA_FIM
chamou   "reiniciou" reboot 1
chamou   "e nao desligou" poweroff 0
echo

echo "Fim: a restauracao que falhou tambem reinicia"
preparar 1 0 0; executar "$RESTAURACAO"
conferir "um ARCA_FIM so" "$FIM_RESTAURACAO" ARCA_SELO=a3f1c9e07b2d4856 ARCA_RESTORE=FALHOU ARCA_FIM
chamou   "reiniciou" reboot 1
chamou   "e nao desligou" poweroff 0
echo

echo "Fim: a verificacao reinicia depois de rodar"
preparar 0 1 0; mkdir -p "$RAIZ/palco/home/partimag/ARCA-TESTE-02"; executar "$VERIFICACAO"
conferir "um ARCA_FIM so" "$FIM_VERIFICACAO" ARCA_SELO=a3f1c9e07b2d4856 ARCA_VERIFY=FALHOU ARCA_FIM
chamou   "reiniciou" reboot 1
chamou   "e nao desligou" poweroff 0
echo

echo "Fim: a sondagem reinicia depois de rodar"
preparar 0 0 0; executar "$SONDAGEM"
conferir "um ARCA_FIM so" "$FIM_SONDAGEM" ARCA_SELO=a3f1c9e07b2d4856 ARCA_PROBE=OK ARCA_FIM
chamou   "reiniciou" reboot 1
chamou   "e nao desligou" poweroff 0
echo

# O caso que deixou a restauracao reiniciar sem a receita se desarmar: o
# reinicio boota o dispositivo em vez do Windows. A trava 1 recusa, e a
# recusa DESLIGA — reiniciando, um firmware que insiste no HD faria um ciclo.
echo "Fim: o reinicio que boota o dispositivo de novo para na trava 1 e desliga"
preparar 0 0 0; executar "$RESTAURACAO"; executar "$RESTAURACAO"
conferir "o desfecho de verdade continua intacto" "$FIM_RESTAURACAO" ARCA_SELO=a3f1c9e07b2d4856 ARCA_RESTORE=OK ARCA_FIM
chamou   "o restoredisk rodou uma vez so" ocs-sr 1
chamou   "reiniciou uma vez, depois de restaurar" reboot 1
chamou   "e desligou na recusa" poweroff 1
echo

echo "Fim: a recusa por outro computador desliga, e nao reinicia"
preparar 0 0 0 "$NO_NOTE"; executar "$RESTAURACAO"; executar "$VERIFICACAO"; executar "$SONDAGEM"
chamou   "nenhum reinicio" reboot 0
chamou   "desligou nas tres" poweroff 3
echo

# ─────────────── a limpeza, da WPC-677 ───────────────

echo "Limpeza: o wipefs deu certo, e a sondagem nova foi gravada"
preparar 0 0 0 "$NO_WPC" 0; executar "$LIMPEZA"
conferir "desfecho" "$FIM_LIMPEZA" ARCA_SELO=a3f1c9e07b2d4856 ARCA_CLEAN=OK ARCA_FIM
contem   "o wipefs recebeu o --types e o disco" chamadas.txt "wipefs --all --types zfs_member /dev/nvme0n1"
contem   "o que ele apagou ficou registrado" "$WIPEFS" "16 bytes were erased"
contem   "a lista nova esta na pasta da sondagem" "$BLKDEV" "KNAME"
ausente  "a sondagem nao ganhou desfecho" "$FIM_SONDAGEM"
chamou   "reiniciou" reboot 1
chamou   "e nao desligou" poweroff 0
echo

# O `lsblk` vem depois do `fi` do `wipefs`: a pergunta "a sobra esta no
# disco?" tem resposta mesmo quando ele falha.
echo "Limpeza: o wipefs falhou, e o lsblk rodou assim mesmo"
preparar 0 0 0 "$NO_WPC" 1; executar "$LIMPEZA"
conferir "desfecho" "$FIM_LIMPEZA" ARCA_SELO=a3f1c9e07b2d4856 ARCA_CLEAN=FALHOU ARCA_FIM
contem   "o erro do wipefs ficou no log" "$WIPEFS" "Device or resource busy"
chamou   "o lsblk rodou" lsblk 1
chamou   "reiniciou" reboot 1
echo

echo "Limpeza: o reinicio que boota o dispositivo de novo nao apaga de novo"
preparar 0 0 0 "$NO_WPC" 0; executar "$LIMPEZA"; executar "$LIMPEZA"
conferir "o desfecho de verdade continua intacto" "$FIM_LIMPEZA" ARCA_SELO=a3f1c9e07b2d4856 ARCA_CLEAN=OK ARCA_FIM
chamou   "o wipefs rodou uma vez so" wipefs 1
chamou   "e desligou na recusa" poweroff 1
echo

if [ "$falhas" -eq 0 ]; then
  echo "Todos os desfechos deixam o rastro certo."
else
  echo "$falhas conferencia(s) falharam."
fi
exit "$falhas"
