//! Diagnostico: quanto da linha de comando do kernel o marco de 22/08 gastou?
//!
//! O §10.2.3 do PRD orca a linha contra o `COMMAND_LINE_SIZE` de 2048 e
//! reserva 512 para o `menuentry` base — numeros tirados das capturas feitas a
//! mao, quando nenhuma linha montada pelo ARCA tinha rodado. O marco em
//! hardware de 22/08/2026 rodou uma, e este exemplo a mede.
//!
//! # Por que ele reproduz em vez de ler
//!
//! O `grub.cfg` armado **nao existe mais**. O `arca resultado` desarma ao
//! colher (E8), e desarmar reescreve o arquivo: o original do marco foi
//! substituido pelo inerte as 21:14:50 de 22/08/2026, e o `desarme` nao guarda
//! copia. O que se pode fazer e reproduzir, e a reproducao e exata porque as
//! quatro entradas sao conhecidas: o `grub.cfg` inerte esta em
//! `recursos/capturas/` conferido por SHA256, e o nome, o disco e o selo estao
//! registrados no `estado.json` e no `arca.log`.
//!
//! **Reproducao nao e captura.** Ela prova o que o codigo de hoje gera, e nao
//! o que o computador bootou — a diferenca que este projeto ja pagou caro para
//! nomear (ADR-0003, ADR-0004, P-16). O que atesta que a linha reproduzida e a
//! que rodou e outra coisa, e ela e um original: o
//! `recursos/capturas/ocs-sr-linha-de-comando-2026-08-22.txt`, que o proprio
//! Clonezilla escreveu com o comando que executou.
//!
//! Rode com `cargo run --example orcamento_da_linha_do_kernel`. Nao precisa de
//! elevacao nem do dispositivo: e codigo puro sobre uma captura.
//!
//! Com `--arquivo`, imprime o `grub.cfg` armado reproduzido inteiro, em vez da
//! medicao.

use arca::grub;
use arca::menuentry;
use arca::nome::Nome;
use arca::receita::{Disco, Operacao, OperacaoPedida, Pedido, Receita, Selo};

const INERTE: &str = include_str!("../recursos/capturas/grub-inerte-arcaboot.cfg");

/// O teto do `COMMAND_LINE_SIZE` do kernel no x86_64, do §10.2.3.
const TETO: usize = 2048;
/// O que o §10.2.3 reserva para o `menuentry` base.
const RESERVADO: usize = 512;

/// O pedido do marco, como o `estado.json` e o `arca.log` o registram.
fn pedido_do_marco() -> Pedido {
    Pedido {
        computador: arca::duplos::placa_do_wpc(),
        operacao: OperacaoPedida::Backup {
            nome: Nome::novo("2026-08-22_Apps").expect("nome valido"),
            disco: Disco::novo("nvme0n1").expect("disco valido"),
        },
        selo: Selo::novo("7d2d2f5153625b38").expect("o selo que o arca-fim.txt devolveu"),
    }
}

/// A linha `$linux_cmd` de um bloco `menuentry`, sem recuo e sem terminador.
///
/// **O `trim` das duas pontas e o que se mede, e nao so o do fim.** O recuo do
/// bloco e do `grub.cfg`, e nao da linha que o kernel recebe: contá-lo inflaria
/// o orcamento do §10.2.3 por uma coisa que o `grub` nao entrega ao kernel.
fn linha_do_kernel(bloco: &str) -> &str {
    bloco
        .lines()
        .find(|linha| linha.trim_start().starts_with("$linux_cmd"))
        .expect("o bloco tem linha de comando do kernel")
        .trim()
}

fn main() {
    let receita = Receita::montar(&pedido_do_marco()).expect("a receita passa por C-2");
    let bloco = menuentry::derivar(INERTE, receita.parametros()).expect("o inerte tem o modelo");
    let armado = grub::armar(INERTE, &bloco).expect("arma");

    if std::env::args().any(|argumento| argumento == "--arquivo") {
        print!("{armado}");
        return;
    }

    let modelo = grub::bloco_com_id(INERTE, menuentry::ID_DO_MODELO).expect("ha modelo");
    let base = linha_do_kernel(&modelo);
    let armada = linha_do_kernel(&bloco);

    // Ate a WPC-675 a linha reproduzida era a que rodou. As travas de S-7
    // entraram depois do marco, e o titulo deixou de poder dizer isso: o
    // pedido e o do marco, e a receita e a do codigo de hoje.
    println!("═══ O PEDIDO DE 22/08/2026, COM A RECEITA DE HOJE ═══\n");
    println!("{armada}\n");

    println!("═══ O ORCAMENTO DO §10.2.3, CONTRA A MEDICAO ═══\n");
    println!("  {:<46} {:>6}", "Teto do kernel (COMMAND_LINE_SIZE)", TETO);
    println!(
        "  {:<46} {:>6}",
        "Reservado para o menuentry base", RESERVADO
    );
    println!(
        "  {:<46} {:>6}",
        "Sobra orcada para o que o ARCA gera",
        TETO - RESERVADO
    );
    println!();
    println!(
        "  {:<46} {:>6}",
        "Linha do `live-toram` — o menuentry base",
        base.len()
    );
    println!("  {:<46} {:>6}", "Linha armada, inteira", armada.len());
    println!();

    // Os dois numeros que o codigo de fato confere e a receita de fato gera. A
    // diferenca entre eles e o `ocs_live_run="bash -c '…'"` em volta, e o
    // limite incide sobre os parametros — nunca sobre a linha pronta.
    println!(
        "  {:<46} {:>6}",
        "Os 5 parametros do ARCA (o que se confere)",
        receita.parametros_do_grub().len()
    );
    println!(
        "  {:<46} {:>6}",
        "Receita sozinha (dentro do ocs_live_run)",
        receita.comando().len()
    );
    println!();
    println!(
        "  {:<46} {:>6}",
        "Folga da linha pronta contra o teto",
        TETO.saturating_sub(armada.len())
    );
    println!(
        "  {:<46} {:>5.0}%",
        "Do teto do kernel, gasto",
        armada.len() as f64 * 100.0 / TETO as f64
    );

    println!("\n═══ O PIOR CASO QUE B-2 AINDA DEIXA PASSAR ═══");
    // As tres que nomeiam imagem, e nao so o backup: desde a WPC-671 a
    // restauracao e a verificacao levam o `reboot` depois do miolo, e a mais
    // longa podia deixar de ser a de backup. Medido em 08/12/2026, continua
    // sendo: 1510 parametros, contra 1450 da verificacao e 1304 da restauracao.
    let nome_maximo = Nome::novo(&"A".repeat(arca::nome::LIMITE)).expect("o teto de B-2");
    let disco = Disco::novo("nvme0n1").expect("disco valido");
    for pedida in [
        OperacaoPedida::Backup {
            nome: nome_maximo.clone(),
            disco: disco.clone(),
        },
        OperacaoPedida::Restauracao {
            nome: nome_maximo.clone(),
            disco: disco.clone(),
        },
        OperacaoPedida::Verificacao {
            nome: nome_maximo.clone(),
        },
    ] {
        let operacao = pedida.tipo();
        let pior = Receita::montar(&Pedido {
            operacao: pedida,
            ..pedido_do_marco()
        })
        .expect("cabe, e e o que o §10.2.3 preve");
        let bloco_pior = menuentry::derivar(INERTE, pior.parametros()).expect("deriva");
        let linha_pior = linha_do_kernel(&bloco_pior);
        println!("\n  {}", operacao.nome());
        println!(
            "  {:<46} {:>6}",
            format!("Os 5 parametros, com o nome de {}", arca::nome::LIMITE),
            pior.parametros_do_grub().len()
        );
        println!(
            "  {:<46} {:>6}",
            format!("Receita sozinha, com o nome de {}", arca::nome::LIMITE),
            pior.comando().len()
        );
        println!("  {:<46} {:>6}", "Linha armada, inteira", linha_pior.len());
        println!(
            "  {:<46} {:>6}",
            "Folga da linha pronta contra o teto",
            TETO.saturating_sub(linha_pior.len())
        );
    }

    // A limpeza (WPC-677) nao leva nome de imagem, e o tamanho dela nao
    // depende de B-2: leva a placa duas vezes, na pasta dela e na da sondagem,
    // e o disco uma.
    let limpeza = Receita::montar(&Pedido {
        operacao: OperacaoPedida::Limpeza {
            disco: Disco::novo("nvme0n1").expect("disco valido"),
        },
        ..pedido_do_marco()
    })
    .expect("cabe");
    let bloco_limpeza = menuentry::derivar(INERTE, limpeza.parametros()).expect("deriva");
    let linha_limpeza = linha_do_kernel(&bloco_limpeza);
    println!("\n  {}", Operacao::Limpeza.nome());
    println!(
        "  {:<46} {:>6}",
        "Os 5 parametros",
        limpeza.parametros_do_grub().len()
    );
    println!("  {:<46} {:>6}", "Receita sozinha", limpeza.comando().len());
    println!(
        "  {:<46} {:>6}",
        "Linha armada, inteira",
        linha_limpeza.len()
    );
    println!(
        "  {:<46} {:>6}",
        "Folga da linha pronta contra o teto",
        TETO.saturating_sub(linha_limpeza.len())
    );
}
