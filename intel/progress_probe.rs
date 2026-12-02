//! Verify indicator state against the real CPU actor, not a simulated delay.
use chime_core::{ChimeConfig, ChimeEngine, KeyEvent};
use std::{
    path::Path,
    thread,
    time::{Duration, Instant},
};
fn key(c: u8, code: u16) -> KeyEvent {
    KeyEvent {
        ascii_char: c,
        key_code: code,
        shift: false,
        has_command_or_ctrl: false,
        secure_input: false,
    }
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    let temp = tempfile::tempdir()?;
    std::os::unix::fs::symlink(&args[1], temp.path().join("neural"))?;
    let mut cfg = ChimeConfig::default();
    cfg.neural_ghost_tab = false;
    cfg.smart_punct_ghost = false;
    cfg.auto_check_updates = false;
    cfg.save(&temp.path().join("config.toml"))?;
    let mut e = ChimeEngine::with_data_dir(temp.path(), Some(Path::new(&args[2])))?;
    assert!(e.status().neural_loaded);
    let sid = e.create_session("com.apple.TextEdit");
    assert!(!e.candidate_adjustment_pending(sid));
    e.sync_surrounding_context(sid, "广西的简称是");
    for c in b"gui" {
        e.process_key(sid, key(*c, 0), 100);
    }
    assert!(
        e.candidate_adjustment_pending(sid),
        "queued generation must show progress"
    );
    let start = Instant::now();
    let mut received = false;
    while e.candidate_adjustment_pending(sid) && start.elapsed() < Duration::from_secs(12) {
        thread::sleep(Duration::from_millis(20));
        if let Some(r) = e.poll_async_rerank(sid) {
            assert_eq!(r.candidates[0].text, "桂");
            received = true;
        }
    }
    if let Some(r) = e.poll_async_rerank(sid) {
        assert_eq!(r.candidates[0].text, "桂");
        received = true;
    }
    assert!(received);
    assert!(
        !e.candidate_adjustment_pending(sid),
        "finished work must hide progress"
    );
    println!("PROGRESS_FINISHED_MS={}", start.elapsed().as_millis());
    e.reset_session(sid);
    assert!(!e.candidate_adjustment_pending(sid));
    for c in b"gui" {
        e.process_key(sid, key(*c, 0), 100);
    }
    assert!(e.candidate_adjustment_pending(sid));
    e.process_key(sid, key(0, 0x7c), 100);
    assert!(
        !e.candidate_adjustment_pending(sid),
        "locked candidates cannot still be adjusted"
    );
    e.reset_session(sid);
    for c in b"jintiantianqihenhao" {
        e.process_key(sid, key(*c, 0), 100);
    }
    assert!(e.candidate_adjustment_pending(sid));
    e.process_key(sid, key(b' ', 0x31), 100);
    assert!(!e.candidate_adjustment_pending(sid));
    for c in b"gui" {
        e.process_key(sid, key(*c, 0), 100);
    }
    assert!(e.candidate_adjustment_pending(sid));
    let other = e.create_session("com.apple.Notes");
    for c in b"nihao" {
        e.process_key(other, key(*c, 0), 100);
    }
    assert!(e.candidate_adjustment_pending(other));
    assert!(!e.candidate_adjustment_pending(sid));
    e.reset_session(other);
    assert!(!e.candidate_adjustment_pending(other));
    println!("CANDIDATE_PROGRESS_PROBE_PASSED");
    Ok(())
}
