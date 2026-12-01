//! Exercise the actual session/worker path, including delayed selection, with a real CPU model.
use chime_core::{ChimeConfig, ChimeEngine, EngineResponse, KeyEvent};
use std::{
    path::Path,
    thread,
    time::{Duration, Instant},
};
fn key(ascii_char: u8, key_code: u16) -> KeyEvent {
    KeyEvent {
        ascii_char,
        key_code,
        shift: false,
        has_command_or_ctrl: false,
        secure_input: false,
    }
}
fn type_keys(e: &mut ChimeEngine, sid: u64, raw: &str, delay: u64) -> EngineResponse {
    let mut r = EngineResponse::default();
    let mut max_ms = 0;
    for b in raw.bytes() {
        let start = Instant::now();
        r = e.process_key(sid, key(b, 0), 100);
        max_ms = max_ms.max(start.elapsed().as_millis());
        thread::sleep(Duration::from_millis(delay));
    }
    println!(
        "keys={} delay_ms={delay} max_key_ms={max_ms} frame0_first={}",
        raw.len(),
        r.candidates.first().map_or("", |c| c.text.as_str())
    );
    assert!(max_ms < 500, "key handling blocked on CPU inference");
    r
}
fn await_first(e: &mut ChimeEngine, sid: u64, expected: &str, generation: u64) {
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(10) {
        thread::sleep(Duration::from_millis(50));
        if let Some(r) = e.poll_async_rerank(sid) {
            assert_eq!(
                r.generation_id, generation,
                "stale generation was published"
            );
            println!(
                "published_after_stop_ms={} first={}",
                start.elapsed().as_millis(),
                r.candidates[0].text
            );
            assert_eq!(r.candidates[0].text, expected);
            return;
        }
    }
    panic!("CPU result never reached the candidate bar");
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let model = std::env::args().nth(1).expect("model directory");
    let resources = std::env::args().nth(2).expect("app resources directory");
    let data = tempfile::tempdir()?;
    std::os::unix::fs::symlink(&model, data.path().join("neural"))?;
    let mut cfg = ChimeConfig::default();
    cfg.neural_ghost_tab = false;
    cfg.smart_punct_ghost = false;
    cfg.auto_check_updates = false;
    cfg.anti_jitter_ms = 60; // Existing installations must work without changing config.
    cfg.save(&data.path().join("config.toml"))?;
    let mut e = ChimeEngine::with_data_dir(data.path(), Some(Path::new(&resources)))?;
    assert!(e.status().neural_loaded);
    let sid = e.create_session("com.apple.TextEdit");
    e.sync_surrounding_context(sid, "广西的简称是");
    let r = type_keys(&mut e, sid, "gui", 80);
    await_first(&mut e, sid, "桂", r.generation_id);
    e.reset_session(sid);
    let r = type_keys(&mut e, sid, "gui", 30);
    let visible_first = r.candidates[0].text.clone();
    // Let inference complete, deliberately with NO UI poll. Space must commit what was visible.
    thread::sleep(Duration::from_secs(2));
    let committed = e.process_key(sid, key(b' ', 0x31), 100);
    assert_eq!(committed.committed_text, visible_first);
    assert!(
        e.poll_async_rerank(sid).is_none(),
        "late result resurrected committed preedit"
    );
    println!("unseen_result_commit_preserved=true");
    e.sync_surrounding_context(sid, "广西的简称是");
    type_keys(&mut e, sid, "gui", 30);
    let navigated = e.process_key(sid, key(0, 0x7C), 100);
    let selected = navigated.candidates[navigated.highlighted_index]
        .text
        .clone();
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(2) {
        thread::sleep(Duration::from_millis(100));
        assert!(
            e.poll_async_rerank(sid).is_none(),
            "navigation lock was overridden"
        );
    }
    let committed = e.process_key(sid, key(b' ', 0x31), 100);
    assert_eq!(committed.committed_text, selected);
    println!("navigation_selection_preserved=true");
    let sid = e.create_session("com.apple.Notes");
    let r = type_keys(&mut e, sid, "jintiantianqihenhao", 30);
    await_first(&mut e, sid, "今天天气很好", r.generation_id);
    // Start an expensive prefix, then resume typing while the actor is inside beam search.
    // It must cancel that obsolete search and deliver the latest complete sentence.
    let sid = e.create_session("com.apple.TextEdit");
    type_keys(&mut e, sid, "jintiantian", 30);
    thread::sleep(Duration::from_millis(400));
    let r = type_keys(&mut e, sid, "qihenhao", 30);
    await_first(&mut e, sid, "今天天气很好", r.generation_id);
    println!("inflight_prefix_preempted=true");
    println!("ENGINE_TIMING_PROBE_PASSED");
    Ok(())
}
