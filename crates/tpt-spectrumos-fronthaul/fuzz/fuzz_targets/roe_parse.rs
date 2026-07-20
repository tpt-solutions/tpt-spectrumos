#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let _ = tpt_spectrumos_fronthaul::roe::RoeMessage::parse(data);
    let _ = tpt_spectrumos_fronthaul::roe::RoeHeader::parse(data);
});
