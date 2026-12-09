//! O `arca.exe` leva dentro dele o runtime do C, e não o pede ao Windows.
//!
//! Em 09/12/2026, na conferência final em hardware (WPC-680), o `arca.exe` do
//! `ARCABOOT` não abriu num Windows recém-instalado no `CARR`:
//! `A execução de código não pode continuar porque VCRUNTIME140.dll não foi
//! encontrado`. O alvo MSVC do Rust liga o runtime do C dinamicamente por
//! padrão, e a DLL vem do Visual C++ Redistributable, que um Windows novo não
//! traz. Em todos os computadores onde o ARCA rodou até então, algum outro
//! programa já o tinha instalado, e por isso o defeito nunca apareceu.
//!
//! O computador de Windows recém-instalado não é caso raro: é o de quem acabou
//! de formatar e vai fazer o primeiro backup, e o de quem roda o ARCA do
//! dispositivo, sem instalar nada, num computador que ele nunca viu (§4.1). O
//! conserto é o `+crt-static` de `.cargo/config.toml`.
//!
//! O teste cobra a configuração, e não o binário: a suíte compila com as mesmas
//! `rustflags` do `arca.exe`, e o `cfg!` diz como esta compilação ligou o
//! runtime. Abrir o executável atrás da tabela de importação exigiria um
//! parser de PE, e uma dependência a mais para provar uma flag.
//!
//! O `assert!` mora num bloco `const` porque o `cfg!` é decidido na compilação:
//! sem a flag, quem reprova é o `cargo test` inteiro, já ao compilar este
//! arquivo, e não um teste entre mil.

#[test]
fn o_runtime_do_c_vai_dentro_do_executavel() {
    const {
        assert!(
            cfg!(target_feature = "crt-static"),
            "o runtime do C está ligado dinamicamente: o arca.exe vai pedir \
             VCRUNTIME140.dll e não abre num Windows recém-instalado. Confira o \
             `+crt-static` em .cargo/config.toml"
        );
    }
}
