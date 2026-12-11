//! S-1 como propriedade verificavel da arquitetura.
//!
//! O requisito diz que o ARCA nunca abre o disco de origem em acesso raw de
//! escrita. Isso nao e uma promessa que se guarda num comentario: e uma
//! propriedade do codigo, e este teste a cobra a cada build varrendo `src/`
//! atras das formas pelas quais o acesso raw entraria.
//!
//! Chamar `powercfg` ou `chkdsk` nao e acesso raw — sao operacoes do proprio
//! Windows, pelas quais o Windows responde. Quem lê e escreve setor e o
//! Clonezilla, do outro lado do reinicio.

#[path = "comum/arvore.rs"]
mod arvore;

use std::path::Path;

/// A linha numa forma em que as grafias de um mesmo caminho coincidem: em
/// minusculas, e com cada sequencia de barras invertidas reduzida a uma so.
///
/// O mesmo caminho de dispositivo chega ao fonte de dois jeitos — cru
/// (`r"..."`, duas barras no prefixo) ou escapado (`"..."`, quatro) —, e o
/// Windows nao distingue maiuscula de minuscula no nome. Ate 10/12/2026 a
/// varredura so casava a forma crua, com a caixa da documentacao, e as outras
/// passavam (WPC-704). Reduzir as barras faz das duas grafias uma so sem
/// precisar entender o que e string e o que e escape: a varredura continua de
/// texto, e continua burra.
fn como_o_windows_le(linha: &str) -> String {
    let mut saida = String::with_capacity(linha.len());
    let mut depois_de_barra = false;
    for caractere in linha.chars() {
        if caractere == '\\' {
            if !depois_de_barra {
                saida.push('\\');
            }
            depois_de_barra = true;
        } else {
            depois_de_barra = false;
            saida.extend(caractere.to_lowercase());
        }
    }
    saida
}

/// As marcas do acesso raw, ja na forma de [`como_o_windows_le`]. Montadas em
/// pedacos para que a varredura nao encontre a si mesma quando alguem apontar
/// o teste para o proprio arquivo.
fn marcas_proibidas() -> Vec<(String, &'static str)> {
    let barra = "\\";
    vec![
        (
            // O prefixo inteiro, e nao so o disco atras dele: o namespace de
            // dispositivos do Win32 e onde moram o disco fisico, a particao e
            // o volume aberto como volume (`C:` sem barra depois), e nada ali
            // e arquivo. Com ele proibido, um `{letra}:` montado em
            // `format!` nao escapa por nao ter letra escrita.
            format!("{barra}.{barra}"),
            "o namespace de dispositivos do Win32 — disco, particao e volume moram atras dele: S-1",
        ),
        (
            // Sozinho, e nao so com prefixo: o `DeviceID` do WMI traz o
            // caminho inteiro, e casar com esse nome no fonte e o que o
            // cabecalho de `src/adaptadores/windows/wmi.rs` diz que faria
            // o dado virar caminho.
            "physical".to_string() + "drive",
            "abrir um disco fisico por caminho de dispositivo e exatamente o que S-1 proibe",
        ),
        (
            // O prefixo do NT, que o Win32 aceita e repassa ao kernel sem
            // traduzir. Achado pela revisao da WPC-704 (10/12/2026): o `\??\C:`
            // nao contem o `\?\` do caminho longo, e passava.
            format!("{barra}??{barra}"),
            "o namespace de objetos do NT, onde o volume e o disco sao crus: S-1",
        ),
        (
            "global".to_string() + "root",
            "a passagem do namespace do Win32 para o do kernel, onde o disco e cru: S-1",
        ),
        (
            format!("{barra}?{barra}harddisk"),
            "caminho de dispositivo bruto: S-1",
        ),
        (
            "deviceio".to_string() + "control",
            "conversa direta com o driver do disco: S-1",
        ),
        (
            "ioctl_".to_string() + "disk",
            "codigo de controle de disco: S-1",
        ),
        (
            "setfilepointer".to_string() + "ex",
            "posicionamento por deslocamento so faz sentido em acesso raw: S-1",
        ),
        (
            "fsctl_".to_string() + "lock_volume",
            "travar o volume para escrever por baixo do sistema de arquivos: S-1",
        ),
    ]
}

/// Se a linha, ja normalizada, abre um volume inteiro pelo prefixo `\\?\`.
///
/// O `\\?\` e tambem o prefixo do caminho longo de **arquivo** — o
/// `md5sums.rs` fala dele, e `\\?\C:\Windows\...` e legitimo. O que separa os
/// dois e uma barra: o volume termina no `:` da letra (ou no `}` de um
/// `Volume{...}`), e o arquivo continua com `\` depois dele. Por isso este
/// prefixo nao entra sozinho em [`marcas_proibidas`], como o do namespace de
/// dispositivos entra.
fn abre_um_volume(normalizada: &str) -> bool {
    let prefixo = ["\\", "?", "\\"].concat();
    let fim_de_caminho = |caractere: char| {
        matches!(caractere, '\\' | '"' | '`' | '\'' | ')' | ',' | ';') || caractere.is_whitespace()
    };

    normalizada.match_indices(&prefixo).any(|(posicao, _)| {
        let resto = &normalizada[posicao + prefixo.len()..];
        let fim = resto.find(fim_de_caminho).unwrap_or(resto.len());
        let componente = &resto[..fim];
        let e_volume = componente.ends_with(':')
            || (componente.starts_with("volume{") && componente.ends_with('}'));
        e_volume && !resto[fim..].starts_with('\\')
    })
}

/// Por que esta linha fere S-1. Vazio quando nao fere.
fn motivos(linha: &str) -> Vec<String> {
    let normalizada = como_o_windows_le(linha);
    let mut motivos: Vec<String> = marcas_proibidas()
        .into_iter()
        .filter(|(marca, _)| normalizada.contains(marca.as_str()))
        .map(|(marca, porque)| format!("`{marca}` — {porque}"))
        .collect();
    if abre_um_volume(&normalizada) {
        motivos.push("um volume aberto como dispositivo, e nao um arquivo dentro dele: S-1".into());
    }
    motivos
}

#[test]
fn nenhuma_porta_abre_o_disco_em_modo_raw() {
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut arquivos = Vec::new();
    arvore::fontes(&raiz, &mut arquivos);

    assert!(!arquivos.is_empty(), "a varredura precisa achar fontes");

    let mut violacoes = Vec::new();

    for arquivo in &arquivos {
        let conteudo = std::fs::read_to_string(arquivo).expect("fonte legivel");
        for (numero, linha) in conteudo.lines().enumerate() {
            for motivo in motivos(linha) {
                violacoes.push(format!("{}:{}: {motivo}", arquivo.display(), numero + 1));
            }
        }
    }

    assert!(
        violacoes.is_empty(),
        "S-1 violado:\n{}",
        violacoes.join("\n")
    );
}

#[test]
fn as_tres_fronteiras_perigosas_estao_atras_de_portas() {
    let portas = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/portas");

    for fronteira in ["firmware.rs", "discos.rs", "arquivos.rs"] {
        assert!(
            portas.join(fronteira).exists(),
            "a fronteira {fronteira} precisa de uma porta para ter teste sem hardware"
        );
    }
}

/// Uma linha de Rust com marcadores no lugar do que a varredura procura, para
/// que as amostras abaixo nunca casem com este arquivo: `{.}` e `{?}` sao o
/// ponto e a interrogacao dos prefixos, e `{disco}`, `{DISCO}` e `{raiz}` sao
/// os nomes que [`marcas_proibidas`] tambem monta em pedacos.
fn amostra(modelo: &str) -> String {
    modelo
        .replace("{.}", ".")
        .replace("{?}", "?")
        .replace("{disco}", &("Physical".to_string() + "Drive"))
        .replace("{DISCO}", &("PHYSICAL".to_string() + "DRIVE"))
        .replace("{raiz}", &("GLOBAL".to_string() + "ROOT"))
}

#[test]
fn a_varredura_pega_cada_grafia_do_caminho_de_dispositivo() {
    // Uma varredura que nunca dispara passa em silencio. Cada linha aqui e uma
    // forma que escapava ate 10/12/2026, ou uma vizinha dela.
    for modelo in [
        // A forma que a varredura sempre pegou, para nao perde-la no caminho.
        r#"let disco = r"\\{.}\{disco}0";"#,
        // A mesma, escapada, e na caixa em que o WMI a devolve.
        r#"let disco = "\\\\{.}\\{disco}0";"#,
        r#"let disco = "\\\\{.}\\{DISCO}0";"#,
        // O outro prefixo.
        r#"let disco = r"\\{?}\{disco}0";"#,
        // O nome sozinho, para casar com o `DeviceID`.
        r#"if id.starts_with("{DISCO}") {"#,
        // O volume, com letra escrita ou montada, nos dois prefixos.
        r#"let volume = r"\\{.}\C:";"#,
        r#"let volume = "\\\\{.}\\c:";"#,
        r#"let volume = format!(r"\\{.}\{letra}:");"#,
        r#"let volume = r"\\{?}\C:";"#,
        r#"let volume = format!("\\\\{?}\\{letra}:");"#,
        r#"let volume = r"\\{?}\Volume{00000000-0000-0000-0000-000000000000}";"#,
        // O disco pelo namespace do kernel, e pela particao.
        r#"let cru = r"\\{?}\{raiz}\Device\Harddisk0\Partition0";"#,
        r#"let cru = r"\\{.}\Harddisk0Partition1";"#,
        r#"let cru = r"\\{?}\Harddisk0Partition1";"#,
        // O prefixo do NT, nas duas grafias.
        r#"let volume = r"\{?}{?}\C:";"#,
        r#"let volume = "\\{?}{?}\\C:";"#,
    ] {
        let linha = amostra(modelo);
        assert!(
            !motivos(&linha).is_empty(),
            "a varredura deixou passar: {linha}"
        );
    }
}

#[test]
fn a_varredura_deixa_passar_o_que_e_arquivo_e_nao_dispositivo() {
    for modelo in [
        // O caminho longo de arquivo, nas duas grafias.
        r#"let ferramenta = r"\\{?}\C:\Windows\System32\bcdedit.exe";"#,
        r#"let longo = "\\\\{?}\\C:\\Users\\arca";"#,
        r#"let raiz = r"\\{?}\Volume{00000000-0000-0000-0000-000000000000}\";"#,
        r#"let longo = format!(r"\\{?}\{}", caminho.display());"#,
        // A linha de `src/md5sums.rs` que fala do prefixo.
        r"/// normaliza acaba discutindo com o `\\{?}\` e com o `~1` do nome curto, e a",
        // O que o `bcdedit` escreve, e que o parser do firmware precisa ler.
        r#"device: r"partition=\Device\HarddiskVolume1".to_string(),"#,
        // Caminhos comuns.
        r#"let log = r"E:\ARCA-LOGS\arca-fim.txt";"#,
        r#"let eu = ".\\arca.exe";"#,
    ] {
        let linha = amostra(modelo);
        assert!(
            motivos(&linha).is_empty(),
            "a varredura acusou um caminho legitimo: {linha} — {:?}",
            motivos(&linha)
        );
    }
}
