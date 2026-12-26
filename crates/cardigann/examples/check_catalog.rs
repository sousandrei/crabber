//! Check a local community archive without contacting any of its indexers.
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args_os()
        .nth(1)
        .ok_or("expected an archive path")?;
    let defs = cardigann::catalog(&std::fs::read(path)?)?;
    let supported: Vec<_> = defs.values().filter(|d| d.supported()).collect();
    println!("{} definitions, {} supported", defs.len(), supported.len());
    for def in supported {
        println!("{} ({})", def.id, def.language);
    }
    Ok(())
}
