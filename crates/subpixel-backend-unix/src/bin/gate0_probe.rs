use subpixel_backend_unix::run_gate0_probe;

fn main() {
    let iterations = std::env::args()
        .nth(1)
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(100);

    match run_gate0_probe(iterations) {
        Ok(report) => {
            let json = serde_json::to_string_pretty(&report)
                .expect("Gate0ProbeReport should serialize cleanly");
            println!("{json}");
            if !report.tile_hash_benchmark.passes_under_2ms_median {
                eprintln!(
                    "WARNING: median tile hash latency {:.3} ms >= 2.0 ms target",
                    report.tile_hash_benchmark.median_ms
                );
                std::process::exit(2);
            }
        }
        Err(err) => {
            eprintln!("gate0-probe failed: {err}");
            std::process::exit(1);
        }
    }
}
