mod art;
mod pedal;

fn main() -> nice_plug_xtask::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("art") {
        let check = match &args[1..] {
            [] => false,
            [flag] if flag == "--check" => true,
            _ => {
                eprintln!("usage: cargo xtask art [--check]");
                std::process::exit(2);
            }
        };
        if let Err(message) = art::run(check) {
            eprintln!("{message}");
            std::process::exit(1);
        }
        return Ok(());
    }
    if args.first().map(String::as_str) == Some("pedal") {
        if args.len() < 2 {
            eprintln!("usage: cargo xtask pedal <folder>...");
            std::process::exit(2);
        }
        if let Err(message) = pedal::run(&args[1..]) {
            eprintln!("{message}");
            std::process::exit(1);
        }
        return Ok(());
    }
    nice_plug_xtask::main()
}
