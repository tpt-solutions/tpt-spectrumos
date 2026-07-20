#![no_main]
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    // Parsers must never panic on arbitrary bytes.
    let _ = tpt_spectrumos_fronthaul::ecpri::EcpriMessage::parse(data);
    let _ = tpt_spectrumos_fronthaul::ecpri::EcpriHeader::parse(data);
});
