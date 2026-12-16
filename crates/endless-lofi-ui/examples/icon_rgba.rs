//! Emit the same small and large radio faces used in the app for tools/icon.py.
use std::io::{self, Write};
fn main() -> io::Result<()> {
    let mut stdout = io::stdout().lock();
    for size in [32, 64] {
        stdout.write_all(&endless_lofi_ui::stage::espresso::icon(size))?;
    }
    Ok(())
}
