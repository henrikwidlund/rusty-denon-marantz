//! Speed of the line decoder, the line parser, the event parser and the
//! now playing parser.

#![allow(clippy::unwrap_used, reason = "test code")]

use std::hint::black_box;

use criterion::{Criterion, Throughput, criterion_group, criterion_main};
use denon_marantz_heos_proto::{LineDecoder, Response};

const DATA: &str = include_str!("../tests/data/a10h.jsonl");

/// The lines of the test data, each ended by `\r\n`.
fn stream() -> Vec<u8> {
    DATA.lines()
        .flat_map(|line| line.bytes().chain(*b"\r\n"))
        .collect()
}

/// The lines of the test data that contain `text`.
fn lines_with(text: &str) -> Vec<&'static str> {
    DATA.lines().filter(|line| line.contains(text)).collect()
}

fn decode(c: &mut Criterion) {
    let data = stream();
    let mut group = c.benchmark_group("heos");
    group.throughput(Throughput::Bytes(data.len() as u64));

    group.bench_function("decode", |b| {
        let mut decoder = LineDecoder::new();
        b.iter(|| {
            decoder.decode(black_box(&data), |line| {
                black_box(line);
            });
        });
    });

    group.bench_function("decode_and_parse", |b| {
        let mut decoder = LineDecoder::new();
        b.iter(|| {
            decoder.decode(black_box(&data), |line| {
                let response = Response::parse(line).unwrap();
                black_box(response.event().unwrap());
            });
        });
    });

    group.bench_function("decode_in_64_byte_chunks", |b| {
        let mut decoder = LineDecoder::new();
        b.iter(|| {
            for part in black_box(&data).chunks(64) {
                decoder.decode(part, |line| {
                    black_box(line);
                });
            }
        });
    });
    group.finish();
}

/// Event lines and answers, one at a time.
fn events(c: &mut Criterion) {
    let lines = lines_with("\"event/");
    let progress = *lines
        .iter()
        .find(|line| line.contains("player_now_playing_progress"))
        .unwrap();
    let mut group = c.benchmark_group("heos_events");
    // Progress events come every few seconds while something plays.
    group.throughput(Throughput::Elements(1));
    group.bench_function("progress", |b| {
        b.iter(|| {
            let response = Response::parse(black_box(progress)).unwrap();
            black_box(response.event().unwrap());
        });
    });

    group.throughput(Throughput::Elements(lines.len() as u64));
    group.bench_function("all_events", |b| {
        b.iter(|| {
            for line in &lines {
                let response = Response::parse(black_box(line)).unwrap();
                black_box(response.event().unwrap());
            }
        });
    });

    // The answers that come after `player_now_playing_changed`.
    let answers = lines_with("\"player/get_now_playing_media\"");
    group.throughput(Throughput::Elements(answers.len() as u64));
    group.bench_function("now_playing", |b| {
        b.iter(|| {
            for line in &answers {
                let response = Response::parse(black_box(line)).unwrap();
                black_box(response.now_playing().unwrap());
            }
        });
    });
    group.finish();
}

criterion_group!(benches, decode, events);
criterion_main!(benches);
