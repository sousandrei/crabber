//! Check a local community archive without contacting any of its indexers.
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args_os()
        .nth(1)
        .ok_or("expected an archive path")?;
    let defs = cardigann::catalog(&std::fs::read(&path)?)?;
    let blocked = std::env::args_os()
        .nth(2)
        .is_some_and(|arg| arg == "--blocked");
    let mut plans = std::collections::BTreeMap::new();
    let mut counts = std::collections::BTreeMap::new();
    let mut access = std::collections::BTreeMap::new();
    for definition in defs.values() {
        *access.entry(&definition.access).or_insert(0) += 1;
        if let Some(reason) = definition.blocker() {
            *counts.entry(reason).or_insert(0) += 1;
        } else {
            *plans.entry(&definition.access).or_insert(0) += 1;
        }
    }
    let supported: Vec<_> = defs.values().filter(|d| d.supported()).collect();
    println!("{} catalog entries {access:?}", defs.len());
    println!(
        "{} direct search plans (offline only) {plans:?}",
        supported.len()
    );
    for (reason, count) in counts {
        println!("{reason:?} blocked {count}");
    }
    if blocked {
        for definition in defs.values() {
            if let Some(reason) = definition.blocker() {
                println!("{} {reason:?}", definition.id);
            }
        }
    } else {
        for definition in supported {
            println!("{} ({})", definition.id, definition.language);
        }
    }
    Ok(())
}
