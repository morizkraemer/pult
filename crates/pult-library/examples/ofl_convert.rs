//! Converts an Open Fixture Library JSON file to a Pult fixture type.
//! `cargo run -p pult-library --example ofl_convert -- <ofl.json> <Manufacturer>`
//! (used to refresh the bundled types in pult-core/fixtures).

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (Some(path), Some(man)) = (args.get(1), args.get(2)) else {
        eprintln!("usage: ofl_convert <ofl.json> <Manufacturer>");
        std::process::exit(2);
    };
    let json = std::fs::read(path).expect("read OFL file");
    let ft = pult_library::ofl::convert(&json, man).expect("convert");
    println!("{}", serde_json::to_string_pretty(&ft).unwrap());
}
