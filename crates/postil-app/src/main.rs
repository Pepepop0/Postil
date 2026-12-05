use std::io;
use std::process::ExitCode;

use postil_app::secret_cli::{self, Invocation};
use postil_host::ports::KeyringSecrets;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match secret_cli::parse(&args) {
        Invocation::Gui => {
            postil_app::app::run();
            ExitCode::SUCCESS
        }
        Invocation::Usage => {
            eprintln!("{}", secret_cli::USAGE);
            ExitCode::from(2)
        }
        Invocation::SecretSet { extension, name } => {
            let target = (extension.as_str(), name.as_str());
            match secret_cli::set_secret(&KeyringSecrets, target, io::stdin()) {
                Ok(()) => ExitCode::SUCCESS,
                Err(message) => {
                    eprintln!("postil: {message}");
                    ExitCode::FAILURE
                }
            }
        }
    }
}
