//! eve: a continuous assistant, not a chat bot. This program is a module of
//! eef; it runs all the time in a sandbox and reaches the world only through
//! its line to eefn.
mod clock;
mod eef;
mod eve;
mod group;
mod habits;
mod memory;
mod mind;
mod name;
mod page;
mod settings;
mod sums;
mod tasks;
#[cfg(test)]
mod tests;
mod trial;
mod units;
mod watch;
mod world;

fn main() {
    let folder = std::env::args_os().nth(1).map(std::path::PathBuf::from);
    let Some(folder) = folder.filter(|folder| folder.is_dir()) else {
        eprintln!("eve is a module of eef; eefn starts it.");
        std::process::exit(2);
    };
    let mut line = eef::Line::open();
    let mut eve = eve::Eve::new(folder, Box::new(clock::Here), clock::now_ms);
    if let Err(why) = eve.start(&mut line) {
        eve.failed(&mut line, &why);
    }
    while let Some(happened) = line.next(eve.waits()) {
        if let Err(why) = eve.hear(&mut line, &happened) {
            eve.failed(&mut line, &why);
        }
    }
}
