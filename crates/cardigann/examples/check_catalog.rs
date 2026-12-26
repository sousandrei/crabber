//! Check a local community archive without contacting any of its indexers.
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args_os()
        .nth(1)
        .ok_or("expected an archive path")?;
    let defs = cardigann::catalog(&std::fs::read(&path)?)?;
    let mut counts = std::collections::BTreeMap::new();
    let mut access = std::collections::BTreeMap::new();
    for definition in defs.values() {
        *access.entry(&definition.access).or_insert(0) += 1;
        if let Some(reason) = definition.blocker() {
            *counts.entry(reason).or_insert(0) += 1;
        }
    }
    let supported: Vec<_> = defs.values().filter(|d| d.supported()).collect();
    println!("{} catalog entries {access:?}", defs.len());
    println!("{} direct search plans (offline only)", supported.len());
    for (reason, count) in counts {
        println!("{reason:?} blocked {count}");
    }
    for definition in supported {
        println!("{} ({})", definition.id, definition.language);
    }
    Ok(())
}
