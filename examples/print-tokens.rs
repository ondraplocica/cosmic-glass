//! Prints the default tokens, to start a token file from:
//! `cargo run --example print-tokens > ~/.config/glass/tokens.json`

fn main() {
    let json = serde_json::to_string_pretty(&cosmic_glass::Tokens::default())
        .expect("the default tokens serialise");
    println!("{json}");
}
