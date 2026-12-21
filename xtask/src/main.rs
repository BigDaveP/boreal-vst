mod art;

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
    nice_plug_xtask::main()
}
