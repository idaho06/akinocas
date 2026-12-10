// Shared with the build script through `include!`, so this file holds only the constant (no inner docs).

/// The main thread's stack size in bytes (8 MiB). The app parses, lays out and simplifies on the
/// UI thread, all recursively over the expression tree; Windows gives the main thread only 1 MiB,
/// which the deepest accepted input (`MAX_DEPTH`) overflows in debug builds. The build
/// script passes this size to the Windows linker; Linux's default main stack is already 8 MiB.
pub const MAIN_STACK_BYTES: usize = 8 * 1024 * 1024;
