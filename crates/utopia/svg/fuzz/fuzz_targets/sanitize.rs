#![no_main]

use libfuzzer_sys::fuzz_target;

#[path = "../../tests/oracle/mod.rs"]
mod oracle;

fuzz_target!(|svg: &[u8]| {
    let _ = oracle::judge(svg);
});
