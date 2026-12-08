//! The command line (implementation-plan P9.3b; ADR 0031 §8): `akinocas file.acas` opens the
//! file, so the `.acas` file association of the Windows installer works.

use std::path::PathBuf;

/// The file to open from the command line `args` (the program name first, as
/// `std::env::args` gives them): the first argument after the program name that is not a
/// `--` flag; `None` when there is none.
pub fn file_argument(args: impl IntoIterator<Item = String>) -> Option<PathBuf> {
    let _ = args.into_iter();
    todo!("P9.3b: the file argument")
}
