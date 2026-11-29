use std::env;

fn main() {
    if env::args().nth(1).as_deref() == Some("--version") {
        println!("hello 1.0.0");
    } else {
        println!("Hello from a locked EnvForge environment!");
    }
}
