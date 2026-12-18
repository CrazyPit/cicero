//! The program. Everything is in the library, so that tests can reach it.

use std::process::ExitCode;

fn main() -> ExitCode {
    // The reason is in the log.
    cicero::run().map_or(ExitCode::FAILURE, |()| ExitCode::SUCCESS)
}
