<p align="center">
  <img src="docs/ArcaReadmeTop.png" alt="ARCA Backup" width="100%">
</p>

# ARCA

**Automatizador de Clonezilla para backup e restauração de imagem de disco.**

O ARCA transforma um disco externo qualquer (SSD, HD ou pendrive) num **dispositivo** autocontido — Clonezilla e imagens juntos, no mesmo disco — e dispara operações nele com um comando e uma confirmação digitada. O procedimento manual equivalente são ~20 telas em modo texto, em inglês técnico, das quais errar em duas destrói o disco.

> **O ARCA nunca lê nem escreve disco.** Quem lê e escreve disco é o Clonezilla, do outro lado de um reinício. O ARCA prepara o ambiente, monta a **receita**, arma o **boot único**, e na volta **colhe** o que o Clonezilla deixou escrito em arquivo.

```
   Windows                          │  reinício  │        Clonezilla (Linux)
─────────────────────────────────── │            │ ───────────────────────────────
 arca backup 2026-08-24_Apps        │            │
   ├─ desarma o que houver          │            │
   ├─ pré-voo (espaço, nome, disco) │            │
   ├─ pede confirmação por extenso  │            │
   ├─ grava a receita no grub.cfg   │            │
   ├─ marca o boot único no firmware│            │
   └─ shutdown /r /t 0  ────────────┼───────────▶│  boota no dispositivo
                                    │            │  monta LABEL=ARCAVAULT
                                    │            │  executa a receita sozinho
                                    │            │  escreve arca-fim.txt
                                    │            │  poweroff
 arca resultado  ◀──────────────────┼────────────┘  (você religa o computador)
   ├─ lê o desfecho e confere o selo
   ├─ desarma o dispositivo
   └─ devolve o Windows ao topo da ordem permanente
```

---

## Índice

1. [O que o ARCA é, e o que não é](#1-o-que-o-arca-é-e-o-que-não-é)
2. [Requisitos](#2-requisitos)
3. [Compilação — passo a passo](#3-compilação--passo-a-passo)
4. [Instalação e primeira execução](#4-instalação-e-primeira-execução)
5. [Anatomia de um dispositivo ARCA](#5-anatomia-de-um-dispositivo-arca)
6. [Os comandos, um por um](#6-os-comandos-um-por-um)
   - [`arca prepare`](#61-arca-prepare) — prepara o dispositivo
   - [`arca sondar`](#62-arca-sondar) — apresenta este computador ao dispositivo e descobre os discos dele
   - [`arca backup`](#63-arca-backup) — arma o backup e reinicia
   - [`arca resultado`](#64-arca-resultado) — colhe o desfecho
   - [`arca list`](#65-arca-list) — lista as imagens
   - [`arca verify`](#66-arca-verify) — confere uma imagem
   - [`arca restore`](#67-arca-restore) — restaura, e apaga o disco
   - [`arca status`](#68-arca-status) — diagnóstico
   - [`arca desarmar`](#69-arca-desarmar) — devolve o estado inerte
   - [`arca clean`](#610-arca-clean) — tira do disco a sobra de outro sistema
7. [As flags globais](#7-as-flags-globais)
8. [Workflow completo — do disco virgem ao Windows restaurado](#8-workflow-completo--do-disco-virgem-ao-windows-restaurado)
9. [As receitas, byte a byte](#9-as-receitas-byte-a-byte)
10. [Todos os arquivos que o ARCA lê e escreve](#10-todos-os-arquivos-que-o-arca-lê-e-escreve)
11. [Códigos de saída](#11-códigos-de-saída)
12. [Quando dá errado — diagnóstico e recuperação](#12-quando-dá-errado--diagnóstico-e-recuperação)
13. [As regras que o ARCA nunca quebra](#13-as-regras-que-o-arca-nunca-quebra)
14. [Arquitetura do código](#14-arquitetura-do-código)
15. [Testes, exemplos e medições](#15-testes-exemplos-e-medições)
16. [Documentação do projeto](#16-documentação-do-projeto)
17. [Glossário](#17-glossário)

---

## 1. O que o ARCA é, e o que não é

### É

- Uma ferramenta de **linha de comando** para Windows, escrita em Rust.
- Um **preparador de dispositivos**: `arca prepare` pega um disco externo qualquer, particiona, instala o Clonezilla e cria a entrada de boot.
- Um **disparador de operações desatendidas**: backup, restauração, verificação, sondagem e limpeza — cada uma é um boot único que roda sozinho e, no fim, reinicia de volta ao Windows (a sondagem, a limpeza, a verificação e a restauração) ou desliga o computador (o backup, [ADR-0032](docs/adr/0032-a-receita-volta-ao-windows-menos-no-backup.md)).
- Um **colhedor de desfechos**: na volta, ele lê o arquivo que o Clonezilla deixou, confere o selo, e diz o que aconteceu.

### Não é

| ❌ | Por quê |
|---|---|
| Catálogo ou banco de imagens | Se a informação está na listagem de diretórios do dispositivo, não há o que armazenar |
| Backup incremental ou diferencial | O Clonezilla faz imagem de disco inteiro |
| Agendador | Não há serviço, não há tarefa agendada, não há daemon |
| Retenção automática | O ARCA **nunca apaga nada** (B-10) |
| Interface gráfica | Sem GUI, sem instalador, sem banco |
| Gerenciador de discos de uso geral | `arca prepare` particiona **o dispositivo** e só ele — disco fixo é recusa dura, sem opção de forçar |

### Não suporta

BIOS legada · BitLocker · RAID · Storage Spaces · rede.

**O ARCA é só para discos locais.** NAS, compartilhamento de rede (`\\servidor\...`) e unidade mapeada ficam de fora, inclusive como origem do `--iso` do `arca prepare`. Um caminho de rede que o Windows não encontra sai como `o arquivo ... nao existe`, e isso não é defeito a corrigir.

---

## 2. Requisitos

### Para compilar

| Item | Versão | Observação |
|---|---|---|
| **Rust** | ≥ 1.85 | `edition = "2024"`; o `rust-version` do `Cargo.toml` cobra isso |
| **Toolchain** | `x86_64-pc-windows-msvc` | O manifesto de elevação é embutido pelo linker MSVC (`/MANIFEST:EMBED`) |
| **Visual Studio Build Tools** | qualquer versão com "Desenvolvimento para desktop com C++" | Fornece `link.exe`, que o toolchain MSVC usa |
| **Git** | qualquer | **Opcional.** Sem ele o `--version` diz `sem git` e a compilação segue |

> Este repositório foi compilado e testado com `rustc 1.98.0` / `cargo 1.98.0`.

### Para executar

| Item | Observação |
|---|---|
| **Windows 10/11 x64, UEFI** | O ARCA fala com o firmware pelo `bcdedit` |
| **Privilégio administrativo** | **Todos** os comandos exigem. O manifesto embutido faz o Windows pedir o UAC sozinho |
| Ferramentas do próprio Windows | `bcdedit`, `powershell.exe`, `chkdsk`, `certutil`, `shutdown`, e — só no `prepare` — `C:\Windows\System32\curl.exe` e `C:\Windows\System32\tar.exe` (que é o `bsdtar`) |
| **Um disco externo** | **17,6 GB** no mínimo — 1,6 GB do `ARCABOOT` mais os 16 GB mínimos do `ARCAVAULT`, contados em base 1024. Na prática, grande o bastante para caber as imagens |
| Conexão de rede | Só no primeiro `arca prepare` sem `--iso` de cada versão do Clonezilla, para baixar 488,6 MB no pré-voo, antes do menu de discos — e nem nele, se um `--iso` que passou no SHA256 já guardou o pacote neste PC. Os seguintes usam o pacote guardado, sem rede, enquanto ele estiver lá e bater com o SHA256 |

> **Os caminhos do `curl` e do `tar` são fixos em `C:\Windows\System32\`, e não vêm do `PATH`.** O Git Bash traz homônimos — um `tar` que não entende zip faria o pré-voo do `prepare` recusar um pacote bom, dizendo que faltam nele os quatro caminhos que fazem um dispositivo bootar.

---

## 3. Compilação — passo a passo

### 3.1 — Instalar o Rust

Baixe e execute o `rustup-init.exe` de <https://rustup.rs>. Ele instala `rustc`, `cargo` e o toolchain padrão. No Windows, o padrão já é o `x86_64-pc-windows-msvc` — que é o que este projeto precisa.

Confira:

```powershell
rustc --version
cargo --version
```

Saída esperada (a sua pode ser mais nova):

```
rustc 1.98.0 (88d9e12ae 2026-08-18)
cargo 1.98.0 (797e8a9bc 2026-08-05)
```

Se o `rustup` reclamar de linker ausente, instale os **Build Tools for Visual Studio** com a carga de trabalho *"Desenvolvimento para desktop com C++"*. O toolchain MSVC não traz linker próprio: ele usa o `link.exe` da Microsoft.

### 3.2 — Clonar e compilar

```powershell
git clone https://github.com/carreirodev/ArcaBackup.git
cd ArcaBackup
cargo build --release
```

Resultado:

```
    Finished `release` profile [optimized] target(s) in <alguns minutos na primeira vez>
```

O binário fica em:

```
target\release\arca.exe        # 1.507.328 bytes neste build, com símbolos removidos (strip = true)
```

Para uma compilação de desenvolvimento (mais rápida de compilar, mais lenta de rodar, com símbolos):

```powershell
cargo build                    # → target\debug\arca.exe
```

### 3.3 — O que o `build.rs` faz, e por que você deve se importar

O `build.rs` faz o que nenhum outro lugar do projeto poderia fazer: embute o manifesto, carimba o commit e põe o ícone de `docs/Icon.ico` no `arca.exe`.

#### a) Embute o manifesto `requireAdministrator`

```
recursos/arca.manifest  →  /MANIFEST:EMBED  →  arca.exe
```

Com o manifesto dentro do executável, **é o próprio Windows quem eleva e quem repassa a linha de comando** — o caminho mais curto para o requisito C-7 (*"repassar os argumentos ao relançar com elevação"*), porque não passa por nenhuma serialização do ARCA. Dar duplo clique no `arca.exe` ou chamá-lo de um console não elevado dispara o UAC automaticamente — **qualquer linha de comando**, inclusive `--help`, `--version` e uma linha errada.

Medido em 10/12/2026 (WPC-700), sem disparar o UAC: num PowerShell não elevado, iniciar o `arca.exe` direto pelo `CreateProcess`, a chamada do Windows que não oferece o UAC, falhou com o erro 740, *"A operação solicitada requer elevação"* — com `--version`, com `--help` e com um comando que não existe —, e nenhuma linha nova entrou no `arca.log`. O processo nem começa: o Windows recusa antes, e o registro da invocação, que é a primeira coisa que o ARCA faz, não chega a acontecer. Digitado no console ou aberto com duplo clique, o Windows responde a essa recusa abrindo o UAC; essa parte não foi disparada na medição.

Consequência prática: **o executável de teste herdaria o manifesto**, e o `cargo test` não conseguiria rodá-lo sem disparar UAC. Por isso o `Cargo.toml` traz:

```toml
[[bin]]
name = "arca"
path = "src/main.rs"
test = false
bench = false
```

Não há perda: `src/main.rs` é fino de propósito, e tudo que tem teste mora na `lib`.

#### b) Carimba o commit no `--version`

O `arca.exe` mora em **dois lugares** — o `target\release\` do `C:` e o `arca\arca.exe` dentro do `ARCABOOT` do dispositivo — e eles envelhecem em ritmos diferentes. Até 24/08/2026 os dois respondiam `arca 0.1.0`, e descobrir que o do dispositivo estava três consertos atrás exigiu procurar strings dentro do executável.

O carimbo resolve isso:

```
2.2.0 (9191dc0 2026-12-10)                      ← árvore limpa
2.2.0 (9191dc0 2026-12-10, arvore suja)         ← havia mudanças não commitadas
2.2.0 (9191dc0 2026-12-10, arvore desconhecida) ← o `git status` não respondeu
2.2.0 (sem git)                                 ← sem git no computador, ou fora de um clone
```

A versão vem do `Cargo.toml`, o commit e a data vêm do `git` na hora do build: os do seu binário serão outros.

> **`arvore suja` conta arquivos não rastreados também.** Um fonte novo que ainda não entrou no git muda o que o binário faz tanto quanto um fonte editado. E o carimbo **nunca derruba um build**: um carimbo ausente é informação a menos, e parar a compilação por causa dele seria pior do que o problema que ele resolve.

O `build.rs` declara `rerun-if-changed` sobre `.git/HEAD` e `.git/index` justamente para que um commit que só toca documentação não deixe o carimbo apontando para o commit anterior. E declara também `src`, `Cargo.toml` e `Cargo.lock`, para que uma edição ainda não commitada saia como `arvore suja` mesmo sem nenhum comando git entre a edição e o build. Até 29/09/2026 não saía (WPC-92).

#### c) O runtime do C vai dentro do `arca.exe` (`.cargo/config.toml`)

Isto não é o `build.rs`, mas é do mesmo tipo: muda o executável, e não o código. O `.cargo/config.toml` liga o runtime do C **estaticamente** (`+crt-static`). Sem isso, o `arca.exe` pede `VCRUNTIME140.dll` ao Windows, e um Windows recém-instalado não a tem.

Em 09/12/2026, no `CARR` recém-formatado, o `arca.exe` do `ARCABOOT` não abriu: `A execução de código não pode continuar porque VCRUNTIME140.dll não foi encontrado`. Nos computadores de antes, algum outro programa já tinha instalado a DLL (WPC-680).

> **Uma variável `RUSTFLAGS` no ambiente substitui a lista do `.cargo/config.toml` inteira**, em vez de se somar a ela. Quem compilar com `RUSTFLAGS` precisa repetir `-C target-feature=+crt-static`. Sem a flag, o `tests/o_exe_roda_num_windows_recem_instalado.rs` não compila, e a suíte inteira para nele.

### 3.4 — Rodar a suíte de testes

```powershell
cargo test
```

A saída traz um bloco por executável de teste, cada um fechado por uma linha `test result: ok`: primeiro os testes de unidade da lib (`Running unittests src\lib.rs`), depois um por arquivo de `tests/` e, por último, os da documentação. O que cada arquivo de `tests/` prova está na tabela do [§15](#15-testes-exemplos-e-medições). Quantos testes são, quem diz é a própria saída: o número muda a cada commit, e um número copiado para cá envelhece sozinho.

**Nenhum teste pede UAC.**

Alguns testes de integração falam com o hardware desta mesa (o dispositivo conectado, o `bcdedit` deste computador). Eles **se pulam sozinhos** quando o hardware não está lá, imprimindo o motivo:

```
pulado: nenhum dispositivo ARCA conectado
```

Isso é deliberado: o teste não mente dizendo que passou sobre algo que não olhou, e também não quebra o build de quem não tem o dispositivo na mesa.

Para rodar um arquivo só, ou um teste só:

```powershell
cargo test --test e12_sondar_o_computador # um arquivo de integração
cargo test receita                            # todo teste cujo nome contenha isso
cargo test -- --nocapture                     # mostra o que os testes imprimem
```

### 3.5 — Compilar fora do Windows

Compila. **E não faz nada útil** — mas mantém honesto o que é portátil e o que não é.

```bash
cargo build            # em Linux/macOS: compila, com duplos no lugar dos adaptadores
```

Fora do Windows, `src/main.rs` monta o contexto com os **duplos** de `src/duplos.rs`: `PrivilegiosDeMentira` (sempre elevado), `SistemaDeMentira`, `ParticionadorDeMentira` (responde os três discos desta mesa e apenas registra o que lhe mandaram fazer) e `EntropiaDeMentira` (devolve zeros — e um selo de zeros nunca passa por selo de verdade, porque a saída o diz).

O `build.rs` detecta o alvo e **não** tenta embutir o manifesto fora do `windows-msvc`.

### 3.6 — Verificação de qualidade

```powershell
cargo fmt --all --check                    # formatação
cargo clippy --all-targets -- -D warnings  # lints, também nos testes e nos exemplos
cargo rustdoc --lib -- -D warnings         # os links da documentação
cargo doc --open                           # a documentação interna, que é densa e vale a leitura
```

Os três primeiros são os mesmos do hook de pre-commit e do workflow semanal (ver o [§15](#os-dois-guarda-corpos-e-o-que-cada-um-alcança)).

> Os comentários deste código não descrevem o que ele faz — descrevem **por que ele faz assim, e o que custou descobrir**. `cargo doc` é a melhor porta de entrada para o projeto depois deste README.

### 3.7 — Compilar o `arca.exe` de uma release

O `arca.exe` que vai para uma release do GitHub sai deste comando, e não do `cargo build --release` comum:

```powershell
cargo build --release --config "target.x86_64-pc-windows-msvc.rustflags=['--remap-path-prefix=$($env:USERPROFILE)=~']"
```

**Por quê.** O `rustc` grava no executável o caminho de cada dependência, para as mensagens de erro interno, e esse caminho começa na pasta do usuário do Windows: `C:\Users\<nome>\.cargo\registry\...`. Até 10/12/2026, o `arca.exe` das releases 2.0 a 2.3 levava 40 vezes o nome de usuário de quem compilou, num repositório público. Os quatro foram trocados por executáveis compilados com este comando, cada um do commit da sua tag.

- **O `--remap-path-prefix` troca o começo do caminho por `~`.** O código, a versão e o carimbo do `--version` não mudam.
- **Ele não mora no `.cargo/config.toml`**, porque ali teria de estar escrito o caminho de verdade, com o nome. O `$env:USERPROFILE` o pega na hora, de quem compila.
- **O `--config` se soma à lista do `.cargo/config.toml`**, ao contrário do `RUSTFLAGS`, que a substitui (ver o [§3.3](#33--o-que-o-buildrs-faz-e-por-que-você-deve-se-importar)). O `+crt-static` continua valendo, e foi conferido no executável.
- **O `trim-paths` do Cargo faria o mesmo sozinho**, mas em 10/12/2026 ele só existe no Cargo instável.

Compile de uma árvore limpa, para o carimbo não dizer `arvore suja`. Depois, confira que o nome não ficou no executável. A resposta tem de ser `False`:

```powershell
Select-String -Path target\release\arca.exe -Pattern $env:USERNAME -SimpleMatch -Quiet
```

---

## 4. Instalação e primeira execução

Não há instalador. O `arca.exe` é autocontido — copie-o para onde quiser:

```powershell
copy target\release\arca.exe C:\Ferramentas\arca.exe
```

Para chamá-lo por nome de qualquer diretório, acrescente a pasta ao `PATH` do usuário:

```powershell
[Environment]::SetEnvironmentVariable(
    "Path",
    [Environment]::GetEnvironmentVariable("Path", "User") + ";C:\Ferramentas",
    "User")
```

Abra um **novo** console e confira:

```powershell
arca --version
```

```
arca 2.2.0 (9191dc0 2026-12-10)
```

### A ajuda embutida

```powershell
arca --help                # a lista dos comandos e as flags
arca backup --help         # a ajuda de um comando específico
arca --version             # a versão com o commit de onde este binário veio
```

Os três são respondidos pelo próprio `clap` e saem com código `0`, mas **pedem elevação como qualquer outro comando**: o manifesto vale para o executável inteiro, e o Windows eleva antes de o ARCA saber o que foi digitado (ver o [§3.3](#a-embute-o-manifesto-requireadministrator)). Num console não elevado, o UAC aparece e a ajuda sai na janela que ele abre, que espera Enter para fechar. Num console já elevado, a ajuda sai ali mesmo, sem UAC.

> **`arca --version` é o jeito de saber qual dos dois binários você está olhando.** O `arca.exe` do `target\release\` e o `arca\arca.exe` do `ARCABOOT` envelhecem em ritmos diferentes — um dispositivo preparado hoje carrega o ARCA de hoje, e continua carregando depois de o ARCA mudar.


### O que acontece ao rodar qualquer comando

1. O ARCA **registra a invocação** em `%LOCALAPPDATA%\ARCA\arca.log` — antes de qualquer outra coisa, inclusive antes de o `clap` analisar a linha. `--version` e `--help` curto-circuitam dentro do `clap`, e sem essa anotação não haveria como provar, do lado de fora, que a linha de comando atravessou a elevação intacta.
2. **Analisa a linha de comando.** Uma linha errada recebe a mensagem do `clap` e sai com código `2`, sem chegar ao comando. O UAC já veio antes do passo 1, como para qualquer linha ([§3.3](#a-embute-o-manifesto-requireadministrator)): num console não elevado, a mensagem sai na janela que ele abriu. Analisar antes de garantir a elevação só poupa o UAC num binário sem o manifesto em vigor.
3. **Garante a elevação.** Com o manifesto embutido, o Windows já elevou antes de o processo começar. Sem ele, o ARCA se relança elevado, repassando os argumentos **brutos** — não uma reconstrução a partir do que o `clap` entendeu. (Foi por reconstruí-los que um `--dry-run` virou execução real, uma vez.)
4. **Colhe o job que outro computador deixou sem colher, e devolve a ordem permanente deste computador se ele a deve.** Em todo comando menos o `prepare`. Ver [O job que ficou sem colher noutro computador](#o-job-que-ficou-sem-colher-noutro-computador).
5. **Executa o comando.**
6. **Segura a janela** ao terminar, esperando Enter — porque a janela que o UAC abre não é a mesma de onde o comando foi digitado, e sem a pausa a saída piscaria e sumiria.

> Para chamar o ARCA de dentro de um script, use a flag oculta `--sem-pausa`. Ela é flag de linha de comando, e não variável de ambiente, porque **o processo que o UAC eleva não herda o ambiente de quem o chamou** — quem o cria é o serviço AppInfo. O que atravessa a elevação é a linha de comando.

---

## 5. Anatomia de um dispositivo ARCA

Um **dispositivo** é um disco externo com duas partições rotuladas. É o rótulo — nunca a letra, nunca `sda`, nunca o número de série — que torna a receita reproduzível e os dispositivos intercambiáveis: o `ARCAVAULT` se chama assim em todo dispositivo, e é só ele que a receita cita. O `ARCABOOT` pode levar um nome (C-16, ver [Dar nome a um dispositivo](#dar-nome-a-um-dispositivo)).

```
[dispositivo]  — um disco externo, tabela GPT, duas partições
│
├── ARCABOOT  — FAT32, 1600 MiB, no fim do disco (dados básicos)
│   ├── EFI/boot/bootx64.efi        ← para onde a entrada de firmware aponta
│   ├── live/                       ← kernel, initrd, filesystem.squashfs
│   ├── boot/grub/grub.cfg          ← A RECEITA, reescrita a cada operação
│   └── arca/
│       ├── arca.exe                ← o próprio ARCA (§4.1)
│       ├── estado.json             ← o job: selo, operação, nome, disco, quem armou, momento
│       └── ordem-a-devolver.txt    ← os computadores que devem devolver a ordem permanente
│
└── ARCAVAULT — NTFS, todo o resto (dados básicos)
    ├── ARCA-LOGS/
    │   ├── backup-2026-08-22_Apps/arca-fim.txt
    │   ├── restauracao-2026-08-22_Apps/
    │   │   ├── arca-fim.txt
    │   │   └── arca-restore.log
    │   ├── verificacao-2026-08-22_Apps/arca-fim.txt
    │   └── sondagem-<NÚMERO DA PLACA>/  ← uma por computador apresentado
    │       ├── computador.txt       ← o nome que você deu a ele
    │       ├── arca-fim.txt
    │       └── blkdev.list          ← o oráculo do §4.5, só deste computador
    ├── clonezilla-live-3.3.5-3-amd64.zip   ← cópia do pacote (PR-3)
    ├── 2026-08-21_WindowsCompleto/          ← uma imagem
    │   ├── MD5SUMS                          ← é ele que distingue imagem de resíduo
    │   ├── arca-check.log                   ← o veredito do ocs-chkimg
    │   ├── arca-descricao.txt               ← opcional, e escrito por você (L-3)
    │   ├── blkdev.list, disk, parts, ...
    │   └── nvme0n1p3.ntfs-ptcl-img.zst.aa, ...
    └── 2026-08-22_Apps/
```

### Por que o ARCA mora no dispositivo

A imagem captura o `nvme0n1` — o disco **interno**. O dispositivo é externo, logo **não entra na imagem**.

Consequência: uma restauração substitui o `C:` e devolve, junto, qualquer ARCA que estivesse lá dentro — inclusive versões antigas com defeitos já corrigidos. **O que julga uma restauração não pode morar no disco que a restauração substitui.** Morando no `ARCABOOT`, o `arca.exe` e o `estado.json` sobrevivem a qualquer restauração.

O corolário incômodo: o `%LOCALAPPDATA%\ARCA\arca.log` mora no `C:`, e **a restauração o destrói**. O `arca.log` que estiver lá depois veio de dentro da imagem, e as linhas dele são de outro tempo. O que sobrevive é o `estado.json`.

### Regra única de operação

**Um dispositivo ARCA conectado por vez.** Com dois, todo comando que se localiza por rótulo recusa — e a recusa nomeia as letras dos dois:

```
erro: ha 2 volumes com o rotulo ARCAVAULT conectados (D:, E:), e o ARCA opera
um dispositivo por vez: e pelo rotulo que a receita resolve o destino, e com ele
repetido nao ha o que escolher. Desconecte os demais e rode de novo. Se voce
acabou de preparar um dispositivo, sao os dois — o novo e o de antes
```

*(captura real de 23/08/2026, logo depois de um `arca prepare` bem-sucedido)*

> Desde 08/12/2026 (WPC-670) a recusa sai assim. A tela diz o que houve e o que fazer; o porquê de o ARCA operar um dispositivo por vez é o desta seção, e mora também em `src/erro.rs`:

```
erro: ha 2 dispositivos ARCA conectados (D:, E:). Desconecte os que nao vai usar e rode de novo
```

Quando algum `ARCABOOT` tem nome (C-16), a recusa mostra no lugar das letras os volumes de boot, com letra e rótulo. É por eles que se sabe qual desconectar, porque os dois `ARCAVAULT` são iguais:

```
erro: ha 2 dispositivos ARCA conectados (R: ARCA-CASA, S: ARCABOOT). Desconecte os que nao vai usar e rode de novo
```

*(o texto que `src/erro.rs` monta hoje; ainda sem captura em hardware)*

### Dar nome a um dispositivo

Todo dispositivo sai do `arca prepare` com os mesmos dois rótulos, e dois SSDs iguais aparecem iguais no Explorer. Para distingui-los, renomeie o `ARCABOOT` de cada um no Explorer (botão direito → Renomear) para `ARCA-<texto>`, como `ARCA-CASA` ou `ARCA-ESCRIT`. O rótulo FAT32 tem 11 caracteres, e `ARCA-` ocupa 5: o texto tem até 6 caracteres.

O ARCA reconhece o nome sem diferenciar caixa e o mostra no `arca status`, nas recusas de dois dispositivos e no menu do `arca prepare`. Nada mais muda. A receita cita só o `ARCAVAULT` (S-3), e o GRUB e a entrada de firmware acham o `ARCABOOT` sem olhar o rótulo dele. Veja o [ADR-0027](docs/adr/0027-o-arcaboot-pode-levar-um-nome.md).

- **O `ARCAVAULT` não leva nome.** É por `LABEL=ARCAVAULT` que a receita acha o destino.
- **O `ARCA-` precisa do hífen.** Sem ele, `ARCACASA` não é reconhecido, e o dispositivo aparece sem `ARCABOOT`.
- **Um pendrive rotulado `ARCA-...` conta como um segundo volume de boot.** Com ele conectado ao lado do dispositivo, todo comando recusa e nomeia os dois (C-10).
- **Um `arca prepare` por cima de um dispositivo nomeado o devolve a `ARCABOOT`**, e apaga as imagens como sempre. Antes de apagar, o menu e o plano dizem o nome.

### Os dois estados de um dispositivo

| Estado | O que é | Como se chega |
|---|---|---|
| **Inerte** | O `grub.cfg` sem nenhum `menuentry --id arca-backup` **e** com `set default="live-default"`; o `{fwbootmgr}` sem `bootsequence`. Bootar nele abre o menu do Clonezilla e espera alguém | `arca desarmar`, ou o primeiro passo de todo comando que arma |
| **Armado** | A receita está no `grub.cfg`, o `set default` aponta para ela, e o firmware tem a marca de boot único | Depois da confirmação digitada de `backup`, `restore`, `verify --completo`, `sondar` ou `clean` |

> **O estado inerte não é uma cópia guardada** — é o que sai de aplicar a regra ao `grub.cfg` que está no dispositivo agora. E **não é o estado em que o Clonezilla entrega o pacote**: o zip vem com `set default="0"`, que aponta por **posição**, e a posição muda quando o bloco do ARCA entra antes do `live-default`. Um dispositivo assim está armado no instante em que alguém insere o bloco. Por isso o `arca prepare` desarma o que acabou de instalar.

---

## 6. Os comandos, um por um

Visão geral:

```
arca prepare [--dispositivo <indice>] [--iso <caminho>]
                          # particiona o disco, instala o Clonezilla e o ARCA,
                          #   cria a entrada de boot. Sem --dispositivo, lista
                          #   os discos e pergunta o numero
arca sondar               # arma boot unico que so roda `lsblk` e volta ao Windows
arca clean                # arma boot unico que tira do disco a sobra de outro
                          #   sistema (zfs_member), sonda de novo e volta ao Windows
arca backup <nome>        # monta a receita, arma o boot, reinicia
arca resultado            # le o desfecho do job pendente e desarma o dispositivo
arca list                 # imagens no dispositivo conectado
arca verify <nome> [--completo]
                          # confere os MD5SUMS sem reiniciar; --completo arma
                          #   um boot unico que so roda o ocs-chkimg
arca restore [<nome>]     # lista, confirma e reinicia para restaurar
arca status               # diagnostico: dispositivo, firmware, job pendente
arca desarmar             # devolve o dispositivo ao estado inerte
```

**Cinco deles armam**: `sondar`, `clean`, `backup`, `restore` e `verify --completo`. O `prepare` não arma — ele *desarma* o que instala. O `resultado` também não arma, e escreve: desarma, devolve a ordem permanente e encerra o job ([§6.4](#64-arca-resultado)). E `list`, `status` e `verify` sem `--completo` só leem, com uma exceção que vale para todos menos o `prepare`: antes do que foi pedido, eles colhem o job que outro computador deixou sem colher, e devolvem a ordem permanente que este computador deve ([§6.4](#o-job-que-ficou-sem-colher-noutro-computador)).

| Comando | Reinicia? | Destrói? | Nomeia um disco | Nomeia uma imagem |
|---|---|---|---|---|
| `prepare` | não | **sim, na hora** | sim (`--dispositivo`, ou o menu) | não |
| `sondar` | sim | não | não | não |
| `clean` | sim | **sim, 16 bytes**, no reinício | sim (descoberto) | não |
| `backup` | sim | não | sim (descoberto) | sim |
| `restore` | sim | **sim, no reinício** | sim (descoberto) | sim |
| `verify --completo` | sim | não | não | sim |
| `verify` | não | não | não | sim |
| `list` / `status` / `resultado` / `desarmar` | não | não | não | não |

**Todos exigem privilégio administrativo.**

---

### 6.1 `arca prepare`

Transforma um disco qualquer num dispositivo ARCA: apaga a tabela de partição, cria as duas partições, rotula, instala o Clonezilla, instala o ARCA e cria a entrada de boot no firmware.

> ⚠️ **É a única operação do ARCA que destrói dados sem reiniciar o computador.** E é a única que roda antes de existirem os rótulos pelos quais todas as outras se localizam.

#### Sintaxe

```powershell
arca prepare [--dispositivo <INDICE>] [--iso <CAMINHO>] [--dry-run]
```

| Argumento | Obrigatório | O que é |
|---|---|---|
| `--dispositivo <INDICE>` | não | O índice do disco **no Windows** — o número que o `Get-Disk` mostra. Não aceita letra, rótulo nem `sda`. **Omitido, o comando lista os discos e pergunta o número** |
| `--iso <CAMINHO>` | não | Instala de um arquivo local, sem baixar. O arquivo que passa no SHA256 é copiado para o pacote guardado deste PC, e o próximo preparo sem `--iso` não baixa ([Instalar sem rede](#instalar-sem-rede)). Apesar do nome, o arquivo é o **zip** do Clonezilla |

#### O menu, quando você não passa `--dispositivo`

```powershell
arca prepare
```

```text
  Pacote do Clonezilla ............ ok

Discos deste computador:

  [1]  disco 1   JMicron Generic      447,1 GB · USB · 1 particao (E:)
  [2]  disco 2   KGSSE100 256         238,5 GB · USB · 2 particoes (D:, R:) · ja e um dispositivo ARCA

  Nao podem ser preparados:
       disco 0   KINGSTON SNV3S500G   465,8 GB · NVMe · 1 particao (C:)
                 e o disco do Windows

Qual preparar?
```

**`[1]` e `disco 1` não são o mesmo número.** O primeiro é o que se digita aqui; o segundo é o índice do Windows, que é o que o `--dispositivo` recebe. A tela não explica a diferença: o que se digita é o que está entre colchetes, e escolher um número só mostra o plano, sem apagar nada antes da confirmação digitada. Nesta mesa eles batem por acidente — com o disco 1 desconectado, o `[1]` passa a ser o `disco 2`.

**Os discos que o ARCA não prepara aparecem assim mesmo, sem número e com o motivo.** Omiti-los faria a lista parecer incompleta para quem está vendo o disco na mesa — e o pior caso é a defesa 1: um HD externo que o Windows não soube classificar sumiria da tela, e você concluiria que o ARCA não o enxerga. Escondido, o motivo vira ausência; listado sem número, ele vira uma frase.

#### O menu não deduz nada, e continua não deduzindo

O princípio: *o ARCA destrói dados quando o usuário nomeou o alvo e confirmou por escrito, e **nunca por dedução**.* Um menu é o ARCA **oferecendo**, e oferecer não é deduzir — porque três coisas continuam valendo:

1. **Com um candidato só, ele não auto-seleciona.** Uma lista de um item que se aceita com Enter é o ARCA escolhendo o que apagar, com outro nome. O `1` continua sendo digitado.
2. **Não há padrão.** O Enter vazio não escolhe nada, e nem `0`, nem `s`, nem qualquer coisa que não seja um dos números da lista. Uma tentativa, e não um laço: quem erra repete o comando, que até ali não tocou em disco nenhum.
3. **O número não vira alvo direto.** Ele resolve para um índice e cai no caminho de sempre — o plano inteiro na tela, o `(s/N)`, a releitura do disco e a **confirmação digitada pelo modelo**. O menu troca só a descoberta do número; o portão continua sendo o modelo.

Está registrado no [ADR-0024](docs/adr/0024-o-prepare-oferece-a-lista-e-nao-deduz-o-disco.md).

**E o índice não é identidade.** Medido em 23/08/2026: o dispositivo desta mesa era o disco 1 e virou o disco 2 quando um segundo SSD foi conectado. Por isso a confirmação final pede o **modelo**, que a tela acabou de imprimir — e não o número, digitado na linha ou escolhido na lista.

Se preferir descobrir o índice por fora e passá-lo direto:

```powershell
Get-Disk | Format-Table Number, FriendlyName, Size, BusType, IsSystem, IsBoot
```

Com `--dispositivo` na linha, o menu **não aparece** — é o atalho de quem já sabe o número, e é ele que mantém `arca prepare --dispositivo 1 --dry-run` rodando sem ninguém na frente da tela.

#### As sete defesas, e nenhuma é opcional

| # | Defesa | Recusa quando |
|---|---|---|
| 1 | `MediaType` | O disco é **fixo** — ou de tipo que o Windows **não soube classificar**. "Não sei" recusa junto com "fixo": supor que o desconhecido é externo faria a defesa passar batido justamente onde ela mais importa |
| 2 | `IsSystem` / `IsBoot` | É o disco do sistema ou o disco de boot **deste** boot |
| 3 | `%SystemDrive%` | O disco carrega a letra onde o Windows que está rodando mora. É uma **segunda** pergunta, não a mesma da defesa 2: num computador com dois Windows as duas divergem |
| 4 | Somente-leitura | Não há o que particionar |
| 5 | Tamanho | Menor que 17,6 GB — os 1600 MiB do `ARCABOOT` mais os 16 GiB mínimos do `ARCAVAULT` |
| 6 | `--dry-run` de primeira classe | É a **única forma de ver o plano de partições sem executá-lo** |
| 7 | Releitura | O disco é relido **antes** de escrever — é o mesmo? — e **depois** de escrever — saiu o que se pediu? |

**Disco fixo é recusa dura, sem opção de forçar.** O modo de falha apaga o Windows de alguém, e nenhuma confirmação digitada compra isso.

#### Os passos, e o que fica se você parar em cada um

| # | Passo | Parando aqui, o que fica |
|---|---|---|
| pré-voo | Obter e conferir o pacote: o do `--iso`, que é copiado para o pacote guardado (PR-2), ou o pacote guardado neste PC — reusado ou baixado (PR-7) | nada tocado — um download pela metade fica no `.parcial`, para a próxima vez |
| 0 | Listar os discos e perguntar o número — **só sem `--dispositivo`** | nada tocado |
| 1 | Descrever o disco e julgar as sete defesas | nada tocado |
| 1b | **Ler o firmware** — a ordem permanente e a entrada a reusar, com o firmware ainda coerente (PR-6). Sem conseguir ler, o `prepare` recusa aqui | nada tocado |
| 2 | Imprimir o plano inteiro | nada tocado |
| 3 | Perguntar `(s/N)` e **reler o disco** | nada tocado |
| 4 | Confirmação digitada: o **modelo** do disco | nada tocado |
| 5 | **Particionar e formatar** ← ponto sem volta | disco apagado, duas partições vazias |
| 6 | O pacote já é local: o do `--iso` ou o pacote guardado, obtido no pré-voo. Nenhum download depois do passo 5 (PR-7) | dispositivo vazio, sem Clonezilla |
| 7 | Conferir o SHA256 | idem — e **nada foi extraído** |
| 8 | Extrair | `ARCABOOT` com o Clonezilla e `set default="0"` |
| 9 | Devolver o `grub.cfg` ao estado inerte | dispositivo bootável e inerte |
| 10 | Instalar o `arca.exe` e a cópia do pacote | dispositivo completo, sem entrada de firmware |
| 11 | Reapontar a entrada (ou criá-la) e **tirá-la da ordem permanente** — o `/set device` é a primeira escrita | pronto |

Nenhum desses estados é pior do que o anterior, e todos são reversíveis rodando o comando de novo — ele começa apagando. Do passo 8 em diante o dispositivo **já boota**: um `prepare` interrompido ali deixa um Clonezilla utilizável pelo menu.

O **pré-voo não tem número** porque não é um estado em que se possa parar: ele é a recusa que acontece antes de o comando começar. É ali que o pacote é obtido e julgado inteiro sem tocar em disco nenhum — o arquivo está lá, o SHA256 é o do pacote fixado, e dentro dele estão os quatro caminhos que fazem um dispositivo bootar —, venha ele do `--iso`, do pacote guardado neste PC ou de um download. Nenhum download acontece depois do ponto sem volta (PR-7): um preparo que não consegue o pacote recusa com o disco intacto. O passo 7 continua conferindo a mesma coisa: entre um e outro há uma pessoa lendo o plano e digitando o modelo do disco, que é o mesmo intervalo que o passo 3 cobre relendo o disco.

#### O pacote do Clonezilla

| | |
|---|---|
| Versão | **3.3.5-3** — a última estável em 06/12/2026 (WPC-658). A anterior, 3.3.3-15, é a que rodou os marcos em hardware das etapas E8 a E12, e os dispositivos preparados até 06/12/2026 continuam com ela; o `hostname=cl-<versão>` do `grub.cfg` diz qual um dispositivo tem |
| Arquivo | `clonezilla-live-3.3.5-3-amd64.zip`, 512.345.611 bytes |
| Fontes | Tentadas nesta ordem numa primeira volta; só as que saíram por lentas voltam, numa segunda, e nenhuma vai mais de duas vezes: `https://free.nchc.org.tw/clonezilla-live/oldstable/3.3.5-3/clonezilla-live-3.3.5-3-amd64.zip`, `https://free.nchc.org.tw/clonezilla-live/stable/clonezilla-live-3.3.5-3-amd64.zip` e `https://downloads.sourceforge.net/project/clonezilla/clonezilla_live_stable/3.3.5-3/clonezilla-live-3.3.5-3-amd64.zip`. Enquanto a versão fixada for a corrente, o `oldstable/` responde 404, e a tela mostra `Fonte abandonada ... erro HTTP 404` antes de a segunda fonte começar; quando o Clonezilla publicar a seguinte, é o `stable/` que passa a responder 404. A recusa de nenhuma fonte manda abrir no navegador a do SourceForge, que serve a versão nos dois casos |
| Guardado em | `%LOCALAPPDATA%\ARCA\clonezilla-live-3.3.5-3-amd64.zip`, a mesma pasta do `arca.log`. O download em andamento fica ao lado, com `.parcial` no fim do nome |
| SHA256 | `6383d08d78a903b45573a31f53c95c2ab928ab69f39a5fe18f83d46209a029b5` |

O SHA256 é **constante de código, compilada no binário** — nunca baixada junto do arquivo, o que não verificaria nada: quem pudesse trocar um trocaria o outro. Ele tem três caminhos independentes — o `CHECKSUMS.TXT` do mirror do projeto, o `certutil` sobre o arquivo baixado do SourceForge e a assinatura GPG do `CHECKSUMS.TXT`, conferida com a chave do projeto baixada de `drbl.org` — e o mesmo número nos três. A conferência acontece **antes de extrair**.

**O pacote fica guardado neste PC.** O primeiro `arca prepare` de cada versão o baixa no pré-voo, antes do menu de discos; os seguintes o conferem de novo e não usam a rede. Um `--iso` que passa no SHA256 também o guarda, e aí nem o primeiro baixa ([Instalar sem rede](#instalar-sem-rede)). Uma fonte que não conecta em 30 s, ou que fica 60 s sem entregar nada, é abandonada, e a próxima continua do byte em que ela parou. Um download interrompido fica no `.parcial`, e a próxima execução o retoma. Nenhuma fonte é confiável, e por isso elas são intercambiáveis: quem diz se o que veio é o pacote é o SHA256 ([ADR-0028](docs/adr/0028-nenhum-download-depois-do-ponto-sem-volta.md)).

**Uma fonte lenta perde a vez** (PR-7). Na primeira volta, sai a fonte que, na velocidade dos últimos 20 s, levaria mais de 10 minutos para terminar, com uma linha `Fonte abandonada` que diz só `lenta`. Os números que a julgaram — o que faltaria, ou há quanto tempo nada veio — são os da linha `Baixando Clonezilla` logo acima, e ficam no `arca.log`. Nenhuma sai antes de 20 s, e a seguinte continua do mesmo `.parcial`. Se as que sobraram saíram todas por lentas, elas voltam numa **segunda volta**, da mais rápida medida para a mais lenta e sem julgamento de lentidão: a primeira vai até o fim, e só a parada, a falta de conexão ou um erro a tiram. Nada é recusado por ser lento, e nenhuma fonte vai mais de duas vezes. A regra nasceu em 23/10/2026, de um download a 63,9 KB/s numa conexão de 800 Mb, com o mirror do projeto entregando a mesma versão a 5,1 MB/s desta mesa ([ADR-0029](docs/adr/0029-a-fonte-lenta-perde-a-vez-e-o-iso-fica-guardado.md)).

Enquanto baixa, cada fonte tentada ganha uma linha `Fonte`, com a fonte e, quando continua um `.parcial`, o `retomando`, e, abaixo dela, a linha `Baixando Clonezilla`, reescrita no lugar a cada segundo:

```text
  Fonte ........................... free.nchc.org.tw (oldstable)
  Baixando Clonezilla ............. [████░░░░░░░░░░░░░░░░]  22% · 110,0 de 488,6 MB · 5,0 MB/s · faltam 2 min
```

A velocidade e quanto falta são os mesmos números que julgam a fonte lenta, e a tela nunca diz que falta pouco numa fonte que sai. Antes de haver o que medir, a linha diz `medindo`. Com o `.parcial` parado há 5 s ou mais, diz `0 B/s · parada ha <N> s`.

#### Instalar sem rede

```powershell
arca prepare --dispositivo 1 --iso D:\clonezilla-live-3.3.5-3-amd64.zip
```

O SHA256 é conferido do mesmo jeito; só o `curl` é pulado. É o que salva quando o computador que precisa preparar o dispositivo é justamente o que está sem Windows e sem rede.

**E o arquivo que passa fica guardado neste PC** (PR-2). No pré-voo, ele é copiado para o `.parcial`, conferido de novo e só então renomeado para o pacote guardado, e o próximo `arca prepare` sem `--iso` não baixa. Assim, quem baixou pelo navegador copia o arquivo uma vez por PC, e não a cada preparo. O arquivo do `--iso` fica onde está, e este preparo continua saindo dele: o passo 7, a extração e a cópia de PR-3. A cópia serve ao próximo preparo, e nunca recusa este. Quando ela dá certo, a tela não diz nada: o pacote já aparece como `Pacote do Clonezilla ... ok` e o preparo segue igual. Só a cópia que **não** se fez ganha uma linha, e o `arca.log` guarda o motivo completo ([ADR-0029](docs/adr/0029-a-fonte-lenta-perde-a-vez-e-o-iso-fica-guardado.md)):

| A linha diz | O que houve |
|---|---|
| *(nenhuma linha)* | A cópia foi feita, ou o pacote guardado já batia com o SHA256 e não foi reescrito, ou o guardado não batia e a cópia tomou o lugar dele. O `--dry-run` não copia, e não diz que deixou de copiar |
| `Copia neste PC ... nao deu (<motivo>)` | O `certutil` ou o Windows não deixaram medir o que já está guardado (que fica como está: não ter conseguido medir não é o mesmo que não bater), ou a pasta ou o `.parcial` não aceitaram escrita, faltou espaço para os 488,6 MB, ou há uma pasta com o nome do pacote. Este preparo segue do `--iso`. Nos casos de escrita, o `arca.log` ganha um `AVISO` com o mesmo motivo |
| `Copia neste PC ... nao deu (a copia veio corrompida)` | A cópia não bateu com o SHA256. O `.parcial` é zerado e este preparo segue do `--iso` |

**O `--iso` nomeia o arquivo, e não a pasta onde ele está** — e um caminho relativo vale a partir da pasta de onde o comando foi digitado. Com o pacote na pasta de downloads, o caminho inteiro entre aspas é a forma que não erra:

```powershell
arca prepare --dispositivo 1 --iso "C:\Users\<voce>\Downloads\clonezilla-live-3.3.5-3-amd64.zip"
```

Um caminho que não existe, uma pasta no lugar do arquivo, um pacote de outra versão e um zip sem o `bootx64.efi` são recusados no pré-voo, **antes do passo 5** — o disco fica intacto.

#### Preparar por cima de um dispositivo usado

O dispositivo serve a vários computadores ([ADR-0030](docs/adr/0030-um-dispositivo-serve-a-varios-computadores.md)), e preparar por cima apaga as imagens de **todos**. Por isso o aviso do plano lista as imagens do `ARCAVAULT` daquele disco agrupadas por computador, como o [`arca list`](#65-arca-list) — sem descrição e sem o espaço livre:

```
  Ja e um dispositivo ARCA. Preparar por cima apaga TODAS as imagens dele:

    WPC (este computador):
      2026-08-22_Apps       22/08 · 39,7 GB · aprovada

    NOTE-TRABALHO:
      2026-09-03_Trabalho   03/09 · 20,0 GB · aprovada
```

Se o `ARCAVAULT` não tem letra, ou não se deixa ler, o aviso diz `Nao deu para lista-las` no lugar da lista, com o motivo, e o preparo **segue**: quem prepara por cima de um dispositivo que não se lê é quem mais precisa do preparo. Quem decide continua sendo a confirmação digitada.

#### Ver o plano sem executá-lo

```powershell
arca prepare --dispositivo 1 --dry-run
```

Para **antes** da pergunta, não escreve nada, e não diz que escreveu.

Sem `--dispositivo`, o ensaio ainda passa pelo menu — ele pergunta o número, imprime o plano daquele disco e para ali. É a mesma coisa que `arca restore --dry-run` faz sem nome.

#### Exemplo real — a execução de 23/08/2026, com o pré-voo de PR-7 no lugar do download do passo 6

*Captura preservada em `recursos/capturas/arca-prepare-2026-08-23-marco.txt`, abreviada nos comentários mais longos. **As linhas do pacote não são as da captura**: em 23/08/2026 o download acontecia no passo 6, depois do particionamento. As três primeiras linhas, a do Clonezilla no plano e a do SHA256 conferido no passo 7 são as que o código escreve hoje para um primeiro preparo, baixando da primeira fonte; o caminho é o de um usuário de exemplo. A linha da barra é reescrita no lugar enquanto o download corre, e aparece aqui como fica no fim: em 100%, sem `faltam`, com a velocidade dos últimos 20 s. Os 5,1 MB/s são os do download inteiro que o mirror do projeto entregou desta mesa em 23/10/2026. Nenhum teste compara esta tela inteira.*

```
> arca prepare --dispositivo 1

  Fonte ........................... 3.3.5-3 · free.nchc.org.tw (oldstable)
  Baixando Clonezilla ............. [████████████████████] 100% · 488,6 de 488,6 MB · 5,1 MB/s
  Pacote conferido ................ ok · 6383d08d78a9 · guardado neste PC em C:\Users\Ana Paula\AppData\Local\ARCA\clonezilla-live-3.3.5-3-amd64.zip · nada tocado ainda (PR-7)
  Disco 1 ......................... JMicron Generic · USB · 447,1 GB
  Tipo de midia ................... External hard disk media · nao e disco fixo (PR-5)
  Sistema ......................... IsSystem false · IsBoot false · nao carrega o C:
  Tabela de particao hoje ......... MBR · vai ser reescrita como GPT

O QUE EXISTE NESTE DISCO HOJE, e vai ser APAGADO:
  1  NTFS    445,6 GB  "ARCAVAULT"                E:
  2  FAT32     1,6 GB  "ARCABOOT"                 F:

  ESTE DISCO JA E UM DISPOSITIVO ARCA. Os rotulos acima sao os dele, e o
  que esta no ARCAVAULT sao AS IMAGENS — todas. Preparar por cima apaga
  cada uma, e o ARCA nunca apaga imagem em nenhum outro caminho (B-10).

O QUE VAI FICAR NO LUGAR:
  GPT  1  NTFS   445,6 GB  ARCAVAULT   as imagens moram aqui
       2  FAT32    1,6 GB  ARCABOOT    o Clonezilla e o ARCA moram aqui

E O QUE MAIS VAI ACONTECER:
  Clonezilla 3.3.5-3 · do pacote guardado neste PC, conferido contra o valor
     compilado neste ARCA (PR-1)
  Uma copia do pacote fica no ARCAVAULT, para o dispositivo se reconstruir
     sozinho (PR-3)
  Uma entrada de boot chamada `ARCA` e criada no firmware, apontando para o
     ARCABOOT — e tirada da ordem permanente logo em seguida, para que
     ligar a maquina continue subindo o Windows (C-5)
  O proprio `arca.exe` e instalado no ARCABOOT, porque o que julga uma
     restauracao nao pode morar no disco que ela substitui (§4.1)

  O `grub.cfg` fica INERTE: nada roda sozinho ate um `arca backup` (§4.4)

Podemos continuar? (s/N): s
  Conferido antes de escrever ..... ok · o disco 1 continua sendo `JMicron Generic` de 447,1 GB

Digite o modelo do disco para confirmar: JMicron Generic
  Particionando ................... ok · GPT, 2 particoes de dados basicos ({ebd0a0a2-b9e5-4433-87c0-68b6b72699c7}) · sem a MSR
  Formatando e rotulando .......... ok · ARCAVAULT (NTFS) em E: · ARCABOOT (FAT32) em F:
  Conferido apos escrever ......... ok · relido do disco · nenhuma particao ativa, unidade 4096 (C-3)
  SHA256 conferido ................ ok · 6383d08d78a9 · de C:\Users\Ana Paula\AppData\Local\ARCA\clonezilla-live-3.3.5-3-amd64.zip
  Copia do pacote em ARCAVAULT .... ok · E:\clonezilla-live-3.3.5-3-amd64.zip (PR-3)
  Extraindo ....................... ok · F:\
  Estado inerte ................... ok · o `set default` do pacote era "0", e voltou para `live-default`
  Instalando o ARCA em ARCABOOT ... ok · F:\arca\arca.exe (§4.1)
  Entrada de firmware ............. reusada e reapontada · ARCA · {f4057bd0-…} · partition=F:
  Ordem de boot ................... ok · a entrada ja estava fora da ordem permanente

Dispositivo pronto.

  O `grub.cfg` esta INERTE: bootar neste dispositivo abre o menu do
  Clonezilla e espera alguem (§4.4). Nada roda sozinho ate um `arca backup`.
  A entrada de firmware existe e esta FORA da ordem permanente — ligar a
  maquina continua subindo o Windows, com ou sem este dispositivo conectado.

  O ARCAVAULT esta em D: e o ARCABOOT em E:. As letras mudam de uma
  conexao para outra; os rotulos, nao — e e por rotulo que o ARCA acha o
  dispositivo (B-1, S-3).

  SE VOCE TEM OUTRO DISPOSITIVO ARCA CONECTADO, desconecte um dos dois: o
  ARCA opera um por vez, e com dois `arca backup` e `arca restore` recusam
  por rotulo repetido (C-10).

  ANTES DO PRIMEIRO BACKUP, RODE:  arca sondar

  Ele reinicia o computador, roda no Clonezilla e volta ao Windows — nao
  faz backup nem restauracao. Depois dele, `arca resultado`. Sem isso,
  `arca backup` recusa.
```

> Desde 08/12/2026 (WPC-670) esta tela sai assim, com os mesmos dados: o plano diz só o que vai acontecer, os passos viram uma linha cada, e as regras e os nomes internos saíram da tela e ficam neste README. A linha da barra aparece como fica no fim do download.

```
> arca prepare --dispositivo 1

  Fonte ........................... free.nchc.org.tw (oldstable)
  Baixando Clonezilla ............. [████████████████████] 100% · 488,6 de 488,6 MB · 5,1 MB/s
  Pacote do Clonezilla ............ ok

  Disco 1 ......................... JMicron Generic · USB · 447,1 GB

Este disco vai ser APAGADO. Hoje ele tem:
  1  NTFS    445,6 GB  "ARCAVAULT"                E:
  2  FAT32     1,6 GB  "ARCABOOT"                 F:

  Ja e um dispositivo ARCA. Preparar por cima apaga TODAS as imagens dele.

Depois ele vai ter:
  1  NTFS    445,6 GB  ARCAVAULT   as imagens
  2  FAT32     1,6 GB  ARCABOOT    o Clonezilla 3.3.5-3 e o ARCA

A entrada de boot `ARCA` deste computador passa a apontar para este disco.

Podemos continuar? (s/N): s

Para APAGAR o disco, digite `JMicron Generic`: JMicron Generic
  Particionando ................... ok
  Formatando ...................... ok · ARCAVAULT em E: · ARCABOOT em F:
  Instalando o Clonezilla ......... ok
  Instalando o ARCA ............... ok
  Entrada de boot ................. reusada

Dispositivo pronto.

Proximo passo:  arca sondar
  Reinicia, lista os discos e volta ao Windows. Depois: arca resultado
```

> **A tela manda sondar, e não explica por quê.** O motivo está no [§6.2](#62-arca-sondar) e no ADR-0019: a receita nomeia o disco pelo nome que o **Linux** lhe dá, e o Windows não conhece esse nome. Isso é registro de projeto, e não tem que aparecer para quem acabou de preparar um disco — a tela diz o que fazer e o que vai acontecer.

> **A entrada de firmware é única.** O ARCA mantém **uma** entrada chamada `ARCA`, e não uma por dispositivo: duas seriam duas formas de bootar no Clonezilla, uma delas sem ninguém olhando. Se você voltar a usar outro dispositivo ARCA, o `arca backup` reaponta a entrada para ele ao armar, e **confere** que reapontou.

---

### 6.2 `arca sondar`

**Apresenta este computador ao dispositivo** e descobre **que discos há nele** pelos olhos do Linux: um boot único que roda `lsblk`, grava a saída no `ARCAVAULT`, na pasta deste computador, e volta ao Windows.

#### Sintaxe

```powershell
arca sondar [--dry-run]
```

**Não aceita argumento nenhum**, e a ausência é decisão. Dos outros comandos que armam, três nomeiam uma imagem e o `clean` nomeia um disco; a sondagem pergunta *"que discos há neste computador?"* — uma pergunta sem sujeito a escolher, feita justamente quando o dispositivo ainda não conhece este computador. Um argumento aqui seria um valor que receita nenhuma usa, e a linha de comando o recusa em vez de ignorar em silêncio.

#### Por que ele existe

A receita de backup precisa nomear o disco pelo nome que o **Linux** lhe dá — `nvme0n1`. O Windows não conhece esse nome, e o ARCA **não o inventa**: ele o lê de um `blkdev.list`, o **oráculo**.

Há duas fontes para esse arquivo:

| Fonte | Descreve | Existe quando |
|---|---|---|
| O `blkdev.list` de dentro de cada imagem **deste computador** | o computador de **quando o backup foi feito** | há pelo menos uma imagem deste computador no dispositivo |
| O `blkdev.list` da sondagem **deste computador** | o computador de **agora** | depois de um `arca sondar` neste computador |

Havendo as duas, **a sondagem ganha**, e a divergência é dita na tela — nunca resolvida em silêncio.

**O que outro computador deixou no dispositivo não é fonte.** A sondagem e as imagens de outro computador descrevem os discos de lá, mesmo quando o modelo é o mesmo. A imagem que não diz de qual computador saiu, sem `Info-dmi.txt` legível, também fica de fora: nada prova que ela descreve os discos daqui (WPC-667).

Sem nenhuma das duas — que é exatamente o caso de um dispositivo recém-preparado — `arca backup` **recusa**:

```
  Disco de origem ................. por determinar · KINGSTON SNV3S500G
  Tamanho do disco ................ 465,8 GB
erro: o disco de origem nao foi identificado: o dispositivo nao tem a lista de discos deste computador. Rode: arca sondar
```

A tela só diz o que falta e o que rodar; o porquê é o desta seção.

Até a etapa E11, sair desse buraco custava fazer o primeiro backup pelo menu do Clonezilla — dois reinícios e ~40 minutos, exatamente aquilo que este app existe para não precisar. Hoje custa um `arca sondar`: **1 min 40 s**, sem nenhuma tela.

#### Ele apresenta o computador ao dispositivo

Um dispositivo serve a vários computadores, e cada computador tem a sua sondagem ([ADR-0030](docs/adr/0030-um-dispositivo-serve-a-varios-computadores.md), WPC-663). Quem diz qual computador é este é o **número único da placa-mãe**, o `UUID` que o Windows responde em `Win32_ComputerSystemProduct`, e não o nome: reinstalar ou renomear o Windows não faz dele outro computador.

Antes de reiniciar, a tela pergunta como chamá-lo naquele dispositivo:

```
Como chamar este computador neste dispositivo? [NOTE-TRABALHO]:
```

- **Enter aceita a sugestão.** Na primeira vez, ela é o nome do Windows. Nas seguintes, é o nome já gravado, e digitar outro troca.
- **Um nome que já é de outro computador naquele dispositivo é recusado**, sem diferenciar maiúscula de minúscula, e a pergunta volta.
- Valem letras e dígitos sem acento, espaço, `.`, `_` e `-`, até 32 caracteres. Sem acento porque o console do Windows entrega a digitação na página de código dele.

O nome é gravado só depois do `s` da confirmação, em `ARCA-LOGS\sondagem-<NÚMERO DA PLACA>\computador.txt`. A sondagem vai para essa mesma pasta, e **a dos outros computadores fica como está**. Rodar `arca sondar` de novo num computador substitui só a sondagem dele.

**A sondagem só responde pelo computador dono dela.** No `arca backup` e no `arca restore`, o oráculo lê a sondagem da placa deste computador e nenhuma outra: a do `WPC` descreve os discos do `WPC`, e não dá nome de disco no `NOTE-TRABALHO`, mesmo com o mesmo modelo de disco nos dois.

A sondagem da pasta `ARCA-LOGS\sondagem\`, de antes da WPC-663, não tem dono e é ignorada. Nada antigo é migrado.

#### Ele cria a entrada de boot que falta

A entrada de firmware `ARCA` mora no firmware de **um** computador. Um dispositivo preparado no `WPC` e conectado ao `NOTE-TRABALHO` não tem por onde bootar nele, e o `arca backup` recusaria por isso. O `arca sondar` resolve isso sem apagar nada (WPC-664): ele lê o firmware antes da pergunta e, faltando a entrada, diz na tela

```
  Entrada de boot ................. falta · sera criada
```

Depois do `s`, ele cria a entrada **pelo mesmo código do `arca prepare`**: uma cópia do `{bootmgr}` apontada para o `ARCABOOT` e tirada da ordem permanente, cada passo conferido por releitura ([ADR-0017](docs/adr/0017-a-entrada-de-firmware-nasce-de-uma-copia-do-bootmgr.md)). A tela diz `Entrada criada ... ok` e só então o comando arma e reinicia.

Num computador que **já tem** a entrada, a tela não fala dela: quem cuida da entrada que existe é o armar, como em todo comando que arma — migra a legada `Clonezilla` (C-4) e a reaponta para o dispositivo conectado (C-6). O `--dry-run` diz que criaria, e não cria.

#### É a mais barata das operações

A receita da sondagem **não chama programa nenhum do Clonezilla** — nem `ocs-sr`, nem `ocs-chkimg` — e nada é escrito fora do `ARCAVAULT`. O pior caso é o computador parar num menu, que é chato e não destrói nada. É a única operação de que isso se pode dizer: a limpeza ([§6.10](#610-arca-clean)) também não chama programa do Clonezilla, mas o `wipefs` dela grava no disco.

#### A confirmação é uma tecla

Ao contrário dos outros comandos que armam, a sondagem não pede um nome digitado por extenso: ela pergunta `Reiniciar agora e sondar? (s/N)`, com o padrão no **não**. A razão sobrevive à pergunta *"o que essa confirmação impede?"* — ela impede o **reinício** de quem digitou o comando sem saber que ele reinicia. Não há alvo destrutivo a confirmar.

#### O que ela recusa antes da pergunta

A recusa que vale para todo comando que arma, porque fala do **dispositivo** e não da operação, e uma que é deste comando:

- **C-10** — o `ARCAVAULT` e o `ARCABOOT` estão em **discos físicos diferentes**: dois dispositivos meio prontos na mesa, cada rótulo aparecendo uma vez. O `estado.json` iria para um e o desfecho da sondagem para o outro, e o `arca resultado` procuraria o desfecho no lugar errado.

- **A placa-mãe sem número único.** O Windows responde o `UUID` vazio, fora da forma, ou um enchimento que o fabricante grava igual em muitas placas (só zeros, só `F`, ou `03000200-0400-0500-0006-000700080009`). Sem o número, as sondagens e as imagens deste computador se confundiriam com as de outro, e a recusa é definitiva.

As duas acontecem depois do cabeçalho (e da linha `Receita anterior ... desarmada`, quando havia um job armado), que já contam o que aconteceu, e **antes** da pergunta. Nada é armado. E valem também no `--dry-run`, que não desarma mas recusa igual. Saber isso custa uma consulta a mais ao WMI, a mesma que o `arca backup` e o `arca restore` já fazem.

O que o Windows diz do disco do dispositivo, disco externo ou mídia removível, não recusa nada. Se o computador não aceitar o dispositivo, quem diz é a releitura depois de gravar a entrada de boot, com `a entrada de boot deste computador nao aceitou apontar para o dispositivo` (ver o diagnóstico de erros).

#### O que aparece na tela

```

Dispositivo ARCA: ARCAVAULT (E:) · 164 GB livres

  Este computador ................. novo neste dispositivo
  Entrada de boot ................. falta · sera criada

A sondagem so lista os discos: nao faz backup nem restauracao.
O computador reinicia e volta ao Windows sozinho. Salve o que estiver aberto.

Como chamar este computador neste dispositivo? [NOTE-TRABALHO]: 

Reiniciar agora e sondar? (s/N): 
```

*(o exemplo é o `NOTE-TRABALHO` chegando a um dispositivo que já conhece o `WPC`. Num computador que o dispositivo já conhece, a linha `Este computador` traz o nome dele, e a `Entrada de boot` não aparece; se já houve sondagem dele, uma linha `Sondagem anterior` avisa que ela `sera substituida`)*

#### O que ela deixa no dispositivo

```
E:\ARCA-LOGS\sondagem-<NÚMERO DA PLACA>\computador.txt · o nome, gravado antes de armar
E:\ARCA-LOGS\sondagem-<NÚMERO DA PLACA>\arca-fim.txt ... ARCA_SELO=… · ARCA_PROBE=OK · ARCA_FIM
E:\ARCA-LOGS\sondagem-<NÚMERO DA PLACA>\blkdev.list .... 2 discos, 7 particoes, 1 loop
```

**A sondagem anterior deste computador é substituída**, e a tela avisa disso antes. A dos outros computadores fica.

#### Na volta

```
> arca resultado

Sondagem
  nao opera sobre imagem nenhuma
  Desfecho: concluida — o selo bate e a receita chegou ao fim
  Discos vistos: sda (Maxtor Z1 SSD 480GB), nvme0n1 (KINGSTON SNV3S500G)
  Selo: 354da624e7fa0d21

  Desarmando SSD .................. ok · F:\boot\grub\grub.cfg
  Job ............................. encerrado · o desfecho foi lido e dito
  Ordem de boot ................... ok · o Windows ja era o primeiro

  O ORACULO DO §4.5 EXISTE AGORA. O `blkdev.list` da sondagem esta em
  ARCA-LOGS\sondagem\, e e dele que sai o nome que o LINUX da ao disco.

  Para conferir o que o `arca backup` vai nomear, sem armar nada:
    arca backup <nome> --dry-run
```

*(captura real de 24/08/2026 — `recursos/capturas/arca-sondar-marco-2026-08-24.txt`. É de antes da WPC-663: hoje a pasta é a do computador, `ARCA-LOGS\sondagem-<NÚMERO DA PLACA>\`)*

> Desde 08/12/2026 (WPC-670) o mesmo resultado, com os mesmos discos, sai assim. A lista de imagens, que vem entre o `Desarmando dispositivo` e o `Proximo passo`, está abreviada:

```
> arca resultado

Sondagem
  Desfecho: concluida
  Discos vistos: sda (Maxtor Z1 SSD 480GB), nvme0n1 (KINGSTON SNV3S500G)

  Desarmando dispositivo .......... ok

Imagens em ARCAVAULT:
  ...

  Proximo passo:  arca backup <nome>
```

> **O carimbo de tempo do `blkdev.list` é do Clonezilla, e ele sai três horas atrás do relógio do Windows.** A sondagem foi armada às 14:56:55 e o arquivo está carimbado 11:58. Nada é corrigido — somar três horas fabricaria um instante que ninguém mediu —, e a tela diz de quem é o carimbo. É a mesma razão de o selo existir: **não há relógio comum entre os dois lados do reinício.**

---

### 6.3 `arca backup`

Monta a receita de backup, arma o boot único e reinicia o computador. Do outro lado, o Clonezilla faz um `savedisk` do disco de sistema, verifica a imagem que acabou de criar e desliga.

#### Sintaxe

```powershell
arca backup <NOME> [--dry-run]
```

#### As regras do nome (B-2)

O nome vira uma pasta no `ARCAVAULT` **e** uma palavra dentro de uma string de shell do outro lado do reinício. Ele é julgado por **lista de permissão**, e não de recusa — uma lista de recusa só está certa enquanto ninguém esquecer um caractere.

| Regra | Recusa | Por quê |
|---|---|---|
| Caracteres | Só `A-Z`, `a-z`, `0-9`, `.`, `_`, `-` | `arca backup "meu backup"` → o espaço reparte a palavra em duas dentro da receita |
| Acento | `backup_do_Antônio` | O que atravessa o grub e o live system é ASCII; um acento chega do outro lado como outra coisa |
| Começar com `-` | `-scs` | O `ocs-sr` o leria como opção, e não como nome de imagem |
| Começar com `.` | `.oculto` | No Linux é pasta oculta, e `.`/`..` são o diretório corrente e o pai |
| Terminar com `.` | `backup.` | O Windows corta o ponto final em silêncio, e a pasta criada não teria o nome pedido |
| Nome reservado do Windows | `CON`, `COM0`–`COM9`, `LPT0`–`LPT9`, `NUL`, `PRN`, `AUX` | O Clonezilla criaria a pasta do lado Linux, e do lado Windows nada dentro dela abriria |
| Pasta de serviço | `ARCA-LOGS`, `ARCA-DOCS` | A imagem seria gravada dentro dela e sumiria da listagem |
| Tamanho | mais de **40** caracteres | A receita repete o nome nove vezes, e a linha inteira tem de caber no que o kernel aceita (§9). Era 48 até 08/12/2026, quando as travas de S-7 aumentaram a receita |

O nome é julgado **antes de tocar no dispositivo**: um nome recusado não precisa de dispositivo conectado para ser recusado.

#### O pré-voo, na ordem em que acontece

1. **Julga o nome** (B-2).
2. **Acha o dispositivo** pelo rótulo `ARCAVAULT`.
3. **Desarma incondicionalmente** — sem consultar estado nenhum. Num dispositivo já inerte isso não escreve nada.
4. **Imprime o cabeçalho** — inclusive a linha `Receita anterior ... desarmada`, quando havia um job armado, **antes** de qualquer recusa poder cortar a saída. (Uma versão antiga recusava antes de imprimir, e quem rodasse `arca backup <nome-que-já-existe>` num dispositivo armado via só o erro: a ação acontecia e a saída não contava.)
5. **Julga o pré-voo**:
   - **B-3** — o nome já existe? Recusa mesmo se a pasta for resíduo. As imagens de todos os computadores ficam lado a lado na raiz do `ARCAVAULT`, e quando a pasta é de outro computador a recusa diz de qual: *"ja ha uma imagem chamada `2026-08-22_Apps` no dispositivo, e ela e do `WPC`"*.
   - **B-4** — cabe? O mínimo é o maior entre *maior imagem deste computador × 1,3* e *em uso × 0,45*. A imagem de outro computador não entra na conta: ela diz quanto ocupou o disco de lá (WPC-672). Entre 1× e 1,5× disso: avisa e pede confirmação.
   - **C-10** — o `ARCAVAULT` e o volume de boot estão em discos físicos diferentes, como dois dispositivos meio prontos? (Mais de um dispositivo inteiro já foi recusado no passo 2.)
   - **O computador está apresentado?** O dispositivo tem de conhecê-lo, e o firmware dele tem de ter a entrada `ARCA`. Faltando uma das duas, recusa e manda rodar `arca sondar` ([ADR-0030](docs/adr/0030-um-dispositivo-serve-a-varios-computadores.md)). A placa-mãe sem número único também é recusada aqui: ela nunca pode ser apresentada.
6. **Lê a Inicialização Rápida** (B-5) — direto do registro, em `HKLM\SYSTEM\CurrentControlSet\Control\Session Manager\Power` → `HiberbootEnabled`. Nunca do `powercfg /a`, que responde traduzido. Valor ausente é **"não se sabe"**, nunca "desativada".
7. **Roda `chkdsk /scan`** no volume do **sistema** (B-6) — julgado pelo **código de saída**, nunca pelo texto, que vem traduzido. Leva ~16 s neste computador.
8. **Descobre o disco de origem** no oráculo (§4.5). Se a linha dele traz uma sobra de outro sistema no disco inteiro, como um `zfs_member`, recusa aqui. Sendo `zfs_member`, a recusa manda rodar `arca clean` ([§6.10](#610-arca-clean)); sendo outra sobra, manda tirá-la fora do ARCA e rodar `arca sondar` (ver o diagnóstico de erros). O `--dry-run` avisa a mesma coisa no pré-voo, com o mesmo conselho.
9. **Pede a confirmação por extenso** — o nome da imagem, comparação exata, uma tentativa só.
10. **Arma**: grava a receita, reaponta a entrada de firmware, marca o boot único — e **relê cada uma** para provar que aconteceu. A entrada é a primeira: se a releitura mostra que ela não ficou apontando para o dispositivo, o comando recusa aqui, sem ter gravado receita nem marcado boot único (C-6).
11. **Avisa para remover o dispositivo** e reinicia.

#### Não há "digite o nome do disco"

`nvme0n1` é um nome do **Linux**, e quem o digitaria está no Windows, onde não há nada contra o que conferi-lo: um `nvme1n1` digitado por engano passaria por bom, iria para a receita, e nomearia o disco errado. Não achando o nome no oráculo, o comando **para** — e a saída é `arca sondar`.

#### Exemplo real — o backup de 22/08/2026, às 20:53:48

*Foi este comando que disparou o primeiro marco em hardware do projeto.*

```
> arca backup 2026-08-22_Apps

Dispositivo ARCA: ARCAVAULT (E:) · 164 GB livres
Origem: KINGSTON SNV3S500G · 465,8 GB · 105,9 GB em uso
Imagem estimada: ~47,7 GB · espaco suficiente
Imagem: 2026-08-22_Apps

  Desarmando receita anterior ..... ok · ja estava inerte · R:\boot\grub\grub.cfg
  Inicializacao rapida ............ desativada   ok
  chkdsk /scan .................... limpo        ok
  Nome disponivel ................. ok
  Disco de origem ................. nvme0n1 · lido de 2026-08-21_WindowsCompleto/blkdev.list, casando o modelo `KINGSTON SNV3S500G`

Pre-voo concluido, e o dispositivo esta inerte. Nada foi armado ainda —
o ponto sem volta e a confirmacao abaixo.

Digite o nome do backup para confirmar: 2026-08-22_Apps

  Entrada de firmware ............. ARCA · {f4057bd0-65a4-11f1-b0f1-aa4ed9bd2b34} · partition=R:
  Receita armada .................. ok · R:\boot\grub\grub.cfg
  Boot unico ...................... ok · relido no bcdedit · {f4057bd0-65a4-11f1-b0f1-aa4ed9bd2b34}
  Selo do job ..................... 7d2d2f5153625b38
  Desfecho esperado em ............ E:\ARCA-LOGS\backup-2026-08-22_Apps\arca-fim.txt

O computador vai reiniciar agora e desligar sozinho ao terminar.
AO TERMINAR: remova o SSD antes de religar.

Reiniciando...
```

> A tela acima é a que o código imprimiu em 22/08/2026, e fica como foi. Desde 08/12/2026 (WPC-670, que fundiu o que a WPC-671 já tinha mudado) o mesmo comando, com os mesmos dados, imprime isto: o pré-voo vira quatro linhas, a confirmação não repete que nada foi armado, e as cinco linhas da releitura viram três, sem o selo, o caminho do `grub.cfg` nem o identificador da entrada. O backup continua desligando o computador ([ADR-0032](docs/adr/0032-a-receita-volta-ao-windows-menos-no-backup.md)), e é por isso que o aviso manda remover o dispositivo:

```
> arca backup 2026-08-22_Apps

Dispositivo ARCA: ARCAVAULT (E:) · 164 GB livres
Imagem: 2026-08-22_Apps · ~47,7 GB

  Inicializacao rapida ............ desativada
  Sistema de arquivos do C: ....... ok
  Nome disponivel ................. ok
  Disco de origem ................. nvme0n1 · KINGSTON SNV3S500G
  Tamanho do disco ................ 465,8 GB

Digite o nome do backup para confirmar: 2026-08-22_Apps

  Entrada de boot ................. ok
  Receita armada .................. ok
  Boot unico ...................... ok

O computador vai reiniciar agora.
O menu do Clonezilla espera 30 segundos e depois carrega: NAO DESLIGUE.

AO TERMINAR, o computador desliga: remova o dispositivo antes de religar.
```

**As linhas depois da confirmação são a releitura** (cinco, na tela de 22/08/2026; três na de hoje): cada uma é algo que o ARCA mandou fazer e **conferiu perguntando de novo**, porque o sucesso do `bcdedit` nunca é prova — ele responde "êxito" e mantém o valor antigo em alguns casos.

**O `Selo do job` aparecia na tela** porque é ele que a colheita vai cobrar do `arca-fim.txt`. Um selo que só existisse dentro do `estado.json` não daria a ninguém como conferir, à mão, se o desfecho que voltou é deste job. Neste marco isso foi feito: o `7d2d2f5153625b38` da tela e o da primeira linha do `arca-fim.txt` que voltou são a mesma cadeia, lida a olho antes de qualquer conclusão. A tela de hoje não o mostra: o selo está no `estado.json` e na primeira linha do `arca-fim.txt`, e é lá que se confere.

#### Ensaio: ver a receita sem armar nada

```powershell
arca backup 2026-08-24_Apps --dry-run
```

O ensaio imprime o pré-voo inteiro, a receita como o Clonezilla a executa, e a linha exata como ela entra no `grub.cfg`. **No ensaio o dispositivo não é nem desarmado** — a tela diz isso, e o selo que aparece dentro da receita é de ensaio (dezesseis zeros), o que a torna inservível de propósito. O selo de verdade nasce **ao armar**, de uma fonte de entropia do sistema, e é ele que liga o job ao desfecho que voltar. As duas linhas longas estão abreviadas aqui; a receita byte a byte está no [§9](#9-as-receitas-byte-a-byte):

```
Ensaio (--dry-run): nada foi gravado, armado nem desarmado.

Receita de backup de 2026-08-24_Apps, a que o comando sem --dry-run armaria:

    mkdir -p /home/partimag/ARCA-LOGS/backup-2026-08-24_Apps; cd ...; poweroff

Na linha do grub.cfg:

    locales=en_US.UTF-8 keyboard-layouts=NONE ocs_repository="dev:///LABEL=ARCAVAULT" ocs_live_run="bash -c '...'" ocs_live_batch="yes"

A receita de restauracao:  arca restore --dry-run
```

#### Se o reinício falhar

O dispositivo fica **armado**, e a mensagem diz isso:

```
O computador nao reiniciou, e o backup ficou armado para o proximo reinicio.
Para desfazer: arca desarmar
erro: shutdown recusou (codigo 5): Acesso negado.
```

---

### 6.4 `arca resultado`

Lê o desfecho do job pendente, julga-o pelo **selo**, desarma o dispositivo, devolve o Windows ao topo da ordem permanente e encerra o job.

#### Sintaxe

```powershell
arca resultado [--dry-run]
```

Sem argumentos. É o comando que se roda **depois que o computador voltou**, com o dispositivo conectado: religado por você, depois de um backup, ou reiniciado sozinho de volta ao Windows, depois de uma restauração, de uma verificação ou de uma sondagem. Depois do backup, o dispositivo é reconectado, porque foi removido antes de religar.

#### O que ele faz, na ordem

1. **Lê o `estado.json`** — antes de desarmar. Sem job não há o que colher, e desarmar um dispositivo inerte para depois dizer "nada a colher" seria agir antes de ter o que dizer.
2. **Lê o `arca-fim.txt`** no lugar que o `estado.json` aponta.
3. **Confere o selo.** Só é aceito o desfecho cujo selo case com o do job pendente.
4. **Desarma** o dispositivo.
5. **Lista as imagens** — antes de encerrar o job, para que uma falha de leitura não encerre um job cujo desfecho ninguém viu.
6. **Devolve o `{bootmgr}` ao topo** da ordem permanente — uma escrita só, incondicional, conferida por releitura. **Nada é removido**: as entradas do dispositivo continuam na ordem, atrás do Windows. Se a devolução falha, a colheita segue assim mesmo e o erro sai no fim, depois da tela inteira: a ordem permanente não é o job (WPC-699).
7. **Marca o job como colhido** no `estado.json` — e nunca o apaga.
8. **Sai com código diferente de zero** se o conjunto não estiver bom ou se a ordem permanente não voltou.

> **Sem job nenhum a colher, ele não desarma** — e a diferença importa: misturar *"colhi"* com *"arrumei"* tiraria de quem lê a saída a informação de qual das duas aconteceu. Para desarmar sem colher existe o `arca desarmar`.

#### Exemplo real — a colheita de 22/08/2026, às 21:14:49

```
> arca resultado

Backup 2026-08-22_Apps
  22/08 · 39,7 GB
  Desfecho: concluida — o selo bate e a receita chegou ao fim
  Verificacao: APROVADA
  Selo: 7d2d2f5153625b38

  Desarmando SSD .................. ok · R:\boot\grub\grub.cfg
  Job ............................. encerrado · o desfecho foi lido e dito

Imagens em ARCAVAULT:
  2026-08-21_WindowsCompleto   21/08 · 36,2 GB · aprovada
  2026-08-22_Apps              22/08 · 39,7 GB · aprovada
  ARCA-TESTE-03                22/08 · 32,9 GB · aprovada

125 GB livres
```

> A tela acima é a que o código imprimiu em 22/08/2026, e fica como foi. Desde 08/12/2026 (WPC-670) o mesmo resultado, com os mesmos dados, sai assim. O `Desfecho` e a `Verificacao` ficam; a data e o tamanho sobem para a primeira linha, e saem o selo, o caminho do `grub.cfg` e a linha `Job ... encerrado`: um job encerrado não diz nada, e só o que ficou pendente ganha conselho:

```
> arca resultado

Backup 2026-08-22_Apps · 22/08 · 39,7 GB
  Desfecho: concluida
  Verificacao: APROVADA

  Desarmando dispositivo .......... ok

Imagens em ARCAVAULT:

WPC (este computador):
  2026-08-21_WindowsCompleto   21/08 · 36,2 GB · aprovada
  2026-08-22_Apps              22/08 · 39,7 GB · aprovada
  ARCA-TESTE-03                22/08 · 32,9 GB · aprovada

125 GB livres
```

A linha `Ordem de boot ... liga no Windows, com ou sem o dispositivo` aparece logo abaixo de `Desarmando dispositivo` só quando a ordem precisou de conserto. Quando o Windows já era o primeiro, não há linha: dizer "já era o primeiro" sempre treinaria quem lê a pular a linha.

#### O ensaio olha, e não mexe

Com `--dry-run` o comando lê o que leria — o `estado.json`, o `arca-fim.txt`, a imagem, a ordem permanente — e **não escreve em lugar nenhum**: não desarma, não devolve a ordem permanente e não encerra o job. A tela mostra o desfecho e, no lugar de `Desarmando dispositivo`, diz o que o comando de verdade faria:

```
> arca resultado --dry-run

Backup 2026-08-22_Apps · 22/08 · 39,7 GB
  Desfecho: concluida
  Verificacao: APROVADA

Ensaio: o job seria colhido e o dispositivo desarmado. Nada foi alterado.

Imagens em ARCAVAULT:

WPC (este computador):
  2026-08-21_WindowsCompleto   21/08 · 36,2 GB · aprovada
  2026-08-22_Apps              22/08 · 39,7 GB · aprovada
  ARCA-TESTE-03                22/08 · 32,9 GB · aprovada

125 GB livres
```

- **Se a ordem permanente precisa de conserto**, a linha `Ordem de boot a corrigir: o ensaio nao a corrige.` vem logo abaixo da frase do ensaio. Sem job a colher, ou com o último já colhido, a tela é a de sempre, e essa linha é a única coisa que o ensaio tem a dizer.
- **O ensaio sai com código zero**, qualquer que seja o desfecho: nada foi colhido, e quem sai com erro sobre um desfecho ruim é o comando que colhe (S-5).
- **O job de outro computador também fica como estava** — ver [abaixo](#o-job-que-ficou-sem-colher-noutro-computador).

> **Até 10/12/2026 (WPC-695) o `arca resultado` não consultava o `--dry-run`**, e este README dizia que ele "já só lê". Quem o rodava para só olhar tinha o dispositivo desarmado, a ordem permanente reescrita e o job encerrado de verdade.

#### Desfecho e veredito são duas linhas, e nenhuma esconde a outra

| Linha | Responde | Quem escreve |
|---|---|---|
| **Desfecho** | *A operação terminou?* — `ARCA_BACKUP=OK`, `ARCA_RESTORE=FALHOU`, `ARCA_VERIFY=OK`, `ARCA_PROBE=OK`, `ARCA_CLEAN=OK` | a receita, no `arca-fim.txt` |
| **Veredito** | *A imagem é restaurável?* — `APROVADA` / `REPROVADA` | o `ocs-chkimg`, no `arca-check.log` |

São independentes: **um backup pode terminar e a imagem ser reprovada.** Mostrar só a verificação faria isso parecer um problema de verificação, quando é falha da operação inteira. Quando os dois não estão bons, o comando imprime a tela inteira **e sai com código diferente de zero** — falha parcial é falha total.

#### Todos os desfechos possíveis

| O que se encontra | Significado | O que o ARCA faz |
|---|---|---|
| Selo bate, `ARCA_FIM` presente, desfecho `OK` | Operação concluída | Mostra o veredito da imagem |
| Selo bate, desfecho `FALHOU` | O Clonezilla falhou e disse | Reporta falha e aponta o log |
| Selo bate, sem `ARCA_FIM` | Truncado — desligamento no meio | Falha; a pasta é resíduo |
| Selo bate, `ARCA_FIM` presente, `ARCA_COMPUTADOR=OUTRO` | **Recusada** (S-7) — o dispositivo deu boot noutro computador, e nada foi lido nem gravado | Falha, nomeando os dois computadores: `recusada · o dispositivo deu boot em CARR, e este job foi armado em WPC`. O job fica gasto; para rodar, arma-se de novo no computador que armou |
| Selo não bate | **Job fantasma** | Ignora o arquivo e diz `o resultado achado e de outro job` |
| Sem linha de selo, selo repetido, ou sem marcador de desfecho | Não é desfecho de job nenhum do ARCA | Recusa nomeando qual dos três (`sem selo`, `com dois selos` ou `sem dizer se deu certo`). **Nunca diz "o selo não bate": não há selo a bater** |
| Sem `arca-fim.txt`, com job pendente | O firmware ignorou o boot único e voltou ao Windows, **ou** o boot não aconteceu, **ou** o Clonezilla abriu menu | Falha com `o Clonezilla nao rodou` e o conselho de fazer uma vez um boot à mão pelo menu do firmware (WPC-661). As três causas possíveis não aparecem mais na tela: o [§12](#o-boot-não-aconteceu-arca-resultado-diz-que-não-há-desfecho) as explica |
| `arca-fim.txt` presente e ilegível | "Não consegui olhar" | **Não encerra o job** — a linha diz `nao deu para ler o resultado (<motivo>)`, e o conselho manda rodar `arca resultado` de novo |

**Nenhuma linha desta tabela é silêncio.** Ausência de desfecho é falha, nunca "deu certo".

> **Na limpeza, o desfecho `OK` não basta.** Ele diz que o `wipefs` saiu com zero, e o que se queria é a sobra fora do disco. Além do desfecho, o `arca resultado` de uma limpeza lê a lista de discos que a própria receita gravou e acrescenta a linha `Sobra` — `saiu`, `nao saiu` ou `nao se sabe` —, **só quando a receita chegou ao miolo**: sem `arca-fim.txt`, truncada ou de outro computador, a lista que está no dispositivo é a de antes, e dizer `nao saiu` seria julgar uma limpeza que não aconteceu. Ver [§6.10](#610-arca-clean).

> **Colher marca o `estado.json` como colhido, em vez de apagá-lo.** O ARCA não apaga nada, e o arquivo é o único registro que liga aquele selo àquele nome. Depois da colheita, `arca status` diz `Ultimo job ... · ja colhido`.

#### O job que ficou sem colher noutro computador

O **backup** termina desligando o computador, e as outras operações voltam ao Windows ([ADR-0032](docs/adr/0032-a-receita-volta-ao-windows-menos-no-backup.md)); as duas recusas de S-7 também terminam desligando, em toda receita. O caso comum, o do backup: o `WPC` faz o backup da noite e desliga, e de manhã o dispositivo vai para o `NOTE-TRABALHO` sem ninguém ter rodado `arca resultado` (WPC-668, [ADR-0030](docs/adr/0030-um-dispositivo-serve-a-varios-computadores.md)).

O `estado.json` diz qual computador armou o job, pelo número da placa-mãe. **O primeiro comando que rodar no `NOTE-TRABALHO`, qualquer um menos o `prepare`, colhe o job do `WPC` antes do que foi pedido:**

```
> arca list
Havia um job do WPC sem colher: backup 2026-12-05_Completo — concluido.

Imagens em ARCAVAULT:
...
```

A colheita é a do `arca resultado`: julga o desfecho pelo selo, desarma o `grub.cfg` do dispositivo e marca o job como colhido. Depois disso o job não é colhido de novo, nem ali nem no `WPC`. O fim da linha muda com o desfecho: `concluido`, `falhou`, `interrompido no meio`, `o Clonezilla nao rodou`. Se o desfecho diz concluído e a imagem não foi aprovada, a linha diz isso também (`concluido, e a imagem foi REPROVADA`), porque desfecho e veredito são duas coisas (S-5).

**A ordem permanente do `NOTE-TRABALHO` não é tocada por causa do job do `WPC`.** Quem precisa devolver o Windows ao topo da ordem (C-13) é o `WPC`, cujo firmware o ciclo de boot sujou, e o `NOTE-TRABALHO` não alcança o firmware de outro computador. Ele anota o `WPC` em `ARCABOOT\arca\ordem-a-devolver.txt`, e **o próximo comando que rodar no `WPC` devolve a ordem**, mesmo que o `NOTE-TRABALHO` tenha armado um job próprio nesse meio-tempo:

```
> arca status
  Ordem de boot ................... liga no Windows, com ou sem o dispositivo

Dispositivo ARCA
...
```

O job do próprio computador continua sendo colhido só pelo `arca resultado`, como sempre.

- **No `arca resultado`, a tela continua a da colheita**, e não diz `Nao ha job a colher` logo abaixo de `Havia um job` (WPC-678). Depois da linha vêm a ordem permanente deste computador, quando houve conserto, as imagens e o mesmo conselho que o `WPC` daria. O conselho que fala do próprio computador (a restauração concluída, a sondagem e a limpeza concluídas) não sai, porque no `NOTE-TRABALHO` seria falso:

  ```
  > arca resultado
  Havia um job do WPC sem colher: verificacao TRAVAS_WPC — recusada · o dispositivo deu boot em NOTE-TRABALHO, e este job foi armado em WPC. Nada foi feito em disco nenhum.

  Imagens em ARCAVAULT:
  ...

    Para fazer esta operacao, rode o comando de novo no WPC.
  erro: o job do WPC colhido acima: a operacao nao deu certo
  ```
- **No `arca resultado`, o código de saída segue o job colhido**, como seguiria se ele o tivesse colhido sozinho (S-5): um backup do `WPC` que falhou faz o `arca resultado` do `NOTE-TRABALHO` sair com erro. Nos outros comandos o desfecho fica dito na linha, e não decide o código de saída.
- **Com `--dry-run`**, nada é colhido nem devolvido: a linha diz o que há, e termina em `O ensaio nao o colhe.` Vale também no `arca resultado --dry-run`, que abaixo dela mostra só as imagens: até a WPC-695 ele colhia esse job logo depois de a linha dizer que não, sem anotar o dono na lista de quem deve a ordem permanente.
- **Se a colheita não der certo** — o `estado.json` ilegível, por exemplo —, a tela diz o que não deu e o comando pedido segue. O `arca desarmar` não pode ficar preso atrás dela.
- **Sem dispositivo conectado**, não há linha nenhuma: a recusa é a do comando pedido.

---

### 6.5 `arca list`

Lista as imagens do dispositivo conectado. **Lê e nada mais**: não escreve no dispositivo, a não ser para colher o job que outro computador deixou sem colher, e não escreve no firmware, a não ser para devolver a ordem permanente que este computador deve ([§6.4](#o-job-que-ficou-sem-colher-noutro-computador)).

#### Sintaxe

```powershell
arca list
```

#### Exemplo

No `WPC`, com um dispositivo que também serve ao `NOTE-TRABALHO`:

```
> arca list

Imagens em ARCAVAULT:

WPC (este computador):
  2026-08-21_WindowsCompleto   21/08 · 36,2 GB · aprovada
  2026-08-22_Apps              22/08 · 39,7 GB · aprovada

NOTE-TRABALHO:
  2026-09-03_Trabalho          03/09 · 20,0 GB · aprovada
  2026-09-10_Interrompido      10/09 · 512 B · residuo

Computador desconhecido:
  2026-08-30_Antiga            30/08 · 30,0 GB · sem veredito

183 GB livres
```

#### Agrupada por computador

Um dispositivo serve a vários computadores, e o `ARCAVAULT` é um só ([ADR-0030](docs/adr/0030-um-dispositivo-serve-a-varios-computadores.md)). A listagem mostra **todas** as imagens, de todos eles:

| | |
|---|---|
| **De quem é cada imagem** | É lido de dentro dela, a cada listagem: o `Info-dmi.txt` que o Clonezilla grava em toda imagem traz, na linha `UUID` do bloco `System Information`, o número da placa-mãe de onde ela saiu. Nada guarda essa resposta — é o que L-1 exige |
| **O nome do grupo** | É o que o computador recebeu ao ser apresentado no [`arca sondar`](#62-arca-sondar), e não o do Windows |
| **A ordem** | Este computador primeiro, marcado `(este computador)`; os outros em ordem de nome; e por último `Computador desconhecido` |
| **`Computador desconhecido`** | A imagem sem `Info-dmi.txt` legível, e a de um computador que este dispositivo não conhece. Ela continua aparecendo: uma imagem escondida da lista continuaria ocupando o espaço da última linha |
| **O espaço livre** | Um só, no fim, porque o `ARCAVAULT` é um só |
| **Resíduo** | Entra no grupo do computador dele quando já tem o `Info-dmi.txt`, e continua sendo julgado como sempre (L-2) |

O `arca status` e o `arca resultado` mostram a mesma listagem, com os mesmos grupos, desde 13/12/2026 (WPC-727); até ali saíam sem grupos, e a imagem de outro computador aparecia misturada com as deste. Neles, se o WMI não responder, as imagens saem num bloco só, sob o título `Nao deu para saber de qual computador e cada imagem:`, e o motivo fica no `arca.log`: a tela do desfecho não pode se perder por causa disso. No `arca list` o mesmo WMI é erro.

Com o dispositivo vazio — o caso de um recém-preparado:

```
Nenhuma imagem em ARCAVAULT.

445 GB livres
```

#### A última coluna

| Valor | Significa |
|---|---|
| `aprovada` | O `arca-check.log` da imagem termina em `ARCA_VEREDITO=APROVADA` |
| `reprovada` | Idem, com `REPROVADA`. **Uma imagem que já reprovou uma vez continua reprovada** |
| `sem veredito` | A pasta é imagem, mas não há `arca-check.log` legível. Dizer isso é melhor do que deixar a coluna vazia |
| `residuo` | **A pasta não tem `MD5SUMS`** — é rastro de um backup interrompido |

#### Resíduo não é imagem

Uma pasta sem `MD5SUMS` aparece marcada como resíduo, **nunca é oferecida para restaurar**, e nunca é sobrescrita: `arca backup` recusa um nome cuja pasta já exista, mesmo sendo resíduo. **Quem apaga resíduo é você, à mão** — o ARCA nunca apaga nada.

```
  2026-08-22_Interrompido      22/08 · 512 B · residuo
```

#### A descrição de uma imagem (L-3)

Uma imagem pode carregar uma descrição: um `arca-descricao.txt` dentro da pasta dela, que aparece recuado sob a linha da imagem.

```
Imagens em ARCAVAULT:

WPC (este computador):
  2026-08-21_WindowsCompleto   21/08 · 36,2 GB · aprovada
      Windows recém-instalado, antes dos apps.
  2026-08-22_Apps              22/08 · 39,7 GB · aprovada
      Depois do Office e do Visual Studio; já com as licenças ativadas.
  ARCA-TESTE-03                22/08 · 32,9 GB · aprovada

125 GB livres
```

**Quem escreve o arquivo é você, num bloco de notas** — o ARCA nunca o escreve, e não há comando para isso. Daí as consequências que importam:

| | |
|---|---|
| **Nada precisa ser feito** | Imagem sem o arquivo aparece como sempre apareceu. Toda imagem gravada antes disto existir continua valendo, e ganha descrição no dia em que você criar o arquivo dentro da pasta dela |
| **Acento é livre** | A descrição não entra em receita nenhuma — C-2 é sobre a string do `grub.cfg`. O nome da imagem continua sob B-2, e continua sem acento |
| **Resíduo também pode ter** | Anotar por que um resíduo ficou lá é exatamente o que se quer poder fazer, já que quem o apaga é você |
| **Nada julga por ela** | Nenhuma recusa, nenhum veredito e nenhuma restauração leem esse arquivo. O `MD5SUMS` não o lista, então `arca verify` o ignora — ele entra na contagem de arquivos fora do `MD5SUMS`, que nunca é falha |
| **Só no `arca list`** | `arca status` e `arca resultado` reusam a mesma listagem e **não** mostram descrição: as duas são telas de diagnóstico |

O que o ARCA faz com o texto antes de imprimi-lo: descarta o BOM que o "Salvar como" do Bloco de Notas escreve; junta as linhas numa frase só e decide ele mesmo onde quebrar; corta em **300 caracteres**, entre palavras, fechando com `…`; e trata arquivo vazio como arquivo inexistente. Salvo em UTF-16, a linha diz `descricao ilegivel: salve o arquivo em UTF-8` em vez de imprimir lixo.

#### O que a listagem não é

Não há catálogo, não há banco, não há índice. `arca list` lê o dispositivo: se a informação já está na listagem de diretórios, não há o que armazenar — e a descrição, que não está, mora **dentro da pasta da imagem**, e não num índice que envelheceria sozinho na primeira pasta renomeada à mão. A pasta `ARCA-LOGS` fica de fora — ela não é imagem nem resíduo.

---

### 6.6 `arca verify`

Duas verificações que respondem **perguntas diferentes**. É isso que faz as duas existirem.

#### Sintaxe

```powershell
arca verify <NOME> [--completo] [--dry-run]
```

| | `arca verify <nome>` | `arca verify <nome> --completo` |
|---|---|---|
| Pergunta | *Os bytes que estão aqui são os que o Clonezilla gravou?* | *Esta imagem é restaurável?* |
| Como | Soma cada arquivo listado no `MD5SUMS` e compara, **no Windows** | Arma um boot único que só roda o `ocs-chkimg` |
| Reinicia | **não** | **sim** — e o computador volta ao Windows sozinho |
| Escreve | nada | o `arca-check.log` da imagem |
| Muda a coluna do `arca list` | **não** | **sim** |
| Custo medido | 202,8 s em 39,7 GB (≈ 200 MB/s) | 5 min 12 s na mesma imagem, mais o boot |
| Pega | corrupção de mídia, cópia truncada | inconsistência dentro da imagem |

> **Um `.zst` intacto byte a byte que carregue dentro de si um NTFS inconsistente passa na conferência e reprova no veredito.** As duas palavras nomeiam julgamentos sobre perguntas diferentes, e misturá-las faria a listagem afirmar algo que o `ocs-chkimg` não disse. Por isso a conferência de `verify` sem `--completo` **não** escreve no `arca-check.log`.

E nenhuma das duas substitui a verificação automática de todo backup: a receita de backup já chama o `ocs-chkimg` dentro do ramo de êxito do `savedisk`.

#### Exemplo real — `arca verify` sem reiniciar

*Rodado em 23/08/2026 sobre a `2026-08-22_Apps` — 202,8 s, e a estimativa da terceira linha acertou o segundo. Abreviado nas trinta e sete linhas do meio.*

```
> arca verify 2026-08-22_Apps

Dispositivo ARCA: ARCAVAULT (D:) · 125 GB livres
Imagem: 2026-08-22_Apps · 22/08 · 39,7 GB

  MD5SUMS lido .................... 39 arquivos · D:\2026-08-22_Apps\MD5SUMS
  A conferir ...................... 39,7 GB

Conferindo 39 arquivos · 39,7 GB. Estimativa: 3 min 23 s.
A tela vai andando um arquivo por vez — parada nao e travamento.

  [ 1/39] blkdev.json ..................... ok
  [ 2/39] blkdev.list ..................... ok
  ...
  [24/39] nvme0n1p3.ntfs-ptcl-img.zst.aa .. ok
  ...
  [39/39] parts ........................... ok

  Conferidos ...................... 39 de 39 · 39,7 GB lidos
  Fora do MD5SUMS ................. 4 arquivos · normal — o proprio MD5SUMS e o que nasce depois dele
  Veredito ........................ APROVADA — os bytes sao os que o Clonezilla gravou

  Isto conferiu que os bytes nao mudaram desde o backup. NAO conferiu que a
  imagem e restauravel — quem responde isso e o `ocs-chkimg`, e para isso ha
  `arca verify <nome> --completo`, que custa um reinicio.
```

> Desde 08/12/2026 (WPC-670) o mesmo comando, sobre a mesma imagem, imprime isto: o cabeçalho só diz a imagem, sem o dispositivo, o espaço livre nem o caminho do `MD5SUMS`; a linha de que a tela parada não é travamento saiu, porque o andamento já se mexe a cada arquivo; e o fecho é uma linha só. Abreviado como o de cima:

```
> arca verify 2026-08-22_Apps

  Imagem .......................... 2026-08-22_Apps · 22/08

Conferindo 39 arquivos · 39,7 GB · cerca de 3 min 23 s

  [ 1/39] blkdev.json ..................... ok
  [ 2/39] blkdev.list ..................... ok
  ...
  [24/39] nvme0n1p3.ntfs-ptcl-img.zst.aa .. ok
  ...
  [39/39] parts ........................... ok

  Conferencia ..................... aprovada · 39 de 39 arquivos
```

> **`D:` e não `E:` não é erro de transcrição.** As outras telas deste documento mostram o `ARCAVAULT` em `E:`; nesta sessão ele veio em `D:`. **A letra muda de uma conexão para outra e o rótulo não** — que é exatamente o motivo de o ARCA se localizar por rótulo.

> **A linha `Fora do MD5SUMS` nunca é problema.** A tela de 23/08/2026 a mostrava; desde a WPC-670 ela não aparece mais, justamente porque nunca dizia nada a quem lê. A pasta tem 43 arquivos e o `MD5SUMS` lista 39. Os quatro que sobram têm hora: o próprio `MD5SUMS`, o `clonezilla-img` e o `Info-img-id.txt` nascem no fim do `savedisk`, e o `arca-check.log` cinco minutos depois. Chamar isso de falta reprovaria toda imagem que o Clonezilla já fez. Numa imagem descrita são cinco: o `arca-descricao.txt` de L-3 entra aqui pela mesma razão — ele nasceu depois, e num bloco de notas.

Quando alguma coisa não bate, a tela sai inteira antes do erro, com cada falha nomeada:

```
  [1/3] disk .... ok
  [2/3] parts ... NAO BATE
  [3/3] sumido .. AUSENTE

  Conferencia ..................... REPROVADA · 1 de 3 arquivos batem

Nao bateram:
  parts · NAO BATE
  sumido · AUSENTE
erro: a imagem `2026-08-22_Apps` foi reprovada: 2 arquivo(s) com erro, listados acima. Para ter uma imagem boa: arca backup <nome>
```

**`AUSENTE` e `NAO DEU PARA LER` são linhas diferentes**, e a distinção é a regra da casa: *"não consegui olhar" nunca vira "não há nada lá"*. O `certutil` responde `0x80070002` para arquivo ausente, e cair nesse ramo faria as duas chegarem iguais — por isso quem responde sobre existência é o sistema de arquivos, antes de o `certutil` ser chamado. Uma pasta com o nome de um arquivo do `MD5SUMS` sai como `AUSENTE`: o arquivo não está lá, e o `certutil` responderia para ela o mesmo `0x80070002`. E um arquivo que o Windows não deixa nem olhar sai como `NAO DEU PARA LER`: até 29/09/2026 ele saía `AUSENTE`. No andamento a linha diz só `NAO DEU PARA LER`; o motivo completo, com o que o Windows respondeu, aparece apenas na lista `Nao bateram:` do fim, em `NAO DEU PARA LER (<motivo>)` ou, quando nem deixou olhar, em `NAO DEU PARA LER, nem para ver se esta la (<motivo>)`.

#### `--completo`: a verificação armada

```powershell
arca verify 2026-08-22_Apps --completo
```

Desarma primeiro, pede a confirmação digitada e reinicia — como os outros comandos que armam. E **pede a confirmação mesmo não destruindo nada**, pelo mesmo motivo que o `arca backup` a pede: o computador vai reiniciar duas vezes, e quem digitou `--completo` sem ler está a um Enter de perder o que estiver aberto.

```

  Dispositivo ARCA ................ E:
  Imagem .......................... 2026-08-22_Apps · 22/08

O computador reinicia e volta ao Windows sozinho. Salve o que estiver aberto.

Digite o nome da imagem para confirmar:
```

A tela não repete o que a verificação completa não substitui (B-9), nem quanto ela leva: isso está acima, na tabela das duas verificações.

Sem `--completo`, o comando **não desarma** — desarmar é obrigação dos comandos que armam, e este não arma.

#### Recusas

Os dois caminhos recusam **antes** de conferir ou armar qualquer coisa: imagem inexistente, pasta que é resíduo, ou `MD5SUMS` que não serve.

O `--completo` recusa ainda, depois do desarme e **antes** da confirmação digitada, o que todo comando que arma recusa sobre o **dispositivo**: o `ARCAVAULT` e o `ARCABOOT` em discos físicos diferentes (**C-10**) — também no `--dry-run`, que não desarma mas recusa igual. Ninguém digita o nome inteiro de uma imagem para ouvir um não que o WMI já sabia dar. Recusa também, no mesmo momento, o computador que não foi apresentado ao dispositivo, e manda rodar `arca sondar`: a imagem pode ser de qualquer computador, mas o boot único é o deste. Sem `--completo` o comando não arma, e não faz nenhuma dessas consultas: confere a imagem em qualquer computador.

---

### 6.7 `arca restore`

Lista as imagens, confirma e reinicia para restaurar. Do outro lado, o Clonezilla faz um `restoredisk` **e apaga o disco de destino**.

> ⚠️ **É a operação destrutiva do ARCA.** Ela não destrói na hora: destrói no reinício.

#### Sintaxe

```powershell
arca restore                      # lista e pergunta o número
arca restore 2026-08-22_Apps      # pula a lista
arca restore 2026-08-22_Apps --dry-run
```

#### Não há flag de destino, e a ausência é decisão

O `--destino <indice>` existiu até 23/08/2026 e saiu: **o único destino válido é o disco de que a imagem veio**. Sem destino divergente, a flag passaria a ser um jeito de apontar um disco para apagar — que é exatamente o que o princípio proíbe. O ARCA acha o disco de origem pelo modelo e **prova que é ele pelos setores**; não achando, ou achando dois, ele **para**.

Um script antigo que passe a flag recebe erro de uso, e não um argumento ignorado em silêncio.

#### As defesas, na ordem

| # | Defesa | O que impede |
|---|---|---|
| 1 | Desarma incondicionalmente e **diz que desarmou**, quando havia um job armado, antes de qualquer recusa | Um job sumir em silêncio |
| 2 | Recusa mais de um dispositivo conectado e o dispositivo partido entre dois discos (C-10) | Armar num dispositivo errado, ou num partido entre dois |
| 2a | Recusa o computador que não foi apresentado ao dispositivo, antes de mostrar a lista, e manda rodar `arca sondar` | Armar num computador cujos discos ninguém sondou, ou cujo firmware não tem a entrada `ARCA` |
| 3 | Resíduo nunca ganha número na lista | Digitar um número que não se pode restaurar |
| 3a | **R-9: só a imagem deste computador ganha número, e a de outro é recusada pelo nome**, nomeando o computador de onde ela saiu | Restaurar no `NOTE-TRABALHO` a imagem do `WPC` porque os dois têm o mesmo SSD — o que passaria por R-7 |
| 4 | Confere a imagem contra o que há dentro dela — `disk`, `<disco>-gpt.sgdisk`, `blkdev.list` | Restaurar uma imagem incompleta |
| 5 | **R-7: os setores têm de bater exatamente** com o que o `MSFT_Disk` responde para o disco na mesa | Restaurar no disco errado. A medição prova **identidade**, não capacidade: para mais **ou** para menos, recusa |
| 6 | **R-8: recusa o próprio dispositivo ARCA como destino, sempre** | Apagar o Clonezilla que está executando a receita, e as imagens que ela lê — inclusive a que está sendo restaurada |
| 7 | Confirmação: **o nome da imagem por extenso** | Um `2` apagar um disco |

**São duas leituras do usuário, e elas não são redundantes.** O índice **escolhe** — apontar numa lista, e um número é a forma mais curta de apontar. O nome por extenso **confirma**, e existe justamente para custar o trabalho de ler e digitar.

#### Só a imagem deste computador se restaura (R-9)

O computador de onde cada imagem saiu é lido de dentro dela, no `Info-dmi.txt` que o Clonezilla grava, e comparado com a placa-mãe deste computador. Só as imagens deste computador ganham número. As outras aparecem embaixo, sem número, com o computador de cada uma — e não somem, porque o `arca list` as mostra e quem as procurasse aqui acharia que se perderam:

```
Imagens deste computador (WPC):
  [1] 2026-08-22_Apps   22/08 · 39,7 GB · aprovada

  Nao restauram aqui:
    2026-09-03_Trabalho, 2026-09-17_Trabalho · do NOTE-TRABALHO
    2026-09-10_Emprestado · de computador desconhecido
    2026-08-20_SemDmi · nao diz de qual computador e
```

*(montada pelo código com as pastas de exemplo dos testes de `src/comandos/restore.rs`)*

Pedida pelo nome, a imagem de outro computador é recusada antes de qualquer pergunta, e **não há opção que libere** — nem quando o SSD daqui tem o mesmo modelo e o mesmo número de setores do de lá:

```
> arca restore 2026-08-22_Apps          (no NOTE-TRABALHO)
  Dispositivo ARCA ................ E:
erro: restauracao recusada: a imagem `2026-08-22_Apps` e do computador `WPC`, e so restaura nele
```

A tela diz só isso, sem a regra. Não há opção que libere: nem o disco daqui ter o mesmo modelo e o mesmo número de setores do de lá faz deste computador o `WPC`.

A imagem sem `Info-dmi.txt` legível é recusada do mesmo jeito, dizendo que ela não diz de qual computador saiu e por isso não restaura em nenhum. Verificar continua livre: `arca verify`, com ou sem `--completo`, não nomeia disco e vale para a imagem de qualquer computador.

#### Exemplo real — 23/08/2026

*Tudo até a confirmação é execução real. As linhas depois dela são reprodução determinística do que o código monta: a sessão que as imprimiu morreu no reinício que ela mesma disparou, e o `arca.log` que teria o registro mora no `C:` — que a restauração substituiu.*

```
> arca restore

Dispositivo ARCA: ARCAVAULT (E:) · 125 GB livres

  Desarmando receita anterior ..... ok · ja estava inerte · R:\boot\grub\grub.cfg

Imagens em ARCAVAULT:
  [1] 2026-08-21_WindowsCompleto   21/08 · 36,2 GB · aprovada
  [2] 2026-08-22_Apps              22/08 · 39,7 GB · aprovada
  [3] ARCA-TESTE-03                22/08 · 32,9 GB · aprovada

Qual restaurar? 2

  Imagem escolhida ................ 2026-08-22_Apps
  Origem da imagem ................ KINGSTON SNV3S500G · nvme0n1 · 976773168 setores de 512 B · 465,8 GB
  Destino ......................... KINGSTON SNV3S500G · disco 0 do Windows · nvme0n1 · 976773168 setores de 512 B · 465,8 GB
  Cabe (R-7) ...................... ok · o destino tem exatamente o tamanho da origem
  Conferido contra a imagem ....... ok · `disk`, `nvme0n1-gpt.sgdisk` e `blkdev.list`
  Imagem criada por ............... /usr/sbin/ocs-sr -q2 -j2 -z9p -i 4096 -gm -sfsck -senc -batch -p true savedisk 2026-08-22_Apps nvme0n1

ATENCAO: a restauracao APAGA o disco de destino.
Tudo que estiver nele sera perdido.

Digite o nome da imagem para confirmar: 2026-08-22_Apps

  Entrada de firmware ............. ARCA · {f4057bd0-…} · partition=R:
  Receita armada .................. ok · R:\boot\grub\grub.cfg
  Boot unico ...................... ok · relido no bcdedit · {f4057bd0-…}
  Selo do job ..................... <16 digitos hexadecimais>
  Desfecho esperado em ............ E:\ARCA-LOGS\restauracao-2026-08-22_Apps\arca-fim.txt

O computador vai reiniciar agora.

O QUE VOCE VAI VER, e nada disso e erro:
  1. o menu do Clonezilla, com onze linhas, PARADO POR 30 SEGUNDOS.
     Ele aparece sempre, e a entrada do ARCA ja esta escolhida.
  2. a tela enchendo de texto enquanto o sistema carrega para a memoria.
  3. so entao a operacao comeca — e ate ai nao ha nada a colher.

NAO DESLIGUE NESSA ESPERA. Desligar antes do passo 3 deixa o job
pendente sem desfecho nenhum, e o rastro disso e igual ao de uma
receita que o Clonezilla recusou (C-12).

AO TERMINAR o computador reinicia sozinho e volta ao Windows. Rode entao
`arca resultado`.
  Se em vez do Windows ele bootar de novo no Clonezilla, a receita ve que
  este job ja rodou, nao faz nada e desliga. Ai remova o SSD, religue, e so
  entao reconecte para `arca resultado`.

  MAS NESTE COMPUTADOR O REINICIO DO FIM VAI BOOTAR NO DISPOSITIVO, e nao no
  Windows: ele esta em PRIMEIRO na ordem permanente de boot, e com ele
  conectado todo reinicio boota nele. Isso NAO RESTAURA DE NOVO: a receita
  ve que este job ja rodou e desliga (S-7). Conte com o caminho do
  Clonezilla acima.
  O ARCA so devolve o Windows ao topo da ordem ao colher (C-13).

Reiniciando...
```

> Até 08/12/2026 (WPC-671) a restauração desligava ao terminar, e a tela da época mandava remover o SSD antes de religar, porque um reinício nessa janela restauraria de novo. Desde a trava 1 de S-7 isso não acontece mais, e a restauração reinicia sozinha e volta ao Windows ([ADR-0032](docs/adr/0032-a-receita-volta-ao-windows-menos-no-backup.md)).

> Desde 08/12/2026 (WPC-670) a mesma restauração, com os mesmos dados, sai assim. O nome do computador na lista vem da apresentação do computador ao dispositivo ([§6.2](#62-arca-sondar)), que na época desta captura ainda não existia. A tela de hoje não mostra a origem da imagem, os setores nem o que criou a imagem, e o aviso do fim muda conforme a ordem permanente lida do firmware: a última linha, sobre o reinício bootar de novo no Clonezilla, só aparece quando o dispositivo está em primeiro na ordem, como aqui:

```
> arca restore

  Dispositivo ARCA ................ E:

Imagens deste computador (WPC):
  [1] 2026-08-21_WindowsCompleto   21/08 · 36,2 GB · aprovada
  [2] 2026-08-22_Apps              22/08 · 39,7 GB · aprovada
  [3] ARCA-TESTE-03                22/08 · 32,9 GB · aprovada

Qual restaurar? 2
  Imagem .......................... 2026-08-22_Apps
  Disco de destino ................ KINGSTON SNV3S500G · 465,8 GB

O disco de destino sera APAGADO: tudo que estiver nele se perde.

Digite o nome da imagem para confirmar: 2026-08-22_Apps

  Entrada de boot ................. ok
  Receita armada .................. ok
  Boot unico ...................... ok

O computador vai reiniciar agora.
O menu do Clonezilla espera 30 segundos e depois carrega: NAO DESLIGUE.

AO TERMINAR, o computador reinicia sozinho. No Windows, rode: arca resultado
Se o Clonezilla voltar, ele desliga sem refazer nada.
Nesse caso, remova o dispositivo e religue.

Neste computador ele volta ao Clonezilla ao terminar: NAO restaura de novo.
```

> **A tela de 23/08/2026 mostrava os dois discos em setores, e não só em GB.** Era a comparação de R-7 impressa em vez de resumida: quem está prestes a apagar um disco tem de poder refazer a conta — e os dois números saírem da **mesma régua** é o achado que custou a etapa. Desde a WPC-670 a tela mostra só o disco e o tamanho; a comparação continua sendo feita, e a recusa diz os dois tamanhos quando eles não batem.

#### O que a restauração faz com a ordem permanente

Uma restauração **devolve a ordem permanente que está dentro da imagem** — o BCD mora na partição EFI, e ela é restaurada junto. Depois de uma restauração, a ordem permanente é a de quando o backup foi feito. Por isso o `arca resultado` põe o `{bootmgr}` de volta no topo ao colher.

#### E se o Windows não bootar mais?

O dispositivo é autocontido: boote nele pelo menu de boot do firmware (F12, ou a tecla da sua placa) e use o menu do Clonezilla à mão. Todas as imagens estão ali dentro, e o `arca.exe` também.

---

### 6.8 `arca status`

Diagnóstico completo: dispositivo, imagens, entrada de firmware, ordem permanente e job pendente. **Só lê**, a não ser para colher o job que outro computador deixou sem colher e para devolver a ordem permanente que este computador deve ([§6.4](#o-job-que-ficou-sem-colher-noutro-computador)).

#### Sintaxe

```powershell
arca status
```

#### Exemplo real — 24/08/2026

```
> arca status

Dispositivo ARCA
  ARCAVAULT ....................... D: · NTFS · 236,9 GB
  ARCABOOT ........................ R: · FAT32 · 1,6 GB

Imagens em ARCAVAULT:
  2026-08-21_WindowsCompleto   21/08 · 36,2 GB · aprovada
  2026-08-22_Apps              22/08 · 39,7 GB · aprovada
  ARCA-TESTE-03                22/08 · 32,9 GB · aprovada

125 GB livres

Entrada de firmware
  Descricao ....................... ARCA
  Identificador ................... {f4057bd3-65a4-11f1-b0f1-aa4ed9bd2b34}
  Aponta para ..................... partition=R: · o ARCABOOT deste dispositivo
  Carrega ......................... \EFI\boot\bootx64.efi
  Ordem de boot ................... dispositivo em 2o de 5 · `Windows Boot Manager` vem antes

Ultimo job, ja colhido
  Boot unico ...................... nao armado
  Estado no ARCABOOT .............. verificacao `2026-08-22_Apps` · ja colhido, nada esperando
  Selo ............................ b668820c0a23ab5f
  Disco alvo ...................... nenhum · `verificacao` lê a imagem, e nao um disco
  Armado em ....................... 2026-08-24T16:28:48-03:00 · informativo, nunca comparado

  Este job ja foi colhido: o `arca resultado` leu o desfecho dele e disse
  o que era. O `estado.json` fica no dispositivo de proposito — e o unico
  registro que liga este selo a este nome, e o ARCA nao apaga nada (B-10).
```

> Desde 08/12/2026 (WPC-670) o mesmo `arca status`, com os mesmos dados, sai assim. A entrada de firmware vira `Boot deste computador`, e saem o identificador, o que ela carrega, o selo, o disco alvo, o momento do armar e o parágrafo final sobre o `estado.json`; o job vira duas linhas:

```
> arca status

Dispositivo ARCA
  ARCAVAULT ....................... D: · NTFS · 236,9 GB
  ARCABOOT ........................ R: · FAT32 · 1,6 GB

Imagens em ARCAVAULT:

WPC (este computador):
  2026-08-21_WindowsCompleto   21/08 · 36,2 GB · aprovada
  2026-08-22_Apps              22/08 · 39,7 GB · aprovada
  ARCA-TESTE-03                22/08 · 32,9 GB · aprovada

125 GB livres

Boot deste computador
  Entrada de boot ................. ARCA · aponta para este dispositivo
  Ordem de boot ................... ok · `Windows Boot Manager` em primeiro

Job
  Boot unico ...................... nao armado
  Ultimo job ...................... verificacao `2026-08-22_Apps` · ja colhido
```

Com o `ARCABOOT` renomeado (C-16, ver [Dar nome a um dispositivo](#dar-nome-a-um-dispositivo)), a segunda linha do bloco `Dispositivo ARCA` mostra o nome no lugar do papel, do jeito que o Explorer o mostra:

```
Dispositivo ARCA
  ARCAVAULT ....................... D: · NTFS · 236,9 GB
  ARCA-CASA ....................... R: · FAT32 · 1,6 GB
```

Só essa linha muda.

#### As três leituras que ele faz

| Bloco | De onde vem |
|---|---|
| Dispositivo e imagens | Enumeração de volumes por rótulo + listagem de diretórios |
| Entrada de firmware e ordem permanente | `bcdedit /enum firmware`, parseado **por valor** e nunca pelo texto — que vem traduzido |
| Job | O `estado.json` do `ARCABOOT`, mais o `arca-fim.txt` se houver |

#### `Armado em` é informativo, e nunca comparado

A tela de 24/08/2026 mostrava a linha `Armado em`; desde a WPC-670 ela não aparece, e o `estado.json` continua guardando o momento. O relógio do Clonezilla lê o RTC como UTC e fica 3 h adiantado, permanentemente. **Não há relógio comum entre os dois lados do reinício** — quem liga um job ao seu desfecho é o selo, nunca o tempo. Uma trava construída sobre comparação de datas já reprovou um backup perfeito neste projeto.

#### O que a linha `Ordem de boot` não afirma

Nem toda entrada da ordem permanente diz para onde aponta. As que o firmware acrescenta sozinho no POST — `UEFI:CD/DVD Drive`, `UEFI:Removable Device`, `UEFI:Network Device` — trazem só identificador e descrição, sem `device` nem `path`.

O ARCA lia essa ausência como *"não leva ao dispositivo"*. **Desde 24/08/2026 ele lê como "não sei":** o julgamento tem **três** estados — leva, não leva, e não se sabe — e *não se sabe* não autoriza afirmação de segurança em nenhuma tela. Na tela, o "não sei" aparece como `Ordem de boot ... incerta`, seguido de `Ao religar, remova o dispositivo para ter certeza de que o Windows sobe.`

---

### 6.9 `arca desarmar`

Devolve o dispositivo ao estado inerte: tira a receita do `grub.cfg`, devolve o `set default` e limpa a marca de boot único.

#### Sintaxe

```powershell
arca desarmar [--dry-run]
```

#### Ele não substitui o desarmar automático

Desarmar continua sendo o **primeiro passo, incondicional**, de todo comando que arma — não é algo que você precise lembrar de fazer. O comando existe para o caso em que **o boot não aconteceu**: o dispositivo ficou armado e não há nada a colher. É também a única forma de exercitar a idempotência do desarmar sem armar.

#### Saída — dispositivo que já estava inerte

```
Nada estava armado. O dispositivo continua inerte.
```

#### Saída — dispositivo armado

```
Dispositivo desarmado.
```

E o ensaio, que diz o que faria e não escreve:

```
Ensaio: o dispositivo em R: seria desarmado. Nada foi alterado.
```

> **Até 08/12/2026 (WPC-670) a frase final dizia o que de fato havia, e não só que havia algo; hoje a tela diz só `Dispositivo desarmado.`, e o que foi desfeito, peça por peça, fica no `arca.log`.** A razão de o `arca.log` guardar a distinção continua a mesma: com o `grub.cfg` que o Clonezilla entrega — `set default="0"`, apontando por posição, sem nenhum `menuentry` do ARCA — dizer "havia receita armada" seria falso: **havia um `set default` que armaria sozinho na próxima inserção**, que é um problema diferente e merece ser nomeado.

#### Ele funciona mesmo com o `estado.json` ilegível

`arca desarmar` **não consulta estado nenhum**. É por isso que ele é a saída recomendada quando o `estado.json` não pode ser lido: o dispositivo pode estar armado, e este comando o desarma sem precisar saber qual job era.

---

### 6.10 `arca clean`

**Tira do disco do Windows a sobra de outro sistema** que fazia o `arca backup` recusar (WPC-673): um boot único que roda `wipefs`, sonda o disco de novo e volta ao Windows. É a quinta operação, e a **segunda que grava no disco do computador** — a primeira é a restauração ([ADR-0033](docs/adr/0033-a-limpeza-e-a-segunda-operacao-que-grava-no-disco.md)). O que a faz pequena: ela apaga **16 bytes, num ponto só**, e a tabela de partição e os arquivos ficam onde estão.

#### Sintaxe

```powershell
arca clean [--dry-run]
```

**Não aceita argumento nenhum**, como o `sondar`. O disco e a sobra saem da sondagem **deste computador**, e não de quem digita: `nvme0n1` é um nome do Linux, e no Windows não há contra o que conferi-lo.

#### Por que ele existe

Em 07/12/2026, no notebook `CARR`, a sondagem mostrou `zfs_member` na linha do disco inteiro `nvme0n1`, deixado por um Linux de antes do Windows. Com ela o Clonezilla parou duas vezes pedindo Enter, e a imagem saiu reprovada. À mão, no terminal do Clonezilla 3.3.5-3:

```bash
sudo wipefs --all --types zfs_member /dev/nvme0n1
```

O `wipefs` apagou 16 bytes no deslocamento `0x3b9e604000`, a tabela de partição ficou, o Windows subiu, um novo `arca sondar` mostrou o disco sem sobra e o backup seguinte saiu **APROVADA** (`CARR_SEM_MARCA`, 33,2 GB). O `arca clean` faz o mesmo pela receita.

**Nunca `--all` sem `--types`.** O `--all` sozinho apagaria também a GPT, a cópia dela no fim do disco e o MBR de proteção — as três linhas que sobraram no `CARR` depois do comando medido. Há um teste que cobra isso na string da receita.

#### O que ela recusa antes da pergunta

A de sempre, de todo comando que arma (**C-10**), o computador que não foi apresentado ao dispositivo (mesma recusa do `backup`, que manda rodar `arca sondar`) e **três que são desta operação** (LP-2). Todas acontecem depois do cabeçalho e do desarme, **antes** da confirmação, e valem também no `--dry-run`. Nada é armado.

```
erro: nao ha lista de discos deste computador no dispositivo. Rode: arca sondar
erro: o disco nvme0n1 nao tem sobra de outro sistema: nao ha o que tirar. Nada foi armado
erro: o disco nvme0n1 tem uma sobra de outro sistema (ext4), e o ARCA so sabe tirar zfs_member. Nada foi armado
```

- **Sem lista de discos deste computador.** A sobra que se tira é a que a lista de **agora** mostra, e sem sondagem não há lista. Imagem antiga **não serve** de fonte aqui: ela descreve o disco de quando o backup foi feito, e foi uma imagem reprovada por esta sobra que trouxe o caso à tona.
- **Sem sobra.** É o caso de todo disco com tabela de partição na linha dele.
- **Outra sobra que não `zfs_member`.** É a única que foi medida. O `--types` da receita não alcançaria outra, e o `wipefs` sairia com êxito sem ter apagado nada.

Um disco que não se deixa nomear (o modelo não casa, ou casa com dois) cai na recusa de sempre, `o disco de origem nao foi identificado`.

#### O que aparece na tela

```
  Disco ........................... nvme0n1 · KINGSTON SNV3S500G
  Sobra de outro sistema .......... zfs_member · no disco inteiro
  Lista de discos ................. sondagem de 07/12 20:51

O Clonezilla apaga so a sobra (zfs_member) do disco nvme0n1.
A tabela de particao e os arquivos nao sao tocados.
O computador reinicia e volta ao Windows sozinho. Salve o que estiver aberto.

Digite o nome do disco para confirmar: 
```

*(o exemplo usa o disco do `WPC`; no `CARR`, onde a sobra apareceu, o modelo é `SAMSUNG MZVLW256HEHP-000L2`, e o nome do disco é o mesmo, `nvme0n1`)*

#### A confirmação é o nome do disco

Ao contrário da sondagem, esta operação **tem alvo** — o disco que o `wipefs` recebe —, e por isso vale S-2 (LP-4): digita-se `nvme0n1`, o nome do Linux que está na tela logo acima, **por extenso**, comparação exata, uma tentativa só. `s`, o prefixo, outro disco ou uma linha em branco são recusados, e o dispositivo continua como estava.

#### O que ela deixa no dispositivo

```
E:\ARCA-LOGS\limpeza-<NÚMERO DA PLACA>\arca-fim.txt ...... ARCA_SELO=… · ARCA_CLEAN=OK · ARCA_FIM
E:\ARCA-LOGS\limpeza-<NÚMERO DA PLACA>\arca-placa.txt .... o número da placa em que deu boot
E:\ARCA-LOGS\limpeza-<NÚMERO DA PLACA>\arca-wipefs.log ... o que o wipefs disse
E:\ARCA-LOGS\sondagem-<NÚMERO DA PLACA>\blkdev.list ...... a lista NOVA, por cima da anterior
```

**A sondagem nova substitui a velha** (SD-4), e é de propósito: é ali que o `arca backup` procura o nome e a sobra do disco, então o backup seguinte passa **sem um `arca sondar` no meio**.

#### Na volta

O `arca resultado` julga pela lista nova, e **nunca pelo texto do `wipefs`**: o `--no-act` imprime a mesma frase *"were erased"* do comando de verdade, e o código de saída dele diz que ele rodou, e não o que ficou no disco. A linha `Sobra` tem três respostas, e só aparece quando a receita chegou ao miolo (desfecho `concluida` ou `falhou`):

```
> arca resultado

Limpeza
  Desfecho: concluida
  Sobra: saiu

  Desarmando dispositivo .......... ok

  Proximo passo:  arca backup <nome>
```

| Linha `Sobra` | O que diz | Conselho |
|---|---|---|
| `Sobra: saiu` | A linha do disco, na lista nova, não traz sobra | `Proximo passo:  arca backup <nome>` |
| `Sobra: nao saiu · o disco ainda tem zfs_member` | O `wipefs` saiu com zero, e a sobra continua | Aponta `ARCA-LOGS\limpeza-<placa>\arca-wipefs.log` |
| `Sobra: nao se sabe · a lista de discos nova nao mostra o disco` | O `lsblk` falhou, ou o disco não está na lista. **Ninguém olhou, e não se diz que saiu** | `Para saber se a sobra saiu, rode:  arca sondar` |
| desfecho `falhou` | O `wipefs` saiu com código diferente de zero | `O wipefs falhou. A mensagem dele esta em ARCA-LOGS\limpeza-<placa>\arca-wipefs.log` |

**O código de saída segue a sobra** (S-5), e não só o desfecho: uma limpeza `concluida` em que a sobra continua no disco (`a sobra continua no disco`), ou em que não se sabe se saiu (`nao se sabe se a sobra saiu`), sai com código `1`.

#### O que ainda não rodou em hardware

O `wipefs` rodou à mão, no `CARR`, em 07/12/2026. **Dentro de uma receita ele nunca rodou**: o `if`, o `ARCA_CLEAN=`, o `arca-wipefs.log` e o `lsblk` depois dele são código novo, e o que os prova até aqui é `recursos/ensaio-da-receita.sh`, em bash. A sobra já foi tirada do `CARR` à mão; o marco em hardware espera a conferência final do projeto, num outro HD, junto com o `reboot` do fim ([§9](#9-as-receitas-byte-a-byte)).


---

## 7. As flags globais

```
--dry-run       # imprime o que faria; nao arma e nao escreve nada
--sem-pausa     # nao segura a janela ao terminar (oculta; para scripts)
```

As duas são **globais**: valem antes ou depois do subcomando.

```powershell
arca --dry-run backup 2026-08-24_Apps      # funciona
arca backup 2026-08-24_Apps --dry-run      # idêntico
```

E as três específicas de comando:

```
--completo              # em verify: arma boot unico para o ocs-chkimg
--dispositivo <indice>  # em prepare: o disco a preparar — omitido, o comando
                        #   lista os discos e pergunta o numero
--iso <caminho>         # em prepare: instala de arquivo local
```

### `--dry-run` faz coisas diferentes em cada comando

| Comando | O que o ensaio faz |
|---|---|
| `backup`, `restore`, `verify --completo`, `sondar`, `clean` | Imprime a receita inteira e a linha exata como ela entra no `grub.cfg`. **Não desarma, não arma, não pede confirmação, não reinicia**. No `clean`, as três recusas de LP-2 valem também no ensaio |
| `prepare` | Imprime o plano de partições e **para antes da pergunta**. É a única forma de ver o plano sem executá-lo |
| `desarmar` | Diz o que reescreveria, e não escreve |
| `resultado` | Mostra o desfecho e diz o que o comando de verdade faria. **Não desarma, não devolve a ordem permanente, não encerra o job**, e sai com código zero ([§6.4](#o-ensaio-olha-e-não-mexe)) |
| `list`, `status` | O comando pedido só lê. O ensaio vale para o que roda antes dele: o job que outro computador deixou é mostrado e não é colhido, e a ordem permanente que este computador deve não é devolvida |

O selo que a receita de um ensaio carrega é **de ensaio**: dezesseis zeros, e por isso a receita não serviria. O selo de verdade nasce **ao armar**, de uma fonte de entropia do sistema.

> **`--dry-run` já mentiu uma vez neste projeto**, dizendo `ok` sobre um desarmar que não aconteceu. Hoje o ensaio diz, depois do pré-voo, `nada foi gravado, armado nem desarmado`.

### `--sem-pausa`

Sem ela, o ARCA segura a janela esperando Enter ao terminar — porque a janela que o UAC abre não é a mesma de onde o comando foi digitado, e sem a pausa a saída de um `arca list` piscaria e sumiria.

Ela é lida dos argumentos **brutos**, e não do que o `clap` entendeu: a decisão vale também quando a linha de comando foi recusada — que é exatamente quando há uma mensagem que alguém precisa ler antes de a janela sumir.

---

## 8. Workflow completo — do disco virgem ao Windows restaurado

O caminho inteiro, na ordem, com o que esperar de cada passo.

### Passo 0 — Compilar

```powershell
git clone https://github.com/carreirodev/ArcaBackup.git
cd ArcaBackup
cargo build --release
copy target\release\arca.exe C:\Ferramentas\arca.exe
```

### Passo 1 — Ver quais discos o ARCA pode preparar

```powershell
arca prepare
```

```text
  Pacote do Clonezilla ............ ok

Discos deste computador:

  [1]  disco 1   JMicron Generic      447,1 GB · USB · 1 particao (E:)

  Nao podem ser preparados:
       disco 0   KINGSTON SNV3S500G   465,8 GB · NVMe · 1 particao (C:)
                 e o disco do Windows

Qual preparar?
```

**Confira o modelo e o tamanho** — é o modelo que você vai digitar daqui a pouco. Digite o número e siga para o plano.

Um Enter vazio não escolhe nada: o comando recusa, sem tocar em disco nenhum, e você pode seguir pelo passo 2 com o índice na mão.

Se preferir descobrir o índice por fora:

```powershell
Get-Disk | Format-Table Number, FriendlyName, Size, BusType, IsSystem, IsBoot
```

```
Number FriendlyName        Size BusType IsSystem IsBoot
------ ------------        ---- ------- -------- ------
     0 KINGSTON SNV3S500G 465GB NVMe    True     True
     1 JMicron Generic    447GB USB     False    False
```

### Passo 2 — Ver o plano antes de executá-lo

```powershell
arca prepare --dispositivo 1 --dry-run
```

Leia a tela inteira. Ela diz o que existe no disco hoje, o que vai ficar no lugar, e se este computador ganha uma entrada de boot ou reaponta a que já tem. O ensaio não baixa nada: sem o pacote guardado neste PC, ele diz que o preparo de verdade vai baixar 488,6 MB antes de qualquer pergunta.

### Passo 3 — Preparar o dispositivo

```powershell
arca prepare --dispositivo 1
```

Ou `arca prepare` e o número da lista — dá no mesmo, e os dois caminhos passam pelo que vem a seguir.

O primeiro preparo de cada versão do Clonezilla começa baixando 488,6 MB no pré-voo, antes do plano, com o andamento na tela — são alguns minutos —, e guarda o pacote neste PC. Os seguintes usam o pacote guardado, sem rede. Depois do plano, responde `s` e digita o **modelo do disco**. No fim, o dispositivo está pronto e **inerte**.

> Se você já tinha outro dispositivo ARCA conectado, **desconecte um dos dois agora**. O ARCA opera um por vez.

### Passo 4 — Sondar o computador

```powershell
arca sondar
```

Aceita o nome sugerido com Enter (ou digita outro) e responde `s`. O computador reinicia, roda o `lsblk` sozinho e **volta ao Windows**. Os ~1 min 40 s medidos são de quando a sondagem ainda desligava, e não incluem o boot do Windows.

**Quando o Windows voltar**, rode:

```powershell
arca resultado
```

Agora o oráculo existe: o ARCA sabe que o disco de sistema se chama `nvme0n1` para o Linux.

> Este passo se faz **uma vez por computador em cada dispositivo**, e não só no primeiro computador. Num segundo computador, ou com um segundo dispositivo, o `arca backup` recusa com `este computador (...) ainda nao foi apresentado ao dispositivo. Rode: arca sondar` — mesmo que o `ARCAVAULT` já tenha imagens, porque as de outro computador descrevem os discos de lá. Ver o verbete **Apresentar** no [glossário](#17-glossário).

### Passo 5 — Conferir o que o backup vai fazer

```powershell
arca backup 2026-08-24_Primeiro --dry-run
```

Confira a linha `Disco de origem`: ela tem de nomear um disco (`nvme0n1 · KINGSTON SNV3S500G`, com o tamanho na linha de baixo). Se disser `por determinar`, o backup recusa e manda rodar `arca sondar`.

Se o ensaio avisar que o disco tem **uma sobra de outro sistema** (`zfs_member`), rode `arca clean` antes do backup ([§6.10](#610-arca-clean)): a sobra faria o backup recusar, e a limpeza o deixa passar sem um `arca sondar` no meio.

### Passo 6 — Fazer o backup

```powershell
arca backup 2026-08-24_Primeiro
```

Leia o pré-voo. Se algo estiver amarelo — Inicialização Rápida ligada, `chkdsk` acusando —, o ARCA diz o comando que resolve. Digite o nome da imagem por extenso.

O computador reinicia. **Não há mais nenhuma tela**: o Clonezilla monta o `ARCAVAULT`, faz o `savedisk`, roda o `ocs-chkimg` sobre a imagem que acabou de criar, escreve o desfecho e **desliga** — o backup é a operação que desliga, porque quem o arma vai embora ([ADR-0032](docs/adr/0032-a-receita-volta-ao-windows-menos-no-backup.md)).

> ⚠️ **Ao desligar, remova o dispositivo antes de religar.** O ciclo de boot pelo dispositivo põe a entrada dele na frente da ordem permanente — enquanto ele estiver conectado, todo reinício boota nele.

### Passo 7 — Colher

Religue o computador sem o dispositivo, reconecte-o e rode:

```powershell
arca resultado
```

Você lê o desfecho, o veredito, e a listagem atualizada. O dispositivo é desarmado e o Windows volta ao topo da ordem permanente.

### Passo 8 — Conferir a imagem quando quiser

```powershell
arca list                                  # o que há no dispositivo
arca verify 2026-08-24_Primeiro            # os bytes ainda são os mesmos? (~3,5 min)
arca verify 2026-08-24_Primeiro --completo # a imagem é restaurável? (reinicia e volta ao Windows)
```

### Passo 9 — Restaurar

```powershell
arca restore
```

Escolhe o número, confere o disco de destino que a tela mostra, digita o nome por extenso. O computador reinicia, restaura e **reinicia de novo sozinho, de volta ao Windows**.

> **Se em vez do Windows aparecer o Clonezilla de novo**, o firmware bootou no dispositivo no reinício do fim. Isso **não restaura de novo**: a receita vê que este job já rodou, não faz nada e desliga (trava 1 de S-7). Aí sim, remova o dispositivo, religue, e só então reconecte. O `grub.cfg` continua armado até o `arca resultado`, que é quem o desarma.

Quando o Windows voltar, rode:

```powershell
arca resultado
```

### O ciclo, resumido

```
prepare  ──▶  sondar  ──▶  resultado  ──▶  backup  ──▶  resultado  ──▶  list
   │   (uma vez por computador)                ▲                         │
   │                                           └───── repita ────────────┘
   │
   └──▶ verify [--completo]  ·  status  ·  desarmar  ·  restore ──▶ resultado
```

O `sondar` se faz **uma vez por computador em cada dispositivo**, antes do primeiro backup daquele computador naquele dispositivo.

**Toda operação que reinicia termina com um `arca resultado`.** Um job armado e não colhido aparece no `arca status` como algo esperando.

---

## 9. As receitas, byte a byte

A **receita** é a string que o Clonezilla executa sozinho no boot desatendido. Ela é gravada no `grub.cfg` a cada operação, dentro de um `menuentry` derivado do próprio `live-toram` do dispositivo.

**Ela não é um script.** É uma linha, dentro de `ocs_live_run="bash -c '...'"`, e a linha inteira tem de caber no `COMMAND_LINE_SIZE` do kernel — 2048 caracteres, dos quais 512 ficam reservados para o resto do `menuentry`. Um pipe, uma aspa, uma substituição de comando ou um caractere não-ASCII **invalidam a receita inteira** antes de qualquer gravação.

### Como ela entra no `grub.cfg`

```
locales=en_US.UTF-8 keyboard-layouts=NONE ocs_repository="dev:///LABEL=ARCAVAULT"
ocs_live_run="bash -c '<A RECEITA>'" ocs_live_batch="yes"
```

Cinco parâmetros. Note o `dev:///LABEL=ARCAVAULT` — **o destino é sempre por rótulo**, nunca por letra, `sda` ou número de série.

Os cinco parâmetros têm 1536 caracteres de orçamento (2048 menos os 512 do resto do `menuentry`). O `reboot; exit` da WPC-671 entrou nesse orçamento, e o pior caso que B-2 ainda deixa passar, o nome de imagem mais longo, cabe nas três receitas que nomeiam imagem. Quem mede é `cargo run --example orcamento_da_linha_do_kernel`.

### As duas travas, em volta de toda receita (S-7)

Toda receita tem a mesma forma: um **miolo**, que é a operação (o `ocs-sr`, o `ocs-chkimg`, o `lsblk` ou o `wipefs`), dentro de duas travas que decidem se ele roda. O que vem **depois** do miolo é o que muda de uma operação para outra: o backup cai no fim comum e desliga; a restauração, a verificação, a sondagem e a limpeza escrevem `ARCA_FIM`, esperam 20 s e **reiniciam de volta ao Windows** ([ADR-0032](docs/adr/0032-a-receita-volta-ao-windows-menos-no-backup.md)).

```bash
mkdir -p /home/partimag/ARCA-LOGS/<pasta do job>
cd /home/partimag/ARCA-LOGS/<pasta do job>
if grep -qs <selo> arca-fim.txt
then echo ARCA: este job ja rodou e nada foi feito agora. Rode arca resultado no Windows.
else
   echo ARCA_SELO=<selo> > arca-fim.txt
   dmidecode -s system-uuid > arca-placa.txt 2>&1
   if grep -qi <número da placa de quem armou> arca-placa.txt
   then <O MIOLO>
        # só restauração, verificação, sondagem e limpeza — o backup não tem estas três linhas:
        echo ARCA_FIM >> arca-fim.txt
        sleep 20
        reboot
        exit
   else
      echo ARCA_COMPUTADOR=OUTRO >> arca-fim.txt
      echo ARCA: este job foi armado noutro computador e nada foi feito neste.
   fi
   echo ARCA_FIM >> arca-fim.txt
fi
sleep 20
poweroff
```

*(quebrada em linhas para leitura — na realidade é uma linha só, com `;`, e sem os comentários)*

| Passo | Por quê |
|---|---|
| `mkdir -p` primeiro | Sem ele o primeiro `>` falha e o desfecho inteiro se perde |
| O `cd` para a pasta do job | As travas citam `arca-fim.txt` e `arca-placa.txt` pelo nome. Com o caminho inteiro, a receita de backup não cabia na linha do kernel |
| **Trava 1:** o selo já está no `arca-fim.txt` | O job já rodou, e o dispositivo continua armado porque ninguém colheu. A receita não roda de novo: nem depois de um backup, nem depois de um corte de energia no meio |
| O selo com `>` | Garante que ele seja a **primeira** linha do `arca-fim.txt` |
| O `dmidecode` | O número da placa-mãe do computador em que o dispositivo deu boot. É o mesmo número que o Windows responde, e fica gravado em `arca-placa.txt` para o `arca resultado` dizer onde foi o boot |
| **Trava 2:** a placa não é a de quem armou | O dispositivo foi levado a outro computador. Uma restauração gravaria a imagem por cima do disco errado. Um `dmidecode` que falha também cai aqui: na dúvida, nada roda |
| `ARCA_FIM` no fim | É o que separa um desfecho completo de um truncado por desligamento no meio |
| `sleep 20` | Dá tempo de o `echo` chegar ao disco antes de o `poweroff` ou o `reboot` cortar, e de quem está na frente da tela ler a linha da trava |
| `reboot; exit` depois do miolo (restauração, verificação, sondagem, limpeza) | Devolve o computador ao Windows sem ninguém ligá-lo. O `exit` é necessário porque o `reboot`, como o `poweroff`, **não interrompe o shell**: sem ele o `bash` cairia no `ARCA_FIM` comum e no `poweroff` do fim, e desligaria o computador que acabou de pedir para reiniciar |
| `poweroff` no fim comum | É onde caem o **backup** (quem o arma vai embora, e o computador desliga; [ADR-0030](docs/adr/0030-um-dispositivo-serve-a-varios-computadores.md)) e as **duas recusas**, em qualquer receita. Uma recusa que reiniciasse, num firmware que insiste no dispositivo, bootaria de novo, recusaria de novo e reiniciaria para sempre |

O miolo de cada receita é o que vem abaixo, e ele não mudou com as travas: usa os caminhos inteiros, como antes. As travas e o `cd` são código novo, e rodaram em hardware em 08/12/2026 (WPC-676): um backup com o `cd` concluiu aprovado, a trava 1 recusou um segundo boot do mesmo job, e a trava 2 recusou dois computadores que não eram o que armou. Veja o [ADR-0031](docs/adr/0031-a-receita-se-recusa-a-rodar-de-novo-ou-noutro-computador.md). O `reboot; exit` do fim da restauração, da verificação, da sondagem e da limpeza **ainda não rodou em hardware**: espera a conferência final do projeto num outro HD. O que o protege até lá é que a trava 1 já está provada, e que ela recusa e desliga se o firmware bootar o dispositivo em vez do Windows.

A receita continua escrevendo só no `ARCAVAULT`: ela **não desarma** o `grub.cfg` do `ARCABOOT` antes de reiniciar, e quem desarma continua sendo só o Windows (C-1). Foi proposto e descartado: a trava 1 já faz um boot no dispositivo depois do job recusar e desligar.

### Miolo do backup

```bash
if ocs-sr -q2 -j2 -z9p -i 4096 -gm -sfsck -senc -batch -p true savedisk <nome> <disco>
then
   echo ARCA_BACKUP=OK >> /home/partimag/ARCA-LOGS/backup-<nome>/arca-fim.txt
   if ocs-chkimg -b -or /home/partimag <nome> > /home/partimag/<nome>/arca-check.log 2>&1
   then echo ARCA_VEREDITO=APROVADA >> .../arca-check.log
   else echo ARCA_VEREDITO=REPROVADA >> .../arca-check.log
   fi
else
   echo ARCA_BACKUP=FALHOU >> .../arca-fim.txt
fi
```

| Passo | Por quê |
|---|---|
| O `savedisk` dentro de um `if` | `;` não olha código de saída |
| O `ocs-chkimg` **dentro do ramo de êxito** | Com o backup falhando, a pasta da imagem pode nem existir |
| Nada depois do miolo | O backup cai no `ARCA_FIM` e no `poweroff` do fim comum, e **desliga**: é o único que não reinicia ([ADR-0032](docs/adr/0032-a-receita-volta-ao-windows-menos-no-backup.md)) |

**As flags nunca mudam de ordem**: `-q2 -j2 -z9p -i 4096 -gm -sfsck -senc -batch -p true` é a sequência exata que rodou nos backups validados. `-batch` é o que suprime as perguntas; `-p true` é o que impede o `ocs-sr` de reiniciar antes de o `ocs-chkimg` rodar. **Nunca `-scs`** — ele pula a conferência nativa, o oposto do que se quer.

### Miolo da restauração

```bash
if ocs-sr -e1 auto -e2 -batch -j2 -k0 -iefi -p true restoredisk <nome> <disco> > /home/partimag/ARCA-LOGS/restauracao-<nome>/arca-restore.log 2>&1
then echo ARCA_RESTORE=OK >> .../arca-fim.txt
else echo ARCA_RESTORE=FALHOU >> .../arca-fim.txt
fi
```

Sem verificação: aqui não há imagem nova para conferir. O log do Clonezilla vai para dentro do `ARCA-LOGS`, no `ARCAVAULT` — **que a restauração não toca**. A imagem substitui o disco interno, e o desfecho sobrevive num disco que não estava no caminho.

Depois do miolo: `echo ARCA_FIM >> arca-fim.txt; sleep 20; reboot; exit` — o computador volta ao Windows.

### Miolo da verificação (`verify --completo`)

```bash
if ocs-chkimg -b -or /home/partimag <nome> >> /home/partimag/<nome>/arca-check.log 2>&1
then echo ARCA_VEREDITO=APROVADA >> .../arca-check.log; echo ARCA_VERIFY=OK   >> .../arca-fim.txt
else echo ARCA_VEREDITO=REPROVADA >> .../arca-check.log; echo ARCA_VERIFY=FALHOU >> .../arca-fim.txt
fi
```

Note o `>>` no `arca-check.log`, onde o backup usa `>`: lá a imagem acabou de nascer e o log não existe; aqui ele existe, e o `>` **trunca ao abrir** — um desligamento nessa janela deixaria uma imagem boa com o log em zero byte.

Depois do miolo: `echo ARCA_FIM >> arca-fim.txt; sleep 20; reboot; exit` — o computador volta ao Windows.

### Miolo da sondagem

```bash
if lsblk -i -o KNAME,NAME,SIZE,TYPE,FSTYPE,MOUNTPOINT,MODEL > /home/partimag/ARCA-LOGS/sondagem-<NÚMERO DA PLACA>/blkdev.list 2>&1
then echo ARCA_PROBE=OK >> .../arca-fim.txt
else echo ARCA_PROBE=FALHOU >> .../arca-fim.txt
fi
```

Das quatro primeiras, a única que **não chama programa nenhum do Clonezilla**, e a única cuja pasta leva o número da placa-mãe do computador, e não o nome de uma imagem. A limpeza, que veio depois, tem as duas características (e a mesma pasta por computador), mas grava no disco. O `2>&1` aponta para o próprio `blkdev.list`: falhando o `lsblk`, o arquivo fica com a mensagem dele em vez de vazio, e a próxima sessão lê **qual** flag foi recusada em vez de deduzir.

Depois do miolo: `echo ARCA_FIM >> arca-fim.txt; sleep 20; reboot; exit` — o computador volta ao Windows.

### Miolo da limpeza

```bash
if wipefs --all --types zfs_member /dev/<disco> > /home/partimag/ARCA-LOGS/limpeza-<NÚMERO DA PLACA>/arca-wipefs.log 2>&1
then echo ARCA_CLEAN=OK >> .../arca-fim.txt
else echo ARCA_CLEAN=FALHOU >> .../arca-fim.txt
fi
mkdir -p /home/partimag/ARCA-LOGS/sondagem-<NÚMERO DA PLACA>
lsblk -i -o KNAME,NAME,SIZE,TYPE,FSTYPE,MOUNTPOINT,MODEL > /home/partimag/ARCA-LOGS/sondagem-<NÚMERO DA PLACA>/blkdev.list 2>&1
```

| Passo | Por quê |
|---|---|
| `--types zfs_member`, **sempre** | O `--all` sozinho apagaria toda assinatura que o `wipefs` acha no disco: a GPT, a cópia dela e o MBR de proteção, que são as três linhas que sobraram no `CARR`. O `--types` é o que faz desta a menor gravação possível, e um teste cobra a string |
| O `wipefs` dentro de um `if` | R-5: `;` não olha código de saída |
| O `lsblk` **depois do `fi`** | Ele roda com o `wipefs` dando certo ou não: a pergunta *"a sobra está no disco agora?"* tem resposta nos dois casos, e é ela que o `arca resultado` precisa dizer |
| O `lsblk` grava na pasta da **sondagem** | Substitui o `blkdev.list` de antes (SD-4). É ali que o `arca backup` procura o nome e a sobra do disco |
| O `mkdir -p` antes dele | De rede: o `arca clean` recusa o computador sem sondagem, e a pasta já existe. Sem ele, uma pasta que faltasse faria o `>` falhar e a resposta sumir |
| O `arca-wipefs.log` | Registro, e nunca juiz. O `wipefs --no-act` escreve a mesma frase *"were erased"* do comando de verdade; quem diz o que ficou no disco é a lista nova |

Depois do miolo: `echo ARCA_FIM >> arca-fim.txt; sleep 20; reboot; exit` — o computador volta ao Windows. O texto do issue da WPC-677 dizia que desligava; a regra do ADR-0032 veio um dia depois, e a limpeza entra nela ([ADR-0033](docs/adr/0033-a-limpeza-e-a-segunda-operacao-que-grava-no-disco.md)).

**A receita inteira, byte a byte**, como o ensaio a imprime para a placa `3A8E6B41-37C9-4A05-B1F8-5C0E92D7A3B6`, o disco `nvme0n1` e um selo de exemplo — a mesma string que `recursos/ensaio-da-receita.sh` roda num bash de verdade (1295 caracteres):

```text
mkdir -p /home/partimag/ARCA-LOGS/limpeza-3A8E6B41-37C9-4A05-B1F8-5C0E92D7A3B6; cd /home/partimag/ARCA-LOGS/limpeza-3A8E6B41-37C9-4A05-B1F8-5C0E92D7A3B6; if grep -qs a3f1c9e07b2d4856 arca-fim.txt; then echo ARCA: este job ja rodou e nada foi feito agora. Rode arca resultado no Windows.; else echo ARCA_SELO=a3f1c9e07b2d4856 > arca-fim.txt; dmidecode -s system-uuid > arca-placa.txt 2>&1; if grep -qi 3A8E6B41-37C9-4A05-B1F8-5C0E92D7A3B6 arca-placa.txt; then if wipefs --all --types zfs_member /dev/nvme0n1 > /home/partimag/ARCA-LOGS/limpeza-3A8E6B41-37C9-4A05-B1F8-5C0E92D7A3B6/arca-wipefs.log 2>&1; then echo ARCA_CLEAN=OK >> /home/partimag/ARCA-LOGS/limpeza-3A8E6B41-37C9-4A05-B1F8-5C0E92D7A3B6/arca-fim.txt; else echo ARCA_CLEAN=FALHOU >> /home/partimag/ARCA-LOGS/limpeza-3A8E6B41-37C9-4A05-B1F8-5C0E92D7A3B6/arca-fim.txt; fi; mkdir -p /home/partimag/ARCA-LOGS/sondagem-3A8E6B41-37C9-4A05-B1F8-5C0E92D7A3B6; lsblk -i -o KNAME,NAME,SIZE,TYPE,FSTYPE,MOUNTPOINT,MODEL > /home/partimag/ARCA-LOGS/sondagem-3A8E6B41-37C9-4A05-B1F8-5C0E92D7A3B6/blkdev.list 2>&1; echo ARCA_FIM >> arca-fim.txt; sleep 20; reboot; exit; else echo ARCA_COMPUTADOR=OUTRO >> arca-fim.txt; echo ARCA: este job foi armado noutro computador e nada foi feito neste.; fi; echo ARCA_FIM >> arca-fim.txt; fi; sleep 20; poweroff
```

**Origem**: o `wipefs --all --types zfs_member /dev/nvme0n1` rodou à mão, no Clonezilla 3.3.5-3 do `CARR`, em 07/12/2026; o `lsblk` é o da sondagem; as travas e o `reboot; exit` são os de S-7 e do ADR-0032. O que **nunca rodou em hardware** é o `wipefs` dentro de uma receita — o `if`, o `ARCA_CLEAN=`, o `arca-wipefs.log` e o `lsblk` depois dele (ADR-0004). A linha armada inteira tem 1816 caracteres, 232 abaixo do teto de 2048 (`cargo run --example orcamento_da_linha_do_kernel`). Ela não nomeia imagem, e por isso não tem pior caso variável.

### O selo

Dezesseis dígitos hexadecimais minúsculos, gerados **ao armar** a partir de 8 bytes de entropia do sistema (`BCryptGenRandom`). Ele passa por três lugares:

```
estado.json          "selo": "7d2d2f5153625b38"
    ↓ embutido na receita
arca-fim.txt         ARCA_SELO=7d2d2f5153625b38     ← primeira linha, escrita com `>`
    ↓ lido de volta
arca resultado       compara os dois; a tela não mostra o selo, só diz se o resultado é deste job
```

Ele resolve quatro casos com um mecanismo só: desfecho de um job anterior; desfecho vindo de dentro de uma imagem antiga (**job fantasma**); desfecho ausente porque o boot nunca aconteceu; e arquivo truncado por desligamento no meio.

**Sem selo, o ARCA não arma.** Um job sem selo é um job cujo desfecho ninguém consegue reclamar.

### Ver as receitas sem armar nada

```powershell
arca backup <nome> --dry-run
arca restore <nome> --dry-run
arca verify <nome> --completo --dry-run
arca sondar --dry-run
arca clean --dry-run
```

Ou, sem dispositivo nem elevação:

```powershell
cargo run --example receita_ao_lado_da_que_rodou
```

Que imprime a receita gerada ao lado da que rodou em hardware, para comparação a olho.

---

## 10. Todos os arquivos que o ARCA lê e escreve

### No dispositivo — `ARCABOOT` (FAT32)

| Caminho | Quem escreve | Quem lê | O que é |
|---|---|---|---|
| `boot\grub\grub.cfg` | ARCA (armar/desarmar) e o pacote do Clonezilla | o grub, no boot | **A receita.** Único arquivo de que o computador depende para bootar |
| `arca\estado.json` | ARCA, ao armar e ao colher | ARCA (`resultado`, `status`) | O job: selo, operação, nome, disco, computador, momento, situação |
| `arca\arca.exe` | ARCA (`prepare`) | você, quando o Windows não boota | O próprio ARCA, fora do disco que a restauração substitui |
| `EFI\boot\bootx64.efi`, `live\` | o pacote do Clonezilla | o firmware | O ambiente de boot |

O `estado.json` é um JSON escrito e lido à mão, sem dependência nova:

```json
{
  "selo": "354da624e7fa0d21",
  "comando": "sondagem",
  "nome": "",
  "disco": "",
  "computador": "3A8E6B41-37C9-4A05-B1F8-5C0E92D7A3B6",
  "armado_em": "2026-08-24T14:56:55-03:00",
  "situacao": "colhido"
}
```

`nome` e `disco` vazios são sentinela: a sondagem não opera sobre imagem nenhuma e não nomeia disco. O `computador` é o número da placa-mãe, e toda operação o grava desde a WPC-668: é dele que sai a pasta onde o `arca status` e o `arca resultado` procuram o desfecho da sondagem e da limpeza, e é ele que diz de qual computador é o job. Um `estado.json` de antes da WPC-663, sem essa chave, não se lê, e o próximo comando que arma o reescreve.

### No dispositivo — `ARCAVAULT` (NTFS)

| Caminho | Quem escreve | O que é |
|---|---|---|
| `<nome>\` | o Clonezilla (`savedisk`) | Uma **imagem**. Nomeada por você, nunca sobrescrita |
| `<nome>\MD5SUMS` | o Clonezilla | **É o que distingue imagem de resíduo** |
| `<nome>\arca-check.log` | o `ocs-chkimg`, pela receita | O **veredito**, terminando em `ARCA_VEREDITO=` |
| `<nome>\blkdev.list` | o Clonezilla | Uma das duas fontes do **oráculo** |
| `ARCA-LOGS\backup-<nome>\arca-fim.txt` | a receita | O **desfecho** do job |
| `ARCA-LOGS\restauracao-<nome>\arca-fim.txt` | a receita | idem |
| `ARCA-LOGS\restauracao-<nome>\arca-restore.log` | o `ocs-sr`, pela receita | A saída da restauração |
| `ARCA-LOGS\verificacao-<nome>\arca-fim.txt` | a receita | idem |
| `ARCA-LOGS\sondagem-<placa>\computador.txt` | ARCA (`sondar`) | O nome do computador naquele dispositivo |
| `ARCA-LOGS\sondagem-<placa>\arca-fim.txt` | a receita | idem — uma pasta **por computador**, substituída a cada sondagem dele |
| `ARCA-LOGS\sondagem-<placa>\blkdev.list` | o `lsblk`, pela receita da sondagem **ou da limpeza** | A outra fonte do **oráculo**, só para este computador. A da limpeza substitui a da sondagem |
| `ARCA-LOGS\limpeza-<placa>\arca-fim.txt` | a receita | idem — uma pasta **por computador**, como a da sondagem |
| `ARCA-LOGS\limpeza-<placa>\arca-wipefs.log` | o `wipefs`, pela receita | O que ele disse: registro para quem investiga, e nunca o juiz da limpeza |
| `ARCA-LOGS\<pasta do job>\arca-placa.txt` | o `dmidecode`, pela receita | O número da placa-mãe do computador em que a receita deu boot (S-7). É dele que o `arca resultado` tira o nome do computador quando a receita se recusa |
| `clonezilla-live-*.zip` | ARCA (`prepare`) | Cópia do pacote, para o dispositivo se reconstruir sozinho |

**Cada operação escreve numa pasta de log própria**, e o motivo é concreto: toda receita começa truncando o próprio `arca-fim.txt`, e duas operações que dividissem a pasta apagariam o desfecho uma da outra.

### No `C:` — e ele não sobrevive a uma restauração

| Caminho | O que é |
|---|---|
| `%LOCALAPPDATA%\ARCA\arca.log` | O registro local. **Descartável** |
| `%LOCALAPPDATA%\ARCA\arca.log.anterior` | A geração anterior, rotacionada a 1 MB |
| `%LOCALAPPDATA%\ARCA\clonezilla-live-3.3.5-3-amd64.zip` | O **pacote guardado** do `arca prepare`: o zip do Clonezilla, que só existe com este nome depois de passar no SHA256 e é conferido de novo a cada uso (PR-7). Vem do download do pré-voo ou de um `--iso` que passou no SHA256, copiado para cá (PR-2). Uma restauração o leva embora, e isso custa um download, ou um `--iso` |
| `%LOCALAPPDATA%\ARCA\clonezilla-live-3.3.5-3-amd64.zip.parcial` | O download em andamento, que a próxima execução retoma. Fica depois de um download interrompido. É também por onde passa a cópia do `--iso`, conferida antes de virar o pacote guardado. O que chegou e não bateu com o SHA256 é zerado na hora, e a próxima execução baixa do zero |

O registro anota a linha de comando **bruta** de cada invocação — que é o que denuncia um argumento perdido na elevação. Trecho real do `arca.log` de 22/08/2026, preservado em `recursos/capturas/arca-log-windows-2026-08-23-pos-restauracao.txt` (a palavra `suposto` é daquela versão do código, de antes de o oráculo do §4.5 existir):

```
2026-08-22 15:42:24.995 INFO  [16744] arca 0.1.0 · elevado=sim · linha=["backup", "2026-08-22_Apps", "--dry-run", "--sem-pausa"]
2026-08-22 15:42:24.996 INFO  [16744] comando `backup` (ensaio)
2026-08-22 15:42:24.996 INFO  [16744] ensaio de backup `2026-08-22_Apps` · disco nvme0n1 (suposto) · receita de 813 caracteres · validada por C-2
```

Desde 10/12/2026 a primeira linha de cada invocação traz a versão com o carimbo do commit, a mesma do `arca --version`: `arca <versao> (<commit> <data>) · elevado=sim · …`, ou com `, arvore suja` dentro dos parênteses quando o binário foi compilado de uma árvore com mudanças. É o que diz se quem rodou foi o binário do `C:` ou o do `ARCABOOT`.

Nenhuma falha de escrita no registro interrompe uma operação: perder o registro é ruim, parar um backup por causa dele seria pior. Sem `%LOCALAPPDATA%`, ele cai no diretório temporário, e o pacote guardado vai junto. Com o pacote guardado é diferente: sem onde guardá-lo, o `arca prepare` sem `--iso` recusa no pré-voo, com o disco intacto.

### O que o ARCA nunca escreve

- **Nunca o disco em acesso raw.** Nenhuma assinatura das portas entrega um handle de dispositivo, um caminho de dispositivo bruto ou um deslocamento em setores. O que elas oferecem é metadado — rótulo, tamanho, modelo, espaço livre — e conversa com ferramentas do próprio Windows. Há um teste de arquitetura que cobra isso a cada build.
- **Nunca apaga nada.** Nem imagem, nem resíduo, nem `estado.json`, nem log do dispositivo. A única exceção é o `arca prepare`, que apaga o disco inteiro que você nomeou e confirmou por escrito. O registro local do `C:` é descartável e guarda duas gerações: ao passar de 1 MB, o `arca.log` vira `arca.log.anterior`, por cima do que estava ali.
- **Nunca grava no disco do computador por conta própria.** Quem grava é o Clonezilla, depois do reinício: a restauração, que reescreve o disco, e a limpeza, que apaga 16 bytes de uma sobra de outro sistema (`wipefs --types zfs_member`, [ADR-0033](docs/adr/0033-a-limpeza-e-a-segunda-operacao-que-grava-no-disco.md)). A tabela de partição e os arquivos não são tocados pela limpeza.

---

## 11. Códigos de saída

| Código | Quando |
|---|---|
| `0` | Sucesso |
| `1` | Falha — infraestrutura, recusa de pré-voo, desfecho ruim, imagem reprovada |
| `2` | Uso incorreto: linha de comando recusada pelo `clap`, **nome de imagem inválido**, elevação recusada |

O `2` separa *"você digitou um nome inválido"* de *"alguma coisa falhou"* — é o mesmo código que o `clap` usa para uso incorreto.

**Um desfecho ruim sai com código diferente de zero depois de a tela inteira ter sido impressa.** Quem chama o ARCA de um script não pode ler uma imagem reprovada, ou um backup truncado, como êxito. Na limpeza vale o mesmo: um `wipefs` que saiu com zero, mas deixou a sobra no disco — ou cuja sondagem de depois não mostra o disco —, sai com código `1`.

```powershell
arca resultado --sem-pausa
if ($LASTEXITCODE -ne 0) { Write-Host "o backup nao ficou bom" }
```

Quando o ARCA se relança elevado, o código do processo elevado é propagado. O que não cabe num byte vira `1`, **nunca `0`** — as terminações anormais do Windows são códigos negativos, e reduzi-las a zero diria "deu certo" sobre um processo que morreu no meio.

---

## 12. Quando dá errado — diagnóstico e recuperação

### `nenhum dispositivo ARCA encontrado`

```
erro: nenhum dispositivo ARCA encontrado. Conecte-o; se ja esta conectado, desbloqueie o BitLocker ou espere montar
```

**Duas causas, e a mensagem nomeia as duas.** Um volume que existe mas não responde à consulta some da enumeração do mesmo jeito que um dispositivo desconectado. Espere alguns segundos e tente de novo; confira no Explorador se o volume aparece.

### `ha 2 dispositivos ARCA conectados (D:, E:)`

Desconecte um dos dois. Se você acabou de rodar `arca prepare`, são o novo e o de antes.

Quando algum `ARCABOOT` tem nome (C-16), a mensagem mostra no lugar das letras os volumes de boot, como `R: ARCA-CASA, S: ARCABOOT`. É por eles que se sabe qual dos dois desconectar.

A mesma mensagem vale para dois volumes de boot na mesa, com nomes iguais ou diferentes: `ha 2 dispositivos ARCA conectados (R: ARCA-CASA, S: ARCA-ESCRIT)`. Um exemplo é um pendrive qualquer rotulado `ARCA-...` conectado ao lado do dispositivo. Desconecte o que não for o dispositivo que você quer usar (C-10, C-16).

### `o volume ARCAVAULT nao tem letra`

Atribua uma no Gerenciamento de Disco. Sem letra não há caminho por onde lê-lo do lado Windows.

### `o dispositivo conectado nao tem a particao ARCABOOT`

O `ARCAVAULT` está conectado, e nenhum volume tem o rótulo `ARCABOOT` nem a forma `ARCA-<texto>` (C-16). O caso comum é o volume de boot do dispositivo renomeado fora dessa forma: sem o hífen, como `ARCACASA`, ou com outro nome qualquer ([Dar nome a um dispositivo](#dar-nome-a-um-dispositivo)). Sem ele não há onde gravar a receita nem o `estado.json`, e todo comando que arma, desarma ou colhe recusa aqui, antes de mexer em qualquer coisa. O `arca list` segue, porque só lê o `ARCAVAULT`, mas antes da lista saem duas linhas com esta mesma frase, `Nao deu para conferir o job de outro computador: ...` e `Nao deu para corrigir a ordem de boot: ...`: a colheita que roda antes de todo comando também procura o `ARCABOOT`.

No Explorador, renomeie o volume FAT32 do dispositivo, o de 1,6 GB, para `ARCABOOT` ou para `ARCA-` seguido de até 6 caracteres, e rode de novo.

### `o ARCAVAULT (D:) e o ARCABOOT (R:) estao em discos diferentes`

```
erro: o ARCAVAULT (D:) e o ARCABOOT (R:) estao em discos diferentes. Deixe conectado so o dispositivo ARCA
```

Cada rótulo aparece uma vez, mas em discos físicos diferentes, como dois dispositivos meio prontos na mesa: um com o `ARCAVAULT`, o outro com o volume de boot. A receita e o `estado.json` iriam para um, as imagens estão no outro, e a colheita procuraria o desfecho no lugar errado (C-10). A recusa é de todo comando que arma, vem antes da pergunta e vale também no `--dry-run`. Nada foi armado. Desconecte o que não for o dispositivo que você quer usar e rode de novo.

### `este computador (...) ainda nao foi apresentado ao dispositivo`

O dispositivo não conhece o computador em que está conectado. Rode `arca sondar` nele: o comando pergunta o nome do computador, cria a entrada `ARCA` no firmware se ela faltar e reinicia para descobrir os discos, voltando ao Windows sozinho no fim. Não apaga nada, e as imagens dos outros computadores ficam onde estão. Depois disso, `arca backup`, `arca restore` e `arca verify --completo` seguem.

### `este computador (...) perdeu a entrada de boot do ARCA`

O computador já foi apresentado, e o firmware dele perdeu a entrada de boot, como depois de uma atualização da placa-mãe. Aconteceu também uma vez, em 09/12/2026, sem atualização nenhuma: um dispositivo novo foi preparado neste computador, e o primeiro boot depois disso foi sem ele. Rode `arca sondar` de novo: ele cria a entrada e mantém o nome.

### `este computador nao tem a entrada de boot do ARCA`

```
erro: este computador nao tem a entrada de boot do ARCA. Rode: arca sondar (cria a entrada sem apagar nada)
```

Recusa do armar, depois da confirmação: a leitura do firmware não mostra a entrada `ARCA`, e armar não cria entrada (C-4). Quem cria é o `arca sondar`, e por isso a mensagem manda para ele, e não para o `arca prepare`, que começaria apagando as imagens. O caso comum, o firmware sem a entrada desde o começo do comando, nem chega aqui: ele é recusado antes da pergunta, com a mensagem `perdeu a entrada de boot do ARCA`, acima. Esta sai quando a entrada some entre aquela leitura e o armar. **Nada foi armado.** Rode `arca sondar`: ele cria a entrada sem apagar nada e mantém o nome do computador.

### `este computador nao pode usar o ARCA`

```
erro: este computador nao pode usar o ARCA: a placa-mae informa `03000200-0400-0500-0006-000700080009`, repetido em muitas placas: nao e numero unico
```

O ARCA reconhece o computador pelo número único da placa-mãe, que o Windows responde e o Clonezilla grava em toda imagem. Esta placa responde vazio, algo que não tem a forma de um número único, ou um número que o fabricante grava igual em muitas placas; com ele, as sondagens e as imagens deste computador se confundiriam com as de outro ([ADR-0030](docs/adr/0030-um-dispositivo-serve-a-varios-computadores.md)). **A recusa é definitiva**, e não há opção que a contorne. Ela vem antes de qualquer pergunta, no `arca sondar` e em todo comando que arma ([§6.2](#o-que-ela-recusa-antes-da-pergunta)), e nada é armado. O `arca list` e o `arca verify` sem `--completo` continuam valendo neste computador.

### `nenhum nome foi dado a este computador`

```
`ESCRITORIO` nao serve de nome: `ESCRITORIO` ja e o nome de outro computador.

Como chamar este computador neste dispositivo?: 

erro: nenhum nome foi dado a este computador. Rode de novo: arca sondar
```

O `arca sondar` pergunta como chamar o computador naquele dispositivo e oferece uma sugestão entre colchetes, que o Enter aceita. Aqui não havia sugestão, porque o nome do Windows não serve (a linha de cima diz por quê), e a resposta veio vazia. Sem nome o computador não é apresentado. **Nada foi armado**: a pergunta vem antes do `Reiniciar agora e sondar? (s/N)`. Rode `arca sondar` de novo e digite um nome que não seja o de outro computador no dispositivo: letras e dígitos sem acento, espaço, `.`, `_` e `-`, até 32 caracteres ([§6.2](#ele-apresenta-o-computador-ao-dispositivo)).

### `o nome de um computador no dispositivo nao se deixa ler`

```
erro: o nome de um computador no dispositivo nao se deixa ler (`Ó` nao vale; use letras sem acento, digitos, espaco, `.`, `_` ou `-`). Corrija D:\ARCA-LOGS\sondagem-7A3F2C10-58D4-11EF-9B21-BA9876543210\computador.txt: o nome numa linha so, sem acento
```

O nome de cada computador apresentado mora num `computador.txt`, na pasta da sondagem dele, e só o `arca sondar` o escreve. Este foi editado à mão, e ganhou um acento, uma segunda linha ou mais de 32 caracteres, ou ficou vazio. O ARCA não pula o arquivo: pulá-lo deixaria aquele nome livre para outro computador. Recusam o `arca sondar`, os comandos que armam e o `arca list`, e nada é armado. Abra o arquivo no Bloco de Notas, deixe só o nome, numa linha e sem acento, salve e rode de novo.

### `o disco de origem nao foi identificado`

Rode `arca sondar`, espere o Windows voltar, e `arca resultado`. Depois disso o `arca backup` acha o disco sozinho.

Isso vale quando a mensagem termina em `Rode: arca sondar`. Quando ela diz que há dois discos do mesmo modelo, sondar não resolve:

```
erro: o disco de origem nao foi identificado: ha 2 discos `KINGSTON SNV3S500G` neste computador, e nao da para saber qual e o de origem
```

O nome que o Linux dá ao disco de origem sai da lista de discos, casado pelo modelo, e com dois discos do mesmo modelo a lista não diz qual dos dois é o do Windows. O ARCA não escolhe um deles para pôr na receita, e para esse caso não tem saída: é por isso que a mensagem não manda sondar. Nada foi armado.

### `o disco do Windows nao foi encontrado`

```
erro: o disco do Windows nao foi encontrado, e sem ele nao ha o que copiar
```

Recusa do `arca backup` e do `arca clean`, antes de desarmar e de perguntar qualquer coisa: entre os discos que o Windows listou, nenhum fora do dispositivo tem a letra do sistema, o `%SystemDrive%`, quase sempre `C:`. Sem o disco de origem o backup não tem o que clonar nem como calcular o espaço da imagem (B-4), e a limpeza não tem de que disco tirar a sobra. **O ARCA não supõe que é o disco 0**: num computador com dois discos isso daria a origem errada, e a origem é o que a receita nomeia. Nada foi armado. Confira no Gerenciamento de Disco que o disco do `C:` aparece, com a letra, e rode de novo.

### `a imagem deve ocupar cerca de ..., e o dispositivo tem ... livres`

```
erro: a imagem deve ocupar cerca de 47,7 GB, e o dispositivo tem 12,3 GB livres. Libere espaco apagando imagens antigas a mao
```

Recusa do `arca backup` (B-4), depois do cabeçalho e antes da confirmação. O mínimo é o maior entre a maior imagem **deste computador** × 1,3 e o espaço em uso do disco de origem × 0,45; as imagens de outros computadores não entram na conta ([§6.3](#o-pré-voo-na-ordem-em-que-acontece)). Nada foi armado. O ARCA nunca apaga imagem (B-10): apague no Explorador as que você não quer mais, ou um resíduo, e rode de novo. O `arca list` mostra o tamanho de cada uma.

### `o disco nvme0n1 tem uma sobra de outro sistema (zfs_member)`

```
erro: o disco nvme0n1 tem uma sobra de outro sistema (zfs_member), e com ela a imagem sairia reprovada. Para tira-la, rode:  arca clean
```

A sondagem mostra um sistema de arquivos na linha do **disco inteiro**, e não numa partição: uma sobra de um sistema instalado antes do Windows atual, como o `zfs_member` que um Linux deixou num notebook em 07/12/2026. Com ela o Clonezilla trata o disco como partição, para duas vezes pedindo Enter apesar do `-batch`, não salva a tabela de partição, e a imagem sai reprovada. Por isso o `arca backup` recusa antes da confirmação, e nada é armado. O `arca resultado` da sondagem já avisa quando vê a sobra.

Rode `arca clean` ([§6.10](#610-arca-clean)): ele tira essa sobra — só o `zfs_member` — pelo Clonezilla, sonda o disco de novo e volta ao Windows. Com a linha do disco limpa, o `arca backup` segue, **sem um `arca sondar` no meio**.

Quando a sobra é **outra** (`ext4`, por exemplo), a mensagem termina em `Tire-a fora do ARCA e rode:  arca sondar`: o ARCA só sabe tirar o `zfs_member`, e `arca clean` recusaria. Tire-a fora do ARCA e rode `arca sondar` de novo.

### `nao ha lista de discos deste computador no dispositivo. Rode: arca sondar`

Recusa do `arca clean` (LP-2), no computador que já foi apresentado ao dispositivo e cuja sondagem não deixou `blkdev.list`. A sobra que ele tira é a que a lista de **agora** mostra, e uma imagem antiga não vale no lugar dela: descreve o disco de quando o backup foi feito. Rode `arca sondar`, espere o Windows voltar, e rode `arca clean` de novo. Nada foi armado.

### `o disco nvme0n1 nao tem sobra de outro sistema: nao ha o que tirar. Nada foi armado`

Recusa do `arca clean` (LP-2): a linha do disco inteiro, na sondagem deste computador, não traz sobra nenhuma — é o caso de todo disco com tabela de partição —, ou ela já foi tirada. Nada foi armado. Se a sondagem é de antes de alguém mexer no disco, rode `arca sondar` para uma lista nova.

Quando a sobra existe, mas **não é** `zfs_member`, a recusa é outra: `o disco nvme0n1 tem uma sobra de outro sistema (ext4), e o ARCA so sabe tirar zfs_member. Nada foi armado`. Só essa foi medida, e o `--types` da receita não alcançaria outra.

### `Sobra: nao saiu` e `Sobra: nao se sabe` depois de um `arca clean`

O `arca resultado` julga pela lista de discos que a própria receita gravou depois do `wipefs`, e o comando sai com código `1` nos dois casos. `nao saiu · o disco ainda tem zfs_member`: o `wipefs` saiu com zero e a sobra continua — o que ele disse está em `ARCA-LOGS\limpeza-<placa>\arca-wipefs.log`. `nao se sabe`: o `lsblk` falhou ou o disco não está na lista, e ninguém olhou; rode `arca sondar` para saber. Se o desfecho for `falhou`, o `wipefs` saiu com código diferente de zero e o mesmo arquivo traz a mensagem dele.

### `o job gravado no dispositivo nao se deixa ler`

```
erro: o job gravado no dispositivo nao se deixa ler: <motivo>. O dispositivo pode estar armado. Rode: arca desarmar
```

Isso **não** quer dizer que não há job: o dispositivo pode estar armado, e o que dizia qual job era este se perdeu.

1. `arca status` — para ver se há boot único armado.
2. `arca desarmar` — ele **não consulta estado nenhum**, e por isso funciona justamente aqui.

O ARCA não apaga o arquivo.

### `O computador nao reiniciou, e o backup ficou armado para o proximo reinicio`

A frase troca o nome da operação (`a restauracao ficou armada`, `a verificacao ficou armada`, `o dispositivo ficou armado`, na sondagem e na limpeza), e vem antes do `erro:` do próprio `shutdown`, como `shutdown recusou (codigo 5): Acesso negado.`, na ordem do [exemplo do `arca backup`](#se-o-reinício-falhar). O `shutdown` falhou depois de o dispositivo já estar armado. **O próximo reinício, venha de onde vier, boota no dispositivo e roda a receita.** Para desfazer:

```powershell
arca desarmar
```

### O boot não aconteceu: `arca resultado` diz que não há desfecho

```
Backup 2026-12-08_Apps
  Desfecho: o Clonezilla nao rodou
  ...
  Rode o comando de novo. Se o computador tinha voltado direto ao Windows,
  antes faca uma vez um boot pelo dispositivo, a mao: reinicie, aperte a
  tecla do menu de boot (F8, F11 ou F12), escolha o dispositivo, espere o
  menu do Clonezilla e desligue.
erro: a operacao nao deu certo
```

**São três causas, e o ARCA não escolhe uma — nem as lista na tela, que diz só o que fazer.** O que investigar:

- O computador voltou direto para o Windows, no tempo de um reinício normal? O firmware ignorou o boot único, mesmo com a entrada conferida. Aconteceu em 06/12/2026 com dois dispositivos, e o `arca status` não mostrava nada de errado. Faça um boot pelo dispositivo uma vez, à mão, pelo menu de boot do firmware (F8, F11 ou F12, conforme a placa): espere o menu do Clonezilla, desligue e arme de novo. Mexer na ordem permanente não reproduziu o problema, e por isso o ARCA não tem o que conferir antes de reiniciar (WPC-661).
- O dispositivo estava conectado no momento do reinício?
- A entrada de firmware ainda aponta para o `ARCABOOT` deste dispositivo? (`arca status`)
- O `grub.cfg` do dispositivo ainda tem a receita? Se o Clonezilla abriu o menu e alguém desligou o computador, o dispositivo continua armado.

O comando desarma e encerra o job de qualquer forma — ausência de desfecho é um veredito.

### `o boot unico continua armado`

O `bcdedit` respondeu "êxito" sem ter feito nada — é o modo de falha medido desde o começo deste projeto, e é por isso que **toda escrita no firmware é conferida com uma releitura**. Rode `arca status` e confira o firmware antes de reiniciar.

### `o boot unico nao foi armado` e `o boot unico ficou apontando para ...`

```
erro: o boot unico nao foi armado, e o computador nao foi reiniciado. Rode: arca desarmar
```

```
erro: o boot unico ficou apontando para `UEFI:CD/DVD Drive`, e nao para o ARCA. O computador nao foi reiniciado. Rode: arca desarmar
```

As duas vêm da última das três gravações do armar, a marca de boot único, conferida por releitura (C-3), depois da confirmação. Quando elas aparecem, o `estado.json` e a receita no `grub.cfg` **já foram gravados**, e o ARCA não reinicia: reiniciar sem saber se armou é o que a releitura existe para impedir.

Na primeira, a releitura não mostra a marca, ou mostra uma que aponta para outra entrada. Na segunda, a marca pegou, e o identificador dela deixou de nomear a entrada `ARCA`: ele nomeia uma posição na memória do firmware, e o firmware a reescreve, como foi medido em 25/08/2026 ([ADR-0025](docs/adr/0025-o-arca-particiona-em-gpt.md)). Aí a marca **está lá**, e o próximo reinício iria para a outra entrada.

Rode `arca desarmar` antes de reiniciar: ele tira a receita do `grub.cfg` e a marca do firmware. Depois, rode o comando de novo.

### `a ordem de boot do computador mudou ao armar`, e as outras duas

As escritas do ARCA no firmware releem a ordem permanente e a comparam com a de antes, porque nenhuma delas tem por que mexer nela (C-5). Quando a ordem mudou, a mensagem diz em qual escrita:

```
erro: a ordem de boot do computador mudou ao armar, e o computador nao foi reiniciado. O dispositivo ficou armado. Rode: arca desarmar
```

**É a que pede pressa.** O `grub.cfg` já tem a receita e o boot único já foi pedido: o próximo reinício roda a operação, que pode ser uma restauração. Rode `arca desarmar` antes de reiniciar.

```
erro: a ordem de boot do computador mudou ao criar a entrada de boot do ARCA. Nada foi armado. Confira com: arca status
```

Sai do `arca prepare` e do `arca sondar`, ao tirar da ordem a entrada que o `bcdedit` acabou de criar: uma entrada que estava na ordem no começo do comando não está mais nela.

```
erro: a ordem de boot do computador mudou durante o desarmar. Confira com: arca status
```

Sai de todo comando que desarma. Até 10/12/2026 este era o texto das três (WPC-698).

Nos três casos o `arca status` mostra a ordem de agora, e a de antes fica no `arca.log`. O ARCA não refaz a ordem de antes (ADR-0009).

### `a entrada de boot do ARCA nao saiu da ordem de boot`

```
erro: a entrada de boot do ARCA nao saiu da ordem de boot. Remova o dispositivo antes de religar e rode o comando de novo
```

O `arca prepare` e o `arca sondar` tiram da ordem permanente a entrada que acabaram de criar, e o `prepare` também a que reusa, porque o `bcdedit /copy` a põe lá sozinho ([ADR-0017](docs/adr/0017-a-entrada-de-firmware-nasce-de-uma-copia-do-bootmgr.md)). A releitura mostrou a entrada ainda lá. Deixá-la seria acrescentar um caminho permanente para bootar no dispositivo, o que C-5 proíbe, e é por isso que a tela manda tirar o dispositivo antes de religar. Sai do `arca prepare`, no passo 11, e do `arca sondar`, quando ele cria a entrada, depois do `s`. **Nada foi armado**; no `prepare`, o disco já foi apagado e o Clonezilla já está instalado. O `arca status` mostra onde a entrada ficou na ordem.

### `o Windows nao voltou para o topo da ordem de boot`

```
erro: o Windows nao voltou para o topo da ordem de boot. Remova o dispositivo antes de religar
```

Ao colher, o ARCA põe o `{bootmgr}`, o Windows, no topo da ordem permanente, porque o ciclo de boot pelo dispositivo pôs a entrada dele na frente (C-13, [ADR-0013](docs/adr/0013-colher-devolve-o-bootmgr-ao-topo-da-ordem.md)). A releitura mostrou outra entrada em primeiro: o `bcdedit` respondeu êxito sem ter escrito. No `arca resultado` que colhe um job, a mensagem vem depois da tela inteira da colheita: o desfecho foi lido e o dispositivo foi desarmado, e só a ordem ficou para trás. Nos outros comandos ela sai numa linha `Nao deu para corrigir a ordem de boot: ...`, antes do que foi pedido, e o comando segue.

**Com o dispositivo conectado, o próximo religar pode bootar nele** e parar no menu do Clonezilla ([O computador passou a bootar no Clonezilla sozinho](#o-computador-passou-a-bootar-no-clonezilla-sozinho)). Remova-o antes de religar. O próximo `arca resultado` neste computador tenta de novo, e o `arca status` mostra a ordem de agora.

### `a lista de ordens de boot a devolver tem uma linha que nao se entende`

```
Nao deu para corrigir a ordem de boot: a lista de ordens de boot a devolver tem uma linha que nao se entende (`WPC`: a placa-mae informa `WPC`, que nao e um numero unico). Corrija R:\arca\ordem-a-devolver.txt: um numero de placa por linha
```

O `ordem-a-devolver.txt`, no `ARCABOOT`, guarda os computadores que ainda devem pôr o Windows de volta no topo da ordem permanente, um número de placa por linha, e só o ARCA o escreve ([§6.4](#o-job-que-ficou-sem-colher-noutro-computador)). Uma linha que não é número de placa foi escrita à mão, e o ARCA não a lê como "ninguém deve": isso deixaria o dono bootando no dispositivo. A frase sai antes do comando pedido, que segue. Na colheita do job de outro computador ela sai como `Nao deu para conferir o job de outro computador: ...`, e o job fica para o próximo comando.

Abra o arquivo, apague a linha que não é número de placa, salve e rode de novo. Se ela era de um computador que ainda deve a ordem, o `arca resultado` rodado nele a devolve.

### `a entrada de boot do ARCA nao ficou apontando para o Clonezilla` e `a entrada de boot deste computador nao aceitou apontar para o dispositivo`

A rejeição silenciosa: o `bcdedit` aceitou o comando, respondeu "êxito" e não gravou, e a releitura mostrou o valor antigo. A primeira mensagem é do caminho do carregador, e manda rodar o comando de novo. A segunda é de para onde a entrada aponta, e sai assim no fim do `arca prepare`, no `arca sondar` ao criar a entrada e em todo comando que arma:

```
erro: a entrada de boot deste computador nao aceitou apontar para o dispositivo. Nada foi armado. Use outro dispositivo
```

**A causa é desconhecida.** Foi visto em 25/08/2026, com um Kingston DataTraveler Max, que o Windows chama de disco externo (`External hard disk media`), e o mesmo pendrive foi aceito em 09/12/2026, no mesmo computador. O que mudou entre as duas datas não foi isolado. A saída é a que a tela diz: outro dispositivo.

Nos comandos que armam, esta recusa chega depois da confirmação digitada, porque só gravando e relendo se sabe. Até 09/12/2026 o ARCA recusava antes, pelo que o Windows dizia do disco (mídia removível), e essa etiqueta nunca tinha sido medida contra o `bcdedit`.

### `a entrada de boot do ARCA nao foi renomeada` e `... nao foi renomeada para ARCA`

```
erro: a entrada de boot do ARCA nao foi renomeada. Rode o comando de novo
```

```
erro: a entrada de boot `Clonezilla` nao foi renomeada para `ARCA`. Nada foi armado. Rode o comando de novo
```

A rejeição silenciosa de novo, agora no nome: o `bcdedit` respondeu êxito ao `/set ... description ARCA`, e a releitura mostrou outro nome (C-3). O nome é a identidade da entrada neste projeto: é por ele que o ARCA a acha, e não por um identificador guardado, que o firmware reescreve ([ADR-0025](docs/adr/0025-o-arca-particiona-em-gpt.md)). A primeira sai do `arca prepare`, no passo 11, com o disco já apagado, e do `arca sondar`, ao criar a entrada. A segunda sai de todo comando que arma, depois da confirmação, quando o firmware tem uma entrada chamada `Clonezilla`: o ARCA a renomeia, em vez de criar uma segunda (C-4). Nas duas, nada foi armado. Rode o comando de novo.

### `a entrada de boot do ARCA nao foi criada`

```
erro: a entrada de boot do ARCA nao foi criada. Rode o comando de novo
```

O `bcdedit /copy {bootmgr}`, que cria a entrada ([ADR-0017](docs/adr/0017-a-entrada-de-firmware-nasce-de-uma-copia-do-bootmgr.md)), respondeu sem **um** identificador de entrada: nenhum, que é ele recusando sem dizer por quê, ou mais de um, que não diz qual vale. O ARCA não escolhe, porque o errado apontaria o boot do computador para outro lugar. A resposta do `bcdedit` fica no `arca.log`. Sai do `arca prepare`, no passo 11, com o disco já apagado e o Clonezilla instalado, e do `arca sondar`, depois do `s` e antes de gravar o nome do computador. Nada foi armado. Rode o comando de novo.

### `bcdedit recusou (codigo 1): … Foi especificado um dispositivo inexistente.`

A listagem veio **inteira** e o `bcdedit` saiu com código 1 mesmo assim. Desde 27/08/2026 o ARCA lê uma listagem assim como leitura (C-15), então esta mensagem só aparece em versões anteriores — ou quando a listagem **não** veio. No `arca prepare`, quando a listagem veio com código e não há entrada do ARCA para reusar, a tela diz `as entradas de boot deste computador nao se deixaram ler (codigo 1). Nada foi apagado` e manda rodar `bcdedit /enum firmware` como administrador. A causa medida: a entrada `ARCA` da NVRAM apontando para uma partição que não existe mais, tipicamente a `ARCABOOT` de um dispositivo que o `arca prepare` acabou de apagar (`device unknown` no `bcdedit`). O conserto é apontá-la para a partição atual — `bcdedit /set {identificador-da-entrada} device partition=E:`, com a letra do `ARCABOOT`, numa janela elevada — e o `arca prepare` faz isso sozinho antes de qualquer releitura (PR-6). Ver o [ADR-0026](docs/adr/0026-a-recusa-do-bcdedit-nao-apaga-o-que-ele-listou.md).

### `as entradas de boot deste computador nao se deixaram ler (codigo 1)`

```
erro: as entradas de boot deste computador nao se deixaram ler (codigo 1). Nada foi apagado. Rode `bcdedit /enum firmware` como administrador, corrija o erro do fim da listagem e rode o comando de novo
```

O `bcdedit` listou o firmware e saiu com código de erro, e este computador não tem entrada `ARCA` para reusar. Uma listagem assim vale como leitura (C-15), mas não para criar entrada: criar uma sobre ela seria apostar que a listagem veio inteira, e a aposta errada é uma segunda entrada, que C-4 proíbe ([ADR-0026](docs/adr/0026-a-recusa-do-bcdedit-nao-apaga-o-que-ele-listou.md)). Sai do `arca prepare`, antes do ponto sem volta, e do `arca sondar`, antes da pergunta: **nada foi apagado nem armado**. O `bcdedit` está na mensagem porque é você quem tem de rodá-lo, numa janela de administrador, para ver o erro que ele dá no fim da listagem. A causa medida até aqui é uma entrada apontando para uma partição que não existe mais (ver `bcdedit recusou (codigo 1)`, acima).

### `as entradas de boot deste computador nao se deixaram ler. Antes de reiniciar, rode: arca status`

```
erro: as entradas de boot deste computador nao se deixaram ler. Antes de reiniciar, rode: arca status
```

O `bcdedit` respondeu, e a resposta não tinha o que o ARCA foi buscar: o gerenciador de boot do firmware, ou a entrada que ele acabou de escrever. Não é o `bcdedit` recusando, que sai como `bcdedit recusou (codigo N)`. O ARCA não toma "não entendi" por resposta: numa releitura, uma leitura vazia diria que a marca de boot único sumiu sem ninguém ter visto marca nenhuma (C-3).

A mensagem pode vir antes de qualquer escrita no firmware, e aí nada foi armado, ou depois de uma, sem que o ARCA saiba como ela ficou. Por isso ela manda olhar antes de reiniciar: o `arca status` mostra o boot único e a ordem permanente de agora. Na dúvida, `arca desarmar` devolve o dispositivo ao estado inerte sem precisar saber o que ficou. Se o `arca desarmar` repetir esta mensagem, desconecte o dispositivo antes de reiniciar.

### `o Windows nao gerou o selo do job`

```
erro: o Windows nao gerou o selo do job (codigo 0xc0000001). Nada foi armado. Rode o comando de novo
```

O selo é o número aleatório que liga o job ao desfecho que voltar, e vem do gerador de números aleatórios do Windows, que recusou. Sem selo não se arma (C-11): um job sem selo teria um desfecho que ninguém consegue reclamar. A recusa vem depois da confirmação e antes das três gravações do armar. Rode o comando de novo.

### `o menu de boot do dispositivo nao foi alterado` e `a receita nao pode ser montada`

```
erro: o menu de boot do dispositivo nao foi alterado: falta a linha que escolhe a entrada padrao
```

```
erro: a receita nao pode ser montada: o menu de boot do dispositivo nao tem a entrada do Clonezilla que serve de modelo
```

O `grub.cfg` do `ARCABOOT` não tem o que o ARCA procura nele: a linha `set default`, a entrada normal do Clonezilla, o fim do bloco de uma receita ou, para montar a receita, a entrada `live-toram` que serve de modelo. O ARCA só mexe no que reconhece, e não adivinha onde escrever num arquivo de que o computador depende para bootar ([ADR-0005](docs/adr/0005-o-estado-inerte-se-reconstroi-do-grub-cfg-corrente.md), [ADR-0007](docs/adr/0007-o-bloco-do-arca-deriva-do-live-toram.md)). **O arquivo não foi alterado.** Um `grub.cfg` que só o ARCA tocou não chega aqui: este foi editado fora do ARCA, ou se danificou.

A primeira mensagem sai em três momentos:

- **Ao desarmar**, em todo comando que desarma, inclusive no `arca desarmar`. Na colheita de um job de outro computador, que roda antes do comando pedido, ela sai numa linha `Nao deu para conferir o job de outro computador: ...`, e o comando segue. A recusa vem antes de tirar a marca de boot único: se havia um job armado, a marca pode continuar no firmware. Rode `arca status` e, se ele mostrar um boot único armado, desconecte o dispositivo antes de reiniciar.
- **Ao armar**, depois da confirmação. Antes dela o ARCA já pode ter renomeado a entrada de boot (C-4) e apontado-a para este dispositivo (C-6), mas nenhuma das três gravações do armar aconteceu: nada foi armado.
- **No `arca prepare`, no passo 9**, ao desarmar o `grub.cfg` que acabou de sair do pacote. Ali o disco já foi apagado: rode o `prepare` de novo.

A segunda sai de todo comando que arma, no mesmo momento da primeira ao armar, e com outras duas formas: `a entrada modelo do menu de boot nao tem a linha do kernel` e `... nao tem onde por <parametro>`. Nada foi armado.

Se você editou o `grub.cfg`, desfaça a edição. Sem uma cópia boa dele, o `arca prepare` instala outro, e apaga as imagens do dispositivo.

### `o arquivo nao e o Clonezilla 3.3.5-3 que o ARCA usa, ou veio corrompido`

```
erro: pacote do Clonezilla recusado: o arquivo nao e o Clonezilla 3.3.5-3 que o ARCA usa, ou veio corrompido. Baixe de novo
```

O ARCA para aqui e não extrai nada. O SHA256 esperado está compilado neste binário e não veio junto do download.

Ou o download veio corrompido — rode de novo —, ou o arquivo do outro lado não é o que este ARCA conhece. A causa mais comum com `--iso` é baixar **o Clonezilla de hoje** em vez da versão que este ARCA fixa: o SourceForge publica versões novas, e `3.3.5-3` é a que este binário conhece.

**Nada foi apagado**: com ou sem `--iso`, a recusa vem do pré-voo, antes do passo 0. Sem `--iso`, o arquivo que não bateu é o recém-baixado, no `.parcial`, em `%LOCALAPPDATA%\ARCA\`: ele é **zerado** na hora, o pacote guardado não é substituído por ele, e a próxima execução baixa do zero, em vez de retomá-lo. Isso vale também para o que não é o pacote — uma página de login de Wi-Fi entregue no lugar do zip —, que de outro modo seria retomado em toda execução seguinte. Quando o `certutil` não consegue medir o `.parcial`, a recusa é outra, e ele não é zerado: não ter conseguido medir não é o mesmo que não bater. Um pacote guardado que deixou de bater não chega a esta recusa: o pré-voo diz `Pacote do Clonezilla ... corrompido · baixando de novo` e baixa outro.

Ela só aparece depois do passo 5 se o arquivo mudar entre o pré-voo e o passo 7, que é o intervalo em que alguém lê o plano e digita o modelo do disco. Aí o disco já foi apagado: o dispositivo fica vazio, com as duas partições prontas e sem Clonezilla, e rodar o `prepare` de novo resolve.

### `o arquivo ... nao existe`

```
erro: pacote do Clonezilla recusado: o arquivo `C:\Users\Ana Paula\Downloads\clonezilla-live-3.3.5-3-amd64.zip` nao existe. Passe no `--iso` o caminho completo do `clonezilla-live-3.3.5-3-amd64.zip`, entre aspas. Nada foi apagado
```

O `--iso` nomeia o arquivo, e não a pasta onde ele está, e um caminho relativo vale a partir da pasta de onde o comando foi digitado. O ARCA procurou exatamente o caminho que recebeu e não achou nada — um caminho que o Windows não deixou olhar não cai aqui, e sim em `nao deu para abrir ...`. Confira a pasta, o nome do arquivo e as aspas — um caminho com espaço precisa delas. **Nada foi apagado**: esta recusa acontece no pré-voo, antes do passo 0.

### `... e uma pasta`

```
erro: pacote do Clonezilla recusado: `C:\Users\Ana Paula\Downloads` e uma pasta. Passe o arquivo: --iso "C:\Users\Ana Paula\Downloads\clonezilla-live-3.3.5-3-amd64.zip". Nada foi apagado
```

O `--iso` recebeu a pasta onde o pacote está, e não o pacote. Quando o `clonezilla-live-3.3.5-3-amd64.zip` está dentro dela, a mensagem é esta: passe ao `--iso` o caminho que ela dá, entre aspas. O ARCA não segue sozinho com o arquivo que achou — o `--iso` nomeia o arquivo, e quem o nomeia é você.

Quando o pacote não está na pasta, a mensagem diz `e o clonezilla-live-3.3.5-3-amd64.zip nao esta nela`, e o que falta é achar o download. O pacote é o **zip**, e não o ISO.

**Nada foi apagado**: esta recusa acontece no pré-voo, antes do passo 0.

### `nao deu para abrir ...`

```
erro: pacote do Clonezilla recusado: nao deu para abrir `C:\Users\Ana Paula\Downloads\clonezilla-live-3.3.5-3-amd64.zip` (Acesso negado. (os error 5)). Nada foi apagado
```

O Windows não deixou olhar o caminho do `--iso` e respondeu o que está entre parênteses. Isto **não** é o mesmo que o arquivo não estar lá. Quando o `--iso` é uma pasta, o caminho citado é o do `clonezilla-live-3.3.5-3-amd64.zip` dentro dela. O arquivo pode estar lá: o que falta é acesso a ele, ou uma leitura que funcione no disco onde ele está. **Nada foi apagado**: esta recusa acontece no pré-voo, antes do passo 0.

### `nao deu para baixar o Clonezilla`

```
  Fonte ........................... free.nchc.org.tw (oldstable)
  Fonte abandonada ................ free.nchc.org.tw (oldstable) · sem resposta
  Fonte ........................... free.nchc.org.tw (stable)
  Fonte abandonada ................ free.nchc.org.tw (stable) · parou de mandar
  Fonte ........................... downloads.sourceforge.net · retomando
  Fonte abandonada ................ downloads.sourceforge.net · erro HTTP 404
erro: pacote do Clonezilla recusado: nao deu para baixar o Clonezilla. Confira a internet e rode de novo: o download continua de onde parou.
Ou baixe pelo navegador
  https://downloads.sourceforge.net/project/clonezilla/clonezilla_live_stable/3.3.5-3/clonezilla-live-3.3.5-3-amd64.zip
e passe o arquivo com --iso. Nada foi apagado
```

Nenhuma das fontes entregou o pacote, e cada linha `Fonte abandonada`, acima do erro, diz o que uma delas respondeu na última vez em que foi tentada: `sem resposta` é uma fonte que não conectou em 30 s; `parou de mandar` é uma que conectou e parou de entregar por 60 s; `erro HTTP <codigo>` é o servidor respondendo com erro — um 404 pode ser o arquivo que mudou de pasta no mirror —; `lenta` é uma que saiu na primeira volta, e a segunda volta a tentou ([ADR-0029](docs/adr/0029-a-fonte-lenta-perde-a-vez-e-o-iso-fica-guardado.md)); e qualquer outra falha, como estar sem rede, aparece com o texto do próprio `curl`. **Nada foi apagado**: o pacote é obtido no pré-voo, antes do passo 0, e nenhum disco chegou a ser listado.

Há dois caminhos:

1. **Rode o mesmo comando de novo.** O que já veio fica no `.parcial`, em `%LOCALAPPDATA%\ARCA\`, e a próxima tentativa continua de onde parou, em vez de começar do zero.
2. **Baixe pelo navegador** a URL que a mensagem dá — a do SourceForge, que serve a versão fixada mesmo depois de sair a seguinte — e passe o arquivo com `--iso`. O SHA256 é conferido do mesmo jeito, e o arquivo que passa fica guardado neste PC: ele é copiado para o pacote guardado, e o próximo `arca prepare` sem `--iso` não baixa (PR-2). A cópia manual acontece uma vez por PC, e não a cada preparo ([Instalar sem rede](#instalar-sem-rede)).

### `nao deu para guardar o pacote em ...`

```
erro: nao deu para guardar o pacote em C:\Users\Ana Paula\AppData\Local\ARCA (Acesso negado. (os error 5)). Nada foi apagado
```

A pasta do pacote guardado — `%LOCALAPPDATA%\ARCA\`, a mesma do `arca.log` — não aceitou escrita, e o que está entre parênteses diz por quê. Acontece quando:

- a pasta não se deixa criar, ou o `.parcial` não se deixa criar nem zerar — o parêntese traz o que o Windows respondeu, como acima;
- já existe nela uma **pasta** com o nome do pacote — o parêntese diz isso;
- o `.parcial` de uma execução anterior está lá e passou a recusar escrita, como um arquivo somente leitura. Quem descobre é o `curl`, na primeira fonte, e o parêntese traz a linha dele:

```
erro: nao deu para guardar o pacote em C:\Users\Ana Paula\AppData\Local\ARCA (curl: (23) Failed writing received data to disk/application). Nada foi apagado
```

**Nada foi apagado**: a recusa vem do pré-voo, antes do passo 0. Nos dois primeiros casos, ela vem antes de qualquer download. No do `curl`, ele chega a ser chamado na primeira fonte — com bytes para retomar, ele falha antes de conectar, medido em 04/10/2026 —, e as outras fontes não são tentadas, porque cairiam no mesmo arquivo.

Abra a pasta no Explorador — `%LOCALAPPDATA%\ARCA` na barra de endereço —, confira o que há nela e as permissões dela, inclusive se o `.parcial` está marcado como somente leitura, e rode de novo. Para preparar sem depender dessa pasta, passe o pacote com `--iso`. Ele tenta guardar uma cópia nela, mas, se ela continuar recusando, a tela diz `Copia neste PC ... nao deu (<motivo>)`, e o preparo segue do arquivo do `--iso`.

### `faltam N MB para baixar o pacote, e ... tem M MB livres`

```
erro: faltam 489 MB para baixar o pacote, e C:\Users\Ana Paula\AppData\Local\ARCA tem 100 MB livres. Libere espaco e rode de novo. Nada foi apagado
```

O volume onde mora a pasta do pacote guardado — o `C:`, quase sempre — não tem espaço livre para o que falta baixar. A conta é do que **falta**: com parte do pacote já no `.parcial`, o que já veio não entra nela. **Nada foi apagado**: a recusa vem do pré-voo, antes de qualquer download e antes do passo 0.

Libere espaço nesse volume — pelo menos os MB que a mensagem diz que faltam — e rode de novo. Ou baixe o pacote pelo navegador para outro disco e passe-o com `--iso`. Sem espaço para guardar a cópia dele, a tela diz `Copia neste PC ... nao deu (precisa de 489 MB livres, e ha <N> MB)`, e o preparo segue do arquivo do `--iso`.

### `o disco N nao e mais o ... do plano`

Entre imprimir o plano e escrever a tabela houve uma pessoa lendo e digitando, e nesse intervalo alguém mexeu num cabo. **Nada foi apagado.** Rode `arca prepare --dispositivo <indice>` de novo e confira o modelo e o tamanho na tela.

### `a confirmacao nao bate`

```
erro: a confirmacao nao bate: era `2026-12-08_Apps` e veio `2026-12-08_apps`. Nada foi apagado nem armado
```

A confirmação digitada (S-2) compara o texto inteiro, exato: maiúscula e minúscula contam, e um começo não basta. É o nome da imagem no `arca backup`, no `arca restore` e no `arca verify --completo`, o modelo do disco no `arca prepare` e o nome do disco no `arca clean`. Uma tentativa só, e não um laço: até aqui o comando não armou nem apagou nada, e repeti-lo é barato. Rode o comando de novo e digite o texto como a tela o mostra.

### `as particoes nao sairam como deviam`

```
erro: as particoes nao sairam como deviam: `ARCABOOT` saiu com unidade de alocacao 512, e nao 4096. O disco JA FOI APAGADO. Rode `arca prepare` de novo
```

A releitura de depois do passo 5 (PR-5, defesa 7) não achou a estrutura pedida: os rótulos, os sistemas de arquivos, o tipo das partições, a ordem delas no disco ou a unidade de alocação. **O disco já foi apagado**: a recusa vem depois do ponto sem volta, e o ARCA não instala o Clonezilla numa estrutura que não é a que ele transcreveu ([ADR-0025](docs/adr/0025-o-arca-particiona-em-gpt.md)). Rode `arca prepare` de novo: ele começa apagando, e a tabela dos passos do [§6.1](#os-passos-e-o-que-fica-se-você-parar-em-cada-um) diz o que fica em cada ponto.

### `X nao e um numero da lista (1 a N)`

```
erro: preparacao recusada: `7` nao e um numero da lista (1 a 2). Nada foi apagado. Rode o comando de novo
```

E, para o Enter vazio:

```
erro: preparacao recusada: nenhum numero foi digitado. Nada foi apagado. Rode o comando de novo
```

O menu do `arca prepare` aceita **uma tentativa**, e não fica insistindo — quem errou repete o comando, que até ali não tocou em disco nenhum. O Enter vazio **não escolhe**: o menu não tem padrão, porque um padrão seria o ARCA escolhendo o disco a apagar.

**É também o que acontece ao chamar `arca prepare` sem `--dispositivo` de um script.** Um `stdin` fechado devolve linha vazia, linha vazia não escolhe nada, e o comando recusa em vez de travar esperando. Para script, passe `--dispositivo <indice>` — aí o menu não aparece.

### `nenhum disco deste computador pode ser preparado`

A lista com o motivo de cada um vem impressa logo acima desta mensagem. As causas mais comuns:

- **só há o disco do Windows na mesa** — conecte o disco externo que você quer preparar;
- **o disco externo está conectado mas o Windows classificou a mídia como fixa, ou não a classificou** — é a defesa 1, e ela recusa `desconhecido` junto com `fixo`. Confira em `Get-Disk | Format-Table Number, FriendlyName, BusType` se ele aparece;
- **o disco tem menos de 17,6 GB.**

Nenhuma dessas recusas tem opção de forçar.

### O computador passou a bootar no Clonezilla sozinho

O ciclo de boot pelo dispositivo põe a entrada dele na frente da ordem permanente. É o que o aviso de C-9 previne no backup, que desliga — remover o dispositivo antes de religar. Na sondagem, na verificação e na restauração o computador reinicia sozinho, e o que se vê é o Clonezilla de volta, que desliga sem fazer nada (trava 1 de S-7). Para consertar:

```powershell
arca resultado      # ele devolve o {bootmgr} ao topo da ordem
```

ou, se não houver job a colher, desconecte o dispositivo e religue: `arca status` mostra a ordem atual.

### Elevação recusada

```
erro: o ARCA precisa de permissao de administrador. Rode de novo e aceite o pedido do Windows
```

Não é falha do ARCA — é uma decisão sua no diálogo do UAC. Sai com código `2`.

### `nao foi possivel saber se o ARCA roda como administrador`, `nao foi possivel pedir permissao de administrador` e `nao foi possivel achar o proprio arca.exe`

```
erro: nao foi possivel pedir permissao de administrador: o processo elevado terminou sem codigo de saida legivel
```

O Windows não respondeu algo que o ARCA pergunta sobre si mesmo antes de começar: se o processo está elevado, o pedido de elevação, ou onde está o próprio `arca.exe`. O texto depois dos dois-pontos é o que o Windows respondeu. Com o manifesto embutido, o Windows eleva antes de o ARCA começar ([§3.3](#a-embute-o-manifesto-requireadministrator)), e só a primeira pergunta continua sendo feita; as outras são do caminho em que o ARCA se relança elevado, num binário sem o manifesto. **Nada foi armado**: tudo isso acontece antes do comando. Rode o comando de novo; de um PowerShell aberto como administrador, o ARCA não precisa se relançar.

O `arca prepare` também procura o próprio `arca.exe`, no passo 10, para copiá-lo para o `ARCABOOT`. Ali o disco já foi apagado, e rodar o `prepare` de novo resolve.

### `<operacao> falhou em <caminho>`, `<ferramenta> falhou` e `<ferramenta> recusou (codigo N)`

```
erro: leitura falhou em R:\boot\grub\grub.cfg: Acesso negado. (os error 5)
```

Três formas da mesma falha. Uma operação com arquivo que o Windows recusou, como `leitura`, `escrita`, `copia`, `renomeacao`, `listagem` ou `criacao de diretorio`, com o caminho e o que ele respondeu. Uma ferramenta do Windows que nem chegou a rodar, como `powershell falhou: ...`. E uma que rodou e recusou, com o código de saída e as linhas que escreveu, como as do `bcdedit` e do `shutdown`, acima. O que vem depois dos dois-pontos é do Windows, e é ele que diz a causa: um dispositivo desconectado no meio do comando, um arquivo somente leitura, falta de permissão. **"Não consegui olhar" nunca vira resposta**: o ARCA para, em vez de seguir como se o arquivo não existisse ou a ferramenta tivesse dito sim.

O que ficou depende de quando. Antes da confirmação, nada foi armado. Num comando que arma, depois dela, rode `arca status` antes de reiniciar, e `arca desarmar` desfaz o que tiver ficado. No `arca prepare`, a tabela dos passos do [§6.1](#os-passos-e-o-que-fica-se-você-parar-em-cada-um) diz o que fica em cada ponto. O `arca.log` registra o erro inteiro.

### As recusas de cada comando: `nome de imagem recusado`, `ja ha uma imagem chamada ...`, `restauracao recusada`, `verificacao recusada` e `preparacao recusada`

```
erro: restauracao recusada: a imagem `2026-08-22_Apps` e do computador `WPC`, e so restaura nele
```

O começo da mensagem diz qual regra do comando recusou, e o resto diz por quê. Essas regras são do próprio comando, e a seção dele no §6 traz cada uma com o motivo:

- `nome de imagem recusado` e `ja ha uma imagem chamada ...` (ou `ja ha uma pasta chamada ...`, de um resíduo): [as regras do nome](#as-regras-do-nome-b-2) e [o pré-voo](#o-pré-voo-na-ordem-em-que-acontece) do `arca backup` (B-2, B-3);
- `verificacao recusada`: [as recusas](#recusas) do `arca verify` (V-1, V-2, L-2);
- `restauracao recusada`: [as defesas](#as-defesas-na-ordem) do `arca restore` (R-1, R-2, R-3, R-7, R-9, L-2);
- `preparacao recusada`: [as sete defesas](#as-sete-defesas-e-nenhuma-é-opcional) do `arca prepare` (PR-4, PR-5).

**Todas vêm antes da confirmação digitada: nada foi armado nem apagado.** No `arca prepare`, a recusa que vem depois do ponto sem volta é outra, e diz `O disco JA FOI APAGADO` ([`as particoes nao sairam como deviam`](#as-particoes-nao-sairam-como-deviam), acima).

Uma quinta, `receita recusada: ...`, é o porteiro de C-2 recusando a receita antes de gravá-la. O nome da imagem, o do disco e o número da placa já passaram por outras regras quando a receita é montada, e por isso nenhum caso conhecido chega aqui. Se chegar, nada foi armado, e a mensagem diz o que a receita tinha de errado.

### `nao deu para registrar a colheita`

```
erro: nao deu para registrar a colheita: escrita falhou em R:\arca\estado.json.arca-tmp: Acesso negado. (os error 5). Rode `arca resultado` de novo
```

O `arca resultado` leu o desfecho, desarmou o dispositivo e mostrou a tela inteira, e no fim não conseguiu marcar o job como colhido no `estado.json` (ADR-0008). O desfecho está dito na tela e não muda mais. O que fica errado é o job, que continua pendente e apareceria no próximo `arca status` como se houvesse algo esperando. Resolva o que vem depois dos dois-pontos, como um `ARCABOOT` somente leitura ou um dispositivo desconectado no meio, e rode `arca resultado` de novo: ele lê o mesmo desfecho, pelo mesmo selo, e encerra o job.

### Onde olhar quando nada disso explica

```powershell
notepad "$env:LOCALAPPDATA\ARCA\arca.log"
arca status
```

E, no dispositivo:

```
<ARCABOOT>\arca\estado.json                        ← qual job estava armado
<ARCABOOT>\boot\grub\grub.cfg                      ← a receita, se ainda estiver lá
<ARCAVAULT>\ARCA-LOGS\<operacao>-<nome>\arca-fim.txt
<ARCAVAULT>\ARCA-LOGS\restauracao-<nome>\arca-restore.log
<ARCAVAULT>\<nome>\arca-check.log
```

---

## 13. As regras que o ARCA nunca quebra

Cada uma custou uma execução real para existir. Elas têm identificadores no código e nos comentários — `C-1`, `B-4`, `R-7`… — e é assim que os testes as cobram.

### Comuns a toda operação

| ID | Regra |
|---|---|
| **C-1** | Desarmar a receita anterior **incondicionalmente**, como primeiro passo, sem consultar estado nenhum |
| **C-2** | Validar a receita **antes de gravar**: sem pipe, sem aspa, sem substituição de comando, sem caractere de controle, sem não-ASCII, e cabendo no `COMMAND_LINE_SIZE` |
| **C-3** | **Nunca confiar no retorno do `bcdedit`** — sempre conferir com `/enum` e parsear **por valor** |
| **C-4** | Manter **uma** entrada de firmware chamada `ARCA`; não havendo, migrar a legada em vez de criar outra. Criam entrada o `arca prepare` e o `arca sondar`, pelo mesmo código. `backup`, `restore` e `verify` recusam sem ela e mandam rodar o `sondar`; `resultado` e `status` não criam |
| **C-5** | Boot **único** — armar e desarmar nunca alteram a ordem permanente, e releem para provar que não a alteraram |
| **C-6** | Gravar para onde a entrada de boot aponta e conferir relendo. Se o computador não gravou, recusar sem armar nada. |
| **C-7** | Repassar os argumentos **brutos** ao relançar com elevação |
| **C-8** | Escapar aspas com **barra invertida**, não crase — quem reparte a linha é o parser do Windows |
| **C-9** | Avisar **o que acontece ao terminar**, depois de armado e antes de reiniciar — é a última coisa que alguém lê antes de a tela apagar. No backup, que desliga, manda remover o dispositivo antes de religar. Na restauração, na verificação, na sondagem e na limpeza, que reiniciam de volta ao Windows, diz isso e o que fazer se o Clonezilla voltar no lugar dele (a receita desliga; aí se remove o dispositivo) |
| **C-10** | Recusar mais de um dispositivo conectado — dois `ARCAVAULT`, ou dois volumes de boot (`ARCABOOT` ou `ARCA-<texto>`, iguais ou não) — e o dispositivo partido entre dois discos |
| **C-11** | Gerar um **selo** ao armar, gravá-lo no `estado.json` e embuti-lo na receita |
| **C-12** | **Ausência de desfecho é falha, nunca silêncio** — e reporta as três causas possíveis |
| **C-13** | Ao colher, devolver o `{bootmgr}` ao topo da ordem permanente — sem remover nada. O job colhido noutro computador deixa isso para o dono, no próximo comando que ele rodar |
| **C-14** | **Ausência de resposta do firmware nunca vira segurança.** Três estados: leva, não leva, não se sabe |
| **C-15** | **A recusa do `bcdedit` não apaga o que ele listou** — listagem com código é leitura; e nenhuma leitura com código cria entrada |
| **C-16** | O `ARCABOOT` **pode levar um nome**, `ARCA-<texto>`, com até 6 caracteres depois do hífen. O `ARCAVAULT`, não |

### Backup

| ID | Regra |
|---|---|
| **B-1** | Localizar o dispositivo pela partição `ARCAVAULT` |
| **B-2** | Recusar nome inválido — por **lista de permissão** |
| **B-3** | Recusar nome cuja pasta já exista, **mesmo sem `MD5SUMS`** |
| **B-4** | Espaço mínimo: o maior entre *maior imagem deste computador × 1,3* e *em uso × 0,45* |
| **B-5** | Verificar a Inicialização Rápida **no registro**, nunca no `powercfg /a` — que responde traduzido |
| **B-6** | Rodar `chkdsk /scan` no volume do sistema, julgado **pelo código de saída** |
| **B-7** | Receita com nome e disco embutidos, **sem `ask_user`** |
| **B-8** | Sempre as mesmas flags, **na mesma ordem**. Nunca `-scs` |
| **B-9** | Sempre chamar o `ocs-chkimg` explicitamente, **dentro do ramo de êxito** do `savedisk` |
| **B-10** | **Nunca apagar nada** |

### Restauração

| ID | Regra |
|---|---|
| **R-1** | Listar as imagens **no Windows** — a escolha acontece antes do reinício |
| **R-2** | Conferir o destino contra o `disk`/`blkdev.list` de dentro da imagem |
| **R-3** | Exigir o nome da imagem digitado **por extenso** |
| **R-4** | Sempre as mesmas flags, nesta ordem, sempre **sem** `-g auto` |
| **R-5** | Receita com `if/then/else`, escrevendo `OK` ou `FALHOU` |
| **R-6** | Ler o desfecho na volta e **conferir o selo antes de acreditar nele** |
| **R-7** | **O único destino válido é o disco de origem**, e a medição prova **identidade**: os setores têm de bater exatamente |
| **R-8** | **Recusar o próprio dispositivo ARCA como destino, sempre**, e sem confirmação que libere |
| **R-9** | **Uma imagem só restaura no computador de onde saiu**, lido do `Info-dmi.txt` de dentro dela, e sem opção que libere. A pergunta vem antes de R-7: vale mesmo com um disco do mesmo modelo e do mesmo tamanho |

### Consulta e verificação

| ID | Regra |
|---|---|
| **L-1** | `arca list` lê o dispositivo, **nunca um catálogo**: o que está na listagem de diretórios não se guarda em outro lugar |
| **L-2** | Pasta sem `MD5SUMS` aparece como **resíduo**, e não como imagem. Nunca é oferecida para restaurar, e o `arca verify` a recusa |
| **L-3** | A descrição de uma pasta é o `arca-descricao.txt` **dentro dela**, escrito pelo usuário e **nunca pelo ARCA**. Sem o arquivo não há descrição, e isso nunca é erro. Ela aparece só no `arca list`, e nada julga por ela |
| **V-1** | `arca verify <nome>` confere os `MD5SUMS` no Windows, **sem reiniciar**. Pega corrupção de mídia e cópia truncada: é a conferência, e não o veredito |
| **V-2** | `arca verify <nome> --completo` arma um boot único que só roda o `ocs-chkimg` e volta ao Windows. **Não substitui B-9**, que continua em todo backup: V-1 pergunta se os bytes são os que o Clonezilla gravou, e V-2, se a imagem é restaurável |

### Segurança

| ID | Regra |
|---|---|
| **S-1** | O ARCA **nunca abre o disco de origem em acesso raw** de escrita. Na restauração e na limpeza quem grava no disco é o Clonezilla, depois do reinício |
| **S-2** | Operação destrutiva exige **texto digitado**, nunca só `s`. Comparação exata, uma tentativa só |
| **S-3** | Destino sempre por LABEL — nunca por letra, `sda` ou número de série |
| **S-4** | Veredito e desfecho sempre gravados **em arquivo**, nunca só em tela |
| **S-5** | **Falha parcial é falha total** |
| **S-6** | **Nunca comparar uma data escrita pelo Windows com outra escrita pelo Linux.** O que liga um job ao desfecho é o selo |
| **S-7** | **A receita só roda uma vez, e só no computador que a armou.** Ela não roda se o selo do job já está no `arca-fim.txt`, nem se a placa-mãe em que deu boot não é a de quem armou. Recusando, não lê nem grava disco nenhum, e **desliga** — em todas as receitas, porque uma recusa que reiniciasse, num firmware que insiste no dispositivo, entraria num laço. Depois do miolo, todas as operações menos o backup reiniciam de volta ao Windows, e o backup desliga (§9, [ADR-0032](docs/adr/0032-a-receita-volta-ao-windows-menos-no-backup.md)) |

### Sondagem

| ID | Regra |
|---|---|
| **SD-1** | `arca sondar` arma um boot único cuja receita roda o `lsblk`, grava a saída no `ARCAVAULT` e volta ao Windows. **Não chama programa nenhum do Clonezilla**, e nada é escrito fora do `ARCAVAULT` |
| **SD-2** | A saída é um `blkdev.list` no formato do que vem dentro das imagens, lido pelo **mesmo parser**. As colunas são reconstruídas do cabeçalho capturado, e o `--dry-run` diz isso na tela |
| **SD-3** | O `lsblk` roda **dentro de um `if`** (R-5), escrevendo `ARCA_PROBE=OK` ou `FALHOU`, e o erro dele vai para o próprio `blkdev.list` |
| **SD-4** | Cada computador tem a sua sondagem, em `ARCA-LOGS\sondagem-<número da placa-mãe>\`, ao lado do `computador.txt`. A nova **substitui a anterior do mesmo computador**, e a dos outros fica. A placa sem número único é recusada antes da confirmação |
| **SD-5** | Havendo sondagem e `blkdev.list` de imagem, **a sondagem ganha**, e a divergência é dita na tela. A tela sempre diz de qual das duas veio o nome do disco, e de quando é a sondagem |
| **SD-6** | A confirmação é **uma tecla, com o padrão no não**, e não o texto por extenso de S-2. A sondagem não apaga nem escolhe nada: o que a confirmação impede é o reinício de quem não sabia que o comando reinicia |

### Limpeza

| ID | Regra |
|---|---|
| **LP-1** | `arca clean` arma um boot único cuja receita roda `wipefs --all --types zfs_member /dev/<disco>` dentro de um `if`, escrevendo `ARCA_CLEAN=OK` ou `FALHOU`, e volta ao Windows. **Nunca `--all` sem `--types`**: o `--all` sozinho apagaria a GPT, a cópia dela e o MBR de proteção. A receita leva as travas de S-7, passa por C-2 e cabe na linha do kernel |
| **LP-2** | Três recusas **antes da confirmação**, e também no `--dry-run`: sem lista de discos deste computador; o disco sem sobra; sobra que não é `zfs_member`. O disco é o de origem, **nomeado só pela sondagem deste computador** — nunca por imagem |
| **LP-3** | A mesma receita sonda de novo, com o `lsblk` da sondagem, na pasta da sondagem. O `arca resultado` julga por essa lista — `saiu`, `nao saiu` ou `nao se sabe` —, **só quando a receita chegou ao miolo**, e o código de saída a segue. Nunca pelo texto do `wipefs` |
| **LP-4** | A confirmação é o nome do disco, digitado por extenso (S-2): comparação exata, uma tentativa só |

### Preparação

| ID | Regra |
|---|---|
| **PR-1** | Versão do Clonezilla **fixada**, com o SHA256 **compilado no binário** — nunca baixado junto do arquivo. Não batendo, recusar antes de extrair |
| **PR-2** | `--iso <caminho>` instala de um arquivo local, conferido pelo mesmo SHA256, sem passar pelo `curl`. O arquivo que passa é copiado para o pacote guardado deste PC, e o próximo preparo sem `--iso` não baixa |
| **PR-3** | Guardar no `ARCAVAULT` uma cópia do pacote usado, **depois** de o SHA256 passar |
| **PR-4** | Imprimir o **plano inteiro** antes de agir, perguntar, **reler o disco** e só escrever depois da confirmação digitada |
| **PR-5** | Criar e rotular as duas partições atrás de **sete defesas**, nenhuma opcional. Disco fixo é recusa dura, sem opção de forçar |
| **PR-6** | **Ler o firmware antes do ponto sem volta**, e fazer do `/set device` a primeira escrita depois dele |
| **PR-7** | **Nenhum download depois do ponto sem volta.** Sem `--iso`, o pacote é obtido e conferido no pré-voo — do pacote guardado no PC ou baixando-o —, e uma fonte que não conecta em 30 s ou fica 60 s sem entregar nada é abandonada. Uma fonte que, na velocidade dos últimos 20 s, levaria mais de 10 minutos para terminar perde a vez; se todas forem lentas, a mais rápida medida volta e vai até o fim. A tela mostra a barra, a porcentagem, quanto veio, a velocidade e quanto falta |

### Armadilhas conhecidas, e quem as defende

| Armadilha | Efeito | Defesa |
|---|---|---|
| Pipe na receita | O Clonezilla ignora tudo e abre o menu — indistinguível de "o boot não funcionou" | C-2 |
| `bcdedit` respondendo "êxito" sem escrever | Uma tela que afirma o que não aconteceu | C-3 |
| O computador não gravar para onde a entrada de boot aponta (visto em 25/08/2026, causa desconhecida) | Rejeição **silenciosa**: a entrada continua apontando para onde apontava | C-6 |
| Relógio do Clonezilla 3 h adiantado | Uma trava por data reprova um backup perfeito | C-11, S-6 |
| Job fantasma vindo de dentro de uma imagem antiga | Colher o desfecho errado | C-11 |
| `set default="0"` do pacote | Um dispositivo que *parece* inerte e arma sozinho | O `prepare` desarma o que instala |
| Índice de disco mudando entre o plano e o "sim" | Apagar o disco errado | A releitura de PR-4 |
| O número do menu confundido com o índice do Windows | Apontar `--dispositivo` para o disco errado depois — eles só batem por acidente | As duas colunas da lista: `[1]` e `disco 1` |
| Um disco recusado **sumindo** da lista | Concluir que o ARCA não enxerga o HD e ir procurar como forçar | Os recusados aparecem sem número, com o motivo |

---

## 14. Arquitetura do código

### O desenho em uma frase

**Toda conversa do ARCA com o mundo passa por uma porta**, e cada porta tem um adaptador de verdade e um duplo de mentira. É o que permite que o parser do `bcdedit`, o validador da receita e a regra de espaço tenham teste **sem hardware**.

```
src/
├── main.rs          # fino de propósito: colhe argumentos, registra, eleva, despacha
├── app.rs           # o Contexto (as portas + --dry-run) e o match dos comandos
├── cli.rs           # a superfície de linha de comando (clap derive)
│
├── comandos/        # um arquivo por comando — falam com o mundo e montam telas
│   ├── prepare.rs   restore.rs   backup.rs   resultado.rs
│   ├── verify.rs    sondar.rs    clean.rs    status.rs  list.rs   desarmar.rs
│
├── portas/          # as fronteiras perigosas, cada uma atrás de um trait
│   ├── firmware.rs      # o bcdedit
│   ├── discos.rs        # enumeração de volumes e discos físicos
│   ├── arquivos.rs      # leitura, escrita atômica, listagem
│   ├── sistema.rs       # chkdsk, registro, certutil, curl, bsdtar, shutdown
│   ├── particionador.rs # a única porta cuja operação destrói um disco
│   ├── entropia.rs      # de onde sai o selo
│   ├── console.rs       # o que o usuário digita
│   ├── privilegios.rs   # elevado? relançar elevado
│   └── relogio.rs
│
├── adaptadores/     # as implementações de verdade
│   ├── windows/     # bcdedit, WMI/CIM, PowerShell, registro, BCryptGenRandom…
│   └── ...
│
├── duplos.rs        # as implementações de mentira, para os testes
│
└── (código puro — sem I/O, tudo testável)
    receita.rs      # monta e valida as receitas de todas as operações (C-2)
    limpeza.rs      # LP-2 e LP-3: o que tirar do disco, e se a sobra saiu depois
    grub.rs         # as duas operações inversas sobre o texto do grub.cfg
    menuentry.rs    # deriva o bloco do ARCA do live-toram do próprio dispositivo
    armar.rs        # a ordem das três gravações, com releitura de cada uma
    entrada_de_firmware.rs  # cria a entrada ARCA, para o prepare e o sondar (C-4)
    desarme.rs      # o caminho de volta ao estado inerte
    colheita.rs     # o job de outro computador, e a ordem que o dono deve
    estado.rs       # o estado.json, escrito e lido à mão
    desfecho.rs     # lê o arca-fim.txt, julga pelo selo e nomeia a recusa de S-7
    prevoo.rs       # B-3, B-4, C-10, computador apresentado, B-5, B-6
    preparacao.rs   # as sete defesas, o plano de partições e a oferta do menu
    blkdev.rs       # o parser do oráculo (§4.5)
    gpt.rs          # o parser do sgdisk de dentro da imagem (R-7)
    md5sums.rs      # o parser do MD5SUMS
    verificacao.rs  # a conferência de V-1
    nome.rs         # B-2
    imagens.rs      # imagem × resíduo × veredito, e a placa de onde cada uma saiu
    computador.rs   # a placa, o nome no dispositivo, e de quem é cada imagem
    andamento.rs    # a barra do download e o julgamento da fonte lenta (PR-7)
    espaco.rs, formato.rs, ordem.rs, firmware.rs, sondagem.rs,
    pacote.rs, resumo.rs, dispositivo.rs, confirmacao.rs,
    elevacao.rs, registro.rs, erro.rs
```

### As nove portas

| Porta | O que atravessa | Adaptador no Windows |
|---|---|---|
| `Firmware` | `bcdedit /enum`, `/set`, `/copy`, `/deletevalue` | `Bcdedit` |
| `Discos` | volumes por rótulo, discos físicos | WMI/CIM via PowerShell |
| `Arquivos` | ler, escrever **atomicamente**, listar, criar diretório, `copiar`, `renomear` substituindo o destino, espaço livre — e nenhum método de exclusão | `ArquivosDoSistema` |
| `Sistema` | Inicialização Rápida (registro), `chkdsk`, `certutil`, `curl`, `bsdtar`, `shutdown` | `SistemaDoWindows` |
| `Particionador` | `Clear-Disk`, `New-Partition`, `Format-Volume` | `ParticionadorDoWindows` |
| `Entropia` | `BCryptGenRandom` | `EntropiaDoWindows` |
| `Console` | o que o usuário digita | `ConsoleDoUsuario` |
| `Privilegios` | elevado? relançar elevado | `PrivilegiosDoWindows` |
| `Relogio` | agora | `RelogioDoSistema` |

**`S-1` é uma propriedade destas assinaturas.** Nenhuma delas entrega um handle de dispositivo, um caminho bruto ou um deslocamento em setores. Uma porta que precisasse abrir o disco em modo raw não teria como ser acrescentada sem que a assinatura denunciasse — e há um teste que cobra isso.

### Duas decisões que se sentem em todo o código

**Nomes em português.** O vocabulário do código é o do `GLOSSARY.md`: *dispositivo*, *receita*, *job*, *armar*, *desarmar*, *selo*, *desfecho*, *veredito*, *resíduo*. Onde o código diverge do glossário, é o código que está errado.

**Comentários que dizem o porquê, e o que custou.** Os comentários deste projeto não repetem o que o código faz — eles registram a medição que motivou aquela linha, o erro que ela previne, e às vezes a data em que isso foi descoberto. É por isso que `cargo doc` vale a leitura.

---

## 15. Testes, exemplos e medições

### A suíte

```powershell
cargo test                                # a suíte inteira
cargo test --test e12_sondar_o_computador    # um arquivo
cargo test -- --nocapture                 # mostrando o que os testes imprimem
```

### Os dois guarda-corpos, e o que cada um alcança

`cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings` e
`cargo rustdoc --lib -- -D warnings` passam limpos, e passam a ser exigíveis.
O `cargo rustdoc` entrou em 28/09/2026: um link da documentação para item
privado, ou que não resolve, não quebra nada, e por isso eles se acumulavam —
eram 13 quando se contou. Duas coisas cobram isso:

**O hook de pre-commit**, que roda esses comandos e a suíte antes de deixar
commitar. Ele vive em `.githooks/`, versionado, para uma cópia nova do
repositório já vir com ele. Falta uma linha, **uma vez por cópia**:

```powershell
git config core.hooksPath .githooks
```

Ele passa calado e só fala quando reprova. Numa emergência, `git commit
--no-verify` o pula — pular é legítimo, e é para isso que existe o segundo.

**O workflow semanal** (`.github/workflows/semanal.yml`), que roda os mesmos
passos num Windows que não é esta mesa, toda segunda às 06:00 UTC. Ele alcança o
que o hook não alcança: um commit feito de outro computador, um `--no-verify`, uma
dependência que mudou debaixo do `Cargo.lock`, ou um lint novo que veio com o
Rust da semana. Dá para rodá-lo à mão pelo `workflow_dispatch`, sem esperar
segunda.

Lá, como aqui, os testes que leem o hardware desta mesa **pulam** — não há
dispositivo ARCA num runner, e o `bcdedit` recusa o `/enum` sem privilégio.

| Arquivo | O que prova |
|---|---|
| `tests/e1_dispositivo_conectado.rs` | A descoberta acha **o hardware desta mesa** |
| `tests/e2_firmware_deste_computador.rs` | O parser lê o que o `bcdedit` **de verdade** escreve |
| `tests/e4_desarmar_o_dispositivo.rs` | O desarmar devolve o inerte no dispositivo real |
| `tests/e7_armar_o_dispositivo.rs` | A ordem das três gravações e a releitura de cada uma |
| `tests/e8_colher_o_desfecho.rs` | A colheita contra o desfecho real |
| `tests/e9_restaurar_o_disco.rs` | R-7 contra o `MSFT_Disk` e o `sgdisk` da imagem |
| `tests/e10_preparar_o_dispositivo.rs` | As sete defesas contra a estrutura medida |
| `tests/e11_verificar_a_imagem.rs` | O `MD5SUMS` e o `certutil` |
| `tests/e12_sondar_o_computador.rs` | SD-1 a SD-6 |
| `tests/repasse_de_argumentos.rs` | **C-7 e C-8 contra o Windows de verdade** — quem julga se o escape está certo é o parser do Windows, não uma reimplementação dele |
| `tests/s1_nenhum_acesso_raw.rs` | S-1 como propriedade da arquitetura |
| `tests/s6_o_tempo_nao_decide.rs` | S-6: nenhum módulo que julga desfecho alcança o tempo |
| `tests/b10_nada_e_apagado.rs` | B-10 como propriedade do código |
| `tests/o_build_rs_le_a_copia_ao_rodar.rs` | O `build.rs` não grava o ambiente de quando compilou, que pode ser o de outra cópia com a mesma `target/` |
| `tests/o_carimbo_ve_o_fonte_editado.rs` | O carimbo do `--version` é refeito quando muda o commit ou o que entra no binário |
| `tests/o_exe_roda_num_windows_recem_instalado.rs` | O runtime do C vai dentro do `arca.exe`, e um Windows sem o Visual C++ Redistributable o abre |

Os testes que precisam do hardware **se pulam sozinhos**, dizendo por quê.

### Os exemplos — diagnósticos que responderam perguntas caras

```powershell
cargo run --example <nome>
```

| Exemplo | A pergunta que ele respondeu |
|---|---|
| `receita_ao_lado_da_que_rodou` | Como a receita gerada se parece com a que rodou em hardware, quando alguém olha |
| `codificacao_do_bcdedit` | Em que página de código o `bcdedit` escreve quando o ARCA o chama |
| `ponto_no_console` | O `·` das telas sobrevive ao console sem mexer na página de código |
| `barra_no_console` | O `█` e o `░` da barra do download ocupam uma coluna cada no console, e a linha viva cabe no que conta (23/10/2026: cabe) |
| `escrita_atomica_no_fat32` | A escrita atômica se comporta em FAT32 como em NTFS |
| `estado_no_arcaboot` | O `estado.json` no `ARCABOOT` de verdade, que é FAT32 |
| `orcamento_da_linha_do_kernel` | Quanto da linha de comando do kernel o marco de 22/08 gastou |
| `eco_argumentos` | Imprime cada palavra que o Windows entregou — usado pelos testes de C-7 |

### Os scripts de medição

```bash
bash recursos/ensaio-da-receita.sh                  # roda as receitas num bash de verdade
bash recursos/medir-arca-restore-log.sh <caminho>   # mede um arca-restore.log
```

O primeiro existe porque os testes provam o que a **string** contém, e não o que o **bash** faz com ela. Ele substitui o Clonezilla por comandos falsos que saem com o código que se pedir, e confere se cada desfecho escreve o rastro certo.

---

## 16. Documentação do projeto

| Onde | O que é |
|---|---|
| **`GLOSSARY.md`** | O **glossário do domínio**. Cada termo com a definição, o que evitar, e por que a distinção existe. Comece por aqui |
| **`PRD/PRD-ARCA-v5_1.md`** | O documento de requisitos, com as telas de execução real, as medições e os requisitos identificados (`C-*`, `B-*`, `R-*`, `S-*`, `L-*`, `V-*`, `LP-*`, `PR-*`, `SD-*`) |
| **`PRD/implementation_stages.md`** | O plano de etapas — E0 a E12 —, o que cada uma entregou e o que aprendeu |
| **`PRD/o-que-falta-para-fechar.md`** | O balanço de 25/08/2026, quando as etapas do plano acabaram: o que faltava para o ARCA se considerar fechado. Parou nessa data, e o trabalho que falta hoje mora no Linear |
| **`docs/adr/`** | As decisões de arquitetura, uma por arquivo, cada uma com o contexto que a forçou. A tabela abaixo as lista |
| **`recursos/capturas/`** | **A evidência.** Saídas reais de ferramentas, `grub.cfg` preservados, logs de execução, o `estado.json` de cada marco. Ver `PROVENIENCIA.md` |
| **`docs/agents/`** | Convenções para agentes que trabalham neste repositório: issue tracker, labels de triagem, docs de domínio |
| `cargo doc --open` | A documentação interna — densa, e onde as razões estão |

### As decisões de arquitetura

| ADR | Decisão |
|---|---|
| 0001 | Um job é ligado ao seu desfecho por **selo**, nunca por data |
| 0002 | A receita é uma **string no `grub.cfg`**, não um script em arquivo |
| 0003 | O veredito é lido do `arca-check.log`, com marcador explícito |
| 0004 | A receita **transcreve o que rodou**, e marca o que não tem original |
| 0005 | O estado inerte se **reconstrói** do `grub.cfg` corrente |
| 0006 | O selo vem do Windows e o `estado.json` se escreve à mão |
| 0007 | O bloco do ARCA deriva do `menuentry --id live-toram` do próprio dispositivo |
| 0008 | Colher **marca** o `estado.json` como colhido, em vez de apagá-lo |
| 0009 | A ordem permanente muda **no ciclo de boot**, e não à mão |
| 0010 | R-7 recusa por medição — e a régua do destino é o `MSFT_Disk` |
| 0011 | As capturas de 21/08 são de dois boots |
| 0012 | A restauração devolve a ordem permanente **que está dentro da imagem** |
| 0013 | Colher devolve o `{bootmgr}` ao topo da ordem |
| 0014 | **O ARCA particiona o dispositivo** *(o esquema, superseded pelo 0025)* |
| 0015 | A restauração só restaura **no disco de origem** |
| 0016 | A verificação armada é a terceira operação |
| 0017 | A entrada de firmware nasce de uma **cópia do `{bootmgr}`**, e sai da ordem |
| 0018 | O pacote é o zip, e o `prepare` **desarma o que acabou de instalar** |
| 0019 | A sondagem é a quarta operação, e é a segunda fonte do oráculo |
| 0020 | O `bcdedit /enum firmware` **lê a NVRAM** |
| 0021 | Uma entrada sem alvo na ordem **não é segurança** |
| 0022 | O `arca-restore.log` é truncado **por baixo** |
| 0023 | O `bootsequence` não é o gatilho da reescrita |
| 0024 | O `arca prepare` **oferece a lista**, e continua não deduzindo o disco |
| 0025 | **O ARCA particiona em GPT**, e o marco em hardware aconteceu |
| 0026 | **A recusa do `bcdedit` não apaga o que ele listou** — e o `prepare` lê o firmware antes de apagar |
| 0027 | O `ARCABOOT` **pode levar um nome**, e o `ARCAVAULT` não |
| 0028 | **Nenhum download depois do ponto sem volta**, e o pacote fica guardado no PC |
| 0029 | **A fonte lenta perde a vez**, o download mostra quanto falta, e o `--iso` fica guardado no PC |
| 0030 | **Um dispositivo serve a vários computadores**, e cada um tem a sua sondagem |
| 0031 | **A receita se recusa a rodar de novo, ou noutro computador** — as duas travas de S-7 |
| 0032 | **A receita volta ao Windows**, menos a do backup |
| 0033 | **A limpeza é a segunda operação que grava no disco do computador**, e a sondagem de depois é quem julga |

---

## 17. Glossário

O resumo do [`GLOSSARY.md`](GLOSSARY.md), que é a fonte: onde os dois divergirem, vale ele. **A coluna "Evitar dizer" vale para o código e os documentos, e não para o texto que o usuário lê.** A tela continua com o termo simples, como "ordem de boot", "PC" e "Verificacao:" (decisão de 10/12/2026).

| Termo | O que é | Evitar dizer |
|---|---|---|
| **Dispositivo** | O disco externo (SSD, HD ou pendrive) que carrega o Clonezilla e as imagens juntos, com as partições `ARCABOOT` e `ARCAVAULT`. O que separa um disco de um dispositivo é o `arca prepare` — e não haver sido comprado como tal, nem o tipo do aparelho | pendrive, mídia, unidade, drive |
| **Preparar** | Transformar um disco num dispositivo. É a **única** operação que destrói dados sem reiniciar | formatar, instalar, inicializar |
| **Pacote guardado** | A cópia conferida do zip do Clonezilla neste PC, em `%LOCALAPPDATA%\ARCA\`, de onde o `arca prepare` sem `--iso` tira o Clonezilla. Vem de um download ou de um `--iso` que passou no SHA256. É conferida pelo SHA256 a cada uso. **Não é a cópia de PR-3**, que mora no `ARCAVAULT` do dispositivo e que o passo 5 do próximo preparo apaga | cache, cópia local, pacote baixado, ISO |
| **`ARCABOOT`** | A partição FAT32 de onde o computador boota. Guarda o Clonezilla, o `grub.cfg` e o estado do job. **Sempre fora da imagem**. O rótulo é `ARCABOOT`, ou `ARCA-<texto>` quando o dispositivo tem nome (C-16) | partição de boot, EFI |
| **`ARCAVAULT`** | A partição NTFS onde as imagens e os logs ficam. É o que o Clonezilla monta como `/home/partimag` | repositório, storage, cofre |
| **Imagem** | Uma pasta no `ARCAVAULT` com o resultado de um `savedisk`. Nomeada por você, **nunca sobrescrita** | backup, snapshot, ponto de restauração |
| **Resíduo** | Pasta de imagem **sem `MD5SUMS`** — rastro de um backup interrompido. Não é imagem, e o ARCA nunca escreve por cima de uma | imagem corrompida, imagem parcial |
| **Descrição** | O que uma pasta do `ARCAVAULT` diz sobre si, num `arca-descricao.txt` dentro dela (L-3). **O ARCA nunca a escreve**: quem escreve é você, num bloco de notas. Sem o arquivo não há descrição, e isso nunca é erro. Aparece só no `arca list`, e nada julga por ela | comentário, nota, legenda, rótulo, anotação |
| **Computador** | Aquilo de onde uma imagem sai e para onde ela volta. Reconhecido pelo número único da placa-mãe, e não pelo nome. O nome é o que você deu a ele no `arca sondar`, e vale naquele dispositivo | máquina, PC, host, estação |
| **Apresentar** | Fazer um dispositivo conhecer um computador: dar-lhe um nome, criar no firmware dele a entrada de boot que falta e guardar a sondagem em nome dele. É o que o `arca sondar` faz | adotar, registrar, cadastrar, parear |
| **Receita** | A string que o Clonezilla executa sozinho no boot desatendido, gravada no `grub.cfg` a cada operação. Um pipe dentro dela invalida a string inteira | script, comando, configuração |
| **Trava** | Uma das duas conferências que a receita faz antes de rodar a operação, do outro lado do reinício (S-7): não roda o job cujo selo já está no `arca-fim.txt`, nem num computador que não seja o que armou. Recusando, não lê nem grava disco nenhum, e desliga | guarda, bloqueio, proteção |
| **Job** | Uma operação armada e ainda não colhida. Existe entre o reinício e a leitura do desfecho | tarefa, execução, operação pendente |
| **Operação** | O que a receita executa, e o que dá nome à pasta do desfecho: **backup**, **restauração**, **verificação**, **sondagem** ou **limpeza** | comando, ação, tarefa |
| **Sondagem** | A operação que descobre os discos deste computador e o apresenta ao dispositivo. Cada computador tem a sua. Não chama programa nenhum do Clonezilla, e é a única cujo pior caso não envolve gravação | scan, detecção, descoberta, inventário |
| **Sobra de outro sistema** | Um sistema de arquivos na linha do **disco inteiro** da lista de discos, e não numa partição — como o `zfs_member` que um Linux deixou no disco de um notebook. Com ela a imagem sai reprovada, e o `arca backup` recusa | marca (que é a do boot único), assinatura, resto |
| **Limpeza** | A operação que tira do disco a sobra de outro sistema (só o `zfs_member`), sonda de novo e volta ao Windows. Grava 16 bytes no disco do computador, pelo Clonezilla — a segunda operação que grava ali, depois da restauração | formatação, wipe, apagar o disco, faxina, reparo |
| **Oráculo** | O `blkdev.list` de onde sai o nome que o **Linux** dá ao disco. Duas fontes: o de dentro de cada imagem e o da sondagem deste computador. Havendo as duas, a sondagem ganha | mapa de discos, tabela, cache |
| **Colher** | Ler o que há no lugar do desfecho, julgá-lo pelo selo e dizer o que era. Encerra o job — **inclusive quando o que se encontra é nada**, que é uma resposta | verificar, conferir, finalizar |
| **Armar** | Gravar a receita no `grub.cfg` e marcar o boot único no firmware. **É o ponto sem volta** | agendar, disparar, configurar |
| **Desarmar** | Devolver o `grub.cfg` ao estado inerte e limpar a marca de boot único. Acontece **incondicionalmente** como primeiro passo de todo comando que arma | cancelar, limpar, resetar |
| **Boot único** | O `bootsequence` do `{fwbootmgr}`: a marca que manda o firmware bootar por uma entrada **no próximo reinício, uma vez só**. O firmware a consome ao usá-la | BootNext, boot temporário, agendamento de boot |
| **Ordem permanente** | O `displayorder` do `{fwbootmgr}`: por onde o computador boota quando ninguém pediu nada. Ela **é** a `BootOrder` da NVRAM, e tem quatro donos — nenhum deles é o ARCA armando | BootOrder, ordem de boot, boot padrão |
| **Estado inerte** | O `grub.cfg` sem `menuentry` do ARCA e com `set default="live-default"`, e o firmware sem `bootsequence`. Um dispositivo inerte boota no menu do Clonezilla e espera alguém | estado limpo, estado original, estado padrão |
| **`set default`** | A diretiva do `grub.cfg` que decide em que entrada o computador boota sozinho. É ela que faz o boot ser desatendido: o `menuentry` da receita, sozinho, só põe mais uma linha no menu | entrada padrão, boot padrão |
| **Selo** | Identificador aleatório gerado ao armar, embutido na receita e devolvido pelo Clonezilla junto do desfecho. **É o que liga um desfecho ao job que o produziu** — o relógio do Clonezilla não serve para isso | id, timestamp, marca de tempo |
| **Job fantasma** | Um desfecho encontrado no dispositivo que não pertence ao job pendente. Reconhecível porque o selo não bate | job órfão, estado sujo |
| **Desfecho** | Se a operação terminou ou não: `ARCA_BACKUP=OK`, `ARCA_RESTORE=FALHOU`… Escrito **em arquivo**, nunca em tela | resultado, status, saída |
| **Veredito** | O parecer do `ocs-chkimg` sobre a integridade de uma imagem: aprovada ou reprovada. **É independente do desfecho** | verificação, checagem, validação |
| **Conferência** | O que `arca verify` faz sem reiniciar: somar cada arquivo do `MD5SUMS` e comparar. Responde *"os bytes são os que o Clonezilla gravou?"* — e nunca *"esta imagem é restaurável?"* | verificação, validação, checksum |

---

## Licença

MIT. Ver `Cargo.toml`.

---

<sub>As telas marcadas como **execução real** ou **captura** neste documento estão preservadas em `recursos/capturas/`, com procedência registrada. As demais são reprodução determinística do que o código monta — e **reprodução não é captura**, distinção que este projeto paga para manter.</sub>
