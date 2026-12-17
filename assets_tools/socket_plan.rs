#[path = "../src/socket_layout.rs"]
mod socket_layout;
fn main() {
    for line in std::io::stdin().lines() {
        let line = line.unwrap();
        let (a,b) = line.split_once('|').unwrap();
        let source: Vec<_> = a.split_whitespace().collect();
        let target: Vec<_> = b.split_whitespace().collect();
        let slots = socket_layout::plan(&source, &target).expect("unsupported socket layout");
        println!("{}", slots.iter().map(|(name,i)| format!("{name}:{i}")).collect::<Vec<_>>().join(" "));
    }
}
