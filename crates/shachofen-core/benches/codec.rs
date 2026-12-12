use criterion::{BenchmarkId, Criterion, Throughput, criterion_group, criterion_main};
use shachofen_core::{decode, encode};
use std::io::sink;
fn bench(c: &mut Criterion) {
    let mut g = c.benchmark_group("v0");
    g.sample_size(10);
    for size in [1024, 1 << 20, 10 << 20] {
        let mut seed = 1517u32;
        let data: Vec<_> = (0..size)
            .map(|_| {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                (seed >> 24) as u8
            })
            .collect();
        let mut pgn = Vec::new();
        encode(&data[..], &mut pgn, &Default::default()).unwrap();
        g.throughput(Throughput::Bytes(size));
        g.bench_function(BenchmarkId::new("encode", size), |b| {
            b.iter(|| encode(&data[..], sink(), &Default::default()).unwrap())
        });
        g.bench_function(BenchmarkId::new("decode", size), |b| {
            b.iter(|| decode(&pgn[..], sink(), &Default::default()).unwrap())
        });
    }
    g.finish();
}
criterion_group!(benches, bench);
criterion_main!(benches);
