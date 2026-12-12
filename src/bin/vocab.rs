//! `masque-vocab` — read `.masque` files and say what the language does not
//! recognise in them.
//!
//! The static half of [`masque::widget::vocabulary`]: no host, no window,
//! no host state, so it runs over a whole repository's UI in a second and
//! names file, line and column. The files named are read as one
//! document, so a style map one file binds and another reads is followed
//! across. What it cannot see is a value it would have to run the
//! document to know (a parameter, a host value); that is the builder's
//! half, which a host turns on with
//! `RuntimeConfig::with_strict_vocabulary`.
//!
//! ```text
//! masque-vocab data/ui/*.masque
//! ```
//!
//! Exits non-zero when it found something, so a repository can put it in
//! CI before it is ready to put strictness in its own tests.

use std::process::ExitCode;

fn main() -> ExitCode {
    let files: Vec<String> = std::env::args().skip(1).collect();
    if files.is_empty() {
        eprintln!("usage: masque-vocab <file.masque> [file.masque ...]");
        return ExitCode::from(2);
    }

    // One corpus, not one file at a time: a name one file defines is
    // followed into it from every other, the way a document's imports
    // share its environment.
    let mut sources = Vec::new();
    for path in &files {
        match std::fs::read_to_string(path) {
            Ok(source) => sources.push((path.clone(), source)),
            Err(err) => {
                eprintln!("{path}: {err}");
                return ExitCode::from(2);
            }
        }
    }
    let mut total = 0usize;
    for violation in masque::widget::vocabulary::scan_sources(&sources) {
        println!("{violation}");
        total += 1;
    }

    match total {
        0 => {
            println!("{} file(s): nothing unrecognised", files.len());
            ExitCode::SUCCESS
        }
        n => {
            println!(
                "\n{n} unrecognised key(s) and value(s) in {} file(s)",
                files.len()
            );
            ExitCode::FAILURE
        }
    }
}
