# Domain Docs

Como as engineering skills devem consumir a documentação de domínio deste repositório ao explorar o código.

## Antes de explorar, leia estes

- **`GLOSSARY.md`** na raiz do repositório, ou
- **`GLOSSARY-MAP.md`** na raiz, se existir: ele aponta para um `GLOSSARY.md` por contexto. Leia cada um que seja relevante ao tema.
- **`docs/adr/`**: leia os ADRs que tocam a área em que você está prestes a trabalhar. Em repositórios multi-context, verifique também `src/<context>/docs/adr/` para decisões restritas a um contexto.

Se algum desses arquivos não existir, **siga em silêncio**. Não sinalize a ausência; não sugira criá-los antecipadamente. A skill `/domain-modeling` (alcançada via `/grill-with-docs` e `/improve-codebase-architecture`) os cria de forma preguiçosa, quando termos ou decisões efetivamente forem resolvidos.

## Estrutura de arquivos

Repositório single-context (o caso da maioria — e o deste repositório):

```
/
├── GLOSSARY.md
├── docs/adr/
│   ├── 0001-selo-liga-job-ao-desfecho.md
│   ├── 0002-receita-como-string-no-grub.md
│   └── …
└── src/
```

Repositório multi-context (indicado pela presença de `GLOSSARY-MAP.md` na raiz):

```
/
├── GLOSSARY-MAP.md
├── docs/adr/                          ← decisões de escopo sistêmico
└── src/
    ├── ordering/
    │   ├── GLOSSARY.md
    │   └── docs/adr/                  ← decisões específicas do contexto
    └── billing/
        ├── GLOSSARY.md
        └── docs/adr/
```

## Onde este repositório diverge do formato das skills

A `/domain-modeling` traz um formato próprio para o glossário e para os ADRs. Os dois já existem aqui, mais antigos do que ela, e é a forma deles que vale:

- **Os dois são em português.** O `GLOSSARY.md` marca os sinônimos proibidos com `_Evitar_`, e não com `_Avoid_`. O título `## Language` fica como está.
- **Um termo carrega a distinção que o justifica**, com a data e o ADR quando ela custou a descobrir. Ao acrescentar ou afiar um termo, siga a forma dos vizinhos. Não encurte nem reformate os que já estão lá para caber nas "uma ou duas frases" do formato da skill.
- **Um ADR novo segue a forma dos que estão em `docs/adr/`**: o título afirma a decisão, o começo diz a data e o que ela revê ou faz nascer, e o corpo traz o que aconteceu e o que foi medido. O parágrafo único do modelo da skill não basta aqui. O número é o seguinte ao maior que existir.

## Use o vocabulário do glossário

Quando sua saída nomear um conceito de domínio (no título de um issue, numa proposta de refatoração, numa hipótese, no nome de um teste), use o termo como definido em `GLOSSARY.md`. Não derive para sinônimos que o glossário evita explicitamente.

Se o conceito de que você precisa ainda não está no glossário, isso é um sinal: ou você está inventando linguagem que o projeto não usa (reconsidere) ou existe uma lacuna real (anote-a para o `/domain-modeling`).

## Sinalize conflitos com ADRs

Se sua saída contradiz um ADR existente, exponha isso explicitamente em vez de sobrescrever em silêncio:

> _Contradiz o ADR-0007 (event-sourced orders), mas vale reabrir porque…_
