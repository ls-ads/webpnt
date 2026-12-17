//! Browser adapter for Webpnt's HTTP timing distribution.
#[path = "../src/quantiles.rs"]
mod quantiles;

fn evaluate(text: &str) -> String {
    let mut samples = Vec::new();
    for token in text
        .split(|c: char| c.is_whitespace() || c == ',')
        .filter(|s| !s.is_empty())
    {
        match token.parse::<f64>() {
            Ok(x) if x.is_finite() && (0.0..=86_400_000.0).contains(&x) => samples.push(x),
            _ => {
                return "Enter milliseconds from 0 to 86400000 separated by spaces or commas."
                    .into()
            }
        }
    }
    if samples.is_empty() {
        return "Enter one or more timings in milliseconds.".into();
    }
    let [min, median, p95, max] = quantiles::distribution(&mut samples);
    format!("Samples  {}\nMin      {min:.2} ms\nMedian   {median:.2} ms\np95      {p95:.2} ms\nMax      {max:.2} ms",samples.len())
}

// Linkage safety: the four no_mangle names are unique in this standalone
// cdylib. Build it alone and instantiate each tool in its own WASM module.
// Integer-only interface. No imported functions, raw pointers or borrowed JS memory.
// Build with rustc --edition=2021 --crate-type cdylib --target wasm32-unknown-unknown
// -C opt-level=z -C panic=abort -C strip=symbols wasm/lab.rs -o lab.wasm
use std::cell::RefCell;

const LIMIT: usize = 4096;

thread_local! {
    static INPUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static OUTPUT: RefCell<String> = const { RefCell::new(String::new()) };
}

#[no_mangle]
pub extern "C" fn clear() {
    INPUT.with_borrow_mut(Vec::clear);
    OUTPUT.with_borrow_mut(String::clear);
}

#[no_mangle]
pub extern "C" fn push(byte: u32) {
    INPUT.with_borrow_mut(|input| {
        if input.len() <= LIMIT {
            input.push(u8::try_from(byte).unwrap_or(255));
        }
    });
}

#[no_mangle]
pub extern "C" fn run() -> u32 {
    let text = INPUT.with_borrow(|input| {
        if input.len() > LIMIT {
            return "Input exceeds 4096 UTF-8 bytes.".to_owned();
        }
        match std::str::from_utf8(input) {
            Ok(text) => evaluate(text),
            Err(_) => "Invalid UTF-8 input.".to_owned(),
        }
    });
    let len = text.len();
    OUTPUT.set(text);
    len as u32
}

#[no_mangle]
pub extern "C" fn get(index: u32) -> u32 {
    OUTPUT.with_borrow(|text| text.as_bytes().get(index as usize).copied().unwrap_or(0) as u32)
}
