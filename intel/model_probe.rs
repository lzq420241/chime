//! Measure real-model CPU decoding without installing an input method.
use std::{path::Path, time::Instant};
use chime_neural::{SafetensorsReranker, ScoringMode};
use chime_phonetics::{FuzzyConfig, ShuangpinScheme};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let model = std::env::args().nth(1).expect("model directory");
    let start = Instant::now();
    let mut engine = SafetensorsReranker::load_dir(Path::new(&model))?;
    println!("loaded_ms={:.1} constrained={}", start.elapsed().as_secs_f64()*1000.0, engine.has_constrained_decoder());
    println!("cpu_dense={:?} active_bytes={:?} peak_bytes={:?}", std::env::var("CHIME_CPU_DENSE"), mlx_rs::memory::active_memory(), mlx_rs::memory::peak_memory());
    for (input, width) in [("nihao", 2), ("jintiantianqihenhao", 2), ("bangworeviewzhegepr", 2), ("nihao", 2)] {
        let start = Instant::now();
        let candidates = engine.decode_constrained("", "com.apple.TextEdit", input, ShuangpinScheme::Full,
            FuzzyConfig::default(), true, ScoringMode::ClosedSentence, width);
        println!("input={input} beam={width} ms={:.1} count={}", start.elapsed().as_secs_f64()*1000.0, candidates.len());
        if candidates.is_empty() || candidates.iter().any(|c| !c.score.is_finite()) {
            return Err("empty or nonfinite candidates".into());
        }
        if (input == "nihao" && candidates[0].text != "你好")
            || (input == "jintiantianqihenhao" && candidates[0].text != "今天天气很好") {
            return Err("CPU model regression: unexpected first candidate".into());
        }
        for c in candidates.iter().take(3) { println!("  {} score={:.4}", c.text, c.score); }
    }
    println!("MODEL_PROBE_PASSED");
    Ok(())
}
