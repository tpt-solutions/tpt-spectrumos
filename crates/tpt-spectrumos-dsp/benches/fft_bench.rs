//! Criterion benchmark: scalar vs. AVX2 (vs. AVX-512 when enabled) FFT
//! throughput over several transform sizes.
#![allow(missing_docs)]

use criterion::{criterion_group, criterion_main, Criterion};
use num_complex::Complex32;
use tpt_spectrumos_dsp::fft::Radix2Fft;
use tpt_spectrumos_dsp::FftEngine;
use tpt_spectrumos_dsp::SimdBackend;

fn bench_fft(c: &mut Criterion) {
    let mut group = c.benchmark_group("fft");
    for &n in &[64usize, 256, 1024] {
        let mut rng = tpt_spectrumos_testkit::XorShift::new(n as u64 + 1);
        let input: Vec<Complex32> = (0..n)
            .map(|_| Complex32::new(rng.next_unit(), rng.next_unit()))
            .collect();
        match n {
            64 => {
                let mut buf = [Complex32::new(0.0, 0.0); 64];
                buf.copy_from_slice(&input);
                group.bench_function("scalar_64", |b| {
                    b.iter(|| {
                        let mut x = buf;
                        Radix2Fft::<64>.forward(&mut x);
                        x
                    })
                });
                if tpt_spectrumos_dsp::Avx2Backend::is_available() {
                    use tpt_spectrumos_dsp::fft_simd::Avx2Fft;
                    group.bench_function("avx2_64", |b| {
                        b.iter(|| {
                            let mut x = buf;
                            Avx2Fft::<64>.forward(&mut x);
                            x
                        })
                    });
                }
            }
            256 => {
                let mut buf = [Complex32::new(0.0, 0.0); 256];
                buf.copy_from_slice(&input);
                group.bench_function("scalar_256", |b| {
                    b.iter(|| {
                        let mut x = buf;
                        Radix2Fft::<256>.forward(&mut x);
                        x
                    })
                });
                if tpt_spectrumos_dsp::Avx2Backend::is_available() {
                    use tpt_spectrumos_dsp::fft_simd::Avx2Fft;
                    group.bench_function("avx2_256", |b| {
                        b.iter(|| {
                            let mut x = buf;
                            Avx2Fft::<256>.forward(&mut x);
                            x
                        })
                    });
                }
            }
            1024 => {
                let mut buf = [Complex32::new(0.0, 0.0); 1024];
                buf.copy_from_slice(&input);
                group.bench_function("scalar_1024", |b| {
                    b.iter(|| {
                        let mut x = buf;
                        Radix2Fft::<1024>.forward(&mut x);
                        x
                    })
                });
                if tpt_spectrumos_dsp::Avx2Backend::is_available() {
                    use tpt_spectrumos_dsp::fft_simd::Avx2Fft;
                    group.bench_function("avx2_1024", |b| {
                        b.iter(|| {
                            let mut x = buf;
                            Avx2Fft::<1024>.forward(&mut x);
                            x
                        })
                    });
                }
            }
            _ => unreachable!(),
        }
    }
    group.finish();
}

criterion_group!(benches, bench_fft);
criterion_main!(benches);
