//! Accept a world mesh only if all its weighted bones exist in the recorded rig.
use serde_json::Value;
use std::io::{self,BufRead};
fn main() {
    for line in io::stdin().lock().lines() {
        let (a,b,r):(Vec<String>,Vec<String>,Vec<usize>)=serde_json::from_str(&line.unwrap()).unwrap();
        let mapped:Option<Vec<_>>=r.iter().map(|&i|a.iter().position(|bone|bone==&b[i])).collect();
        println!("{}",serde_json::to_value(mapped).unwrap_or(Value::Null));
    }
}
