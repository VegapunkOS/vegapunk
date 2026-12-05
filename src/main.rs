//! Process boundary: no logic lives here (000-ENG-01).

fn main() -> std::process::ExitCode {
    let mut stdin = std::io::stdin().lock();
    let mut stdout = std::io::stdout().lock();
    let mut stderr = std::io::stderr().lock();
    vegapunk::cli::run(
        std::env::args_os(),
        std::env::current_dir(),
        &mut stdin,
        &mut stdout,
        &mut stderr,
    )
    .into()
}
