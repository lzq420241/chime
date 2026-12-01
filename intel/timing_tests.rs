use super::*;
use chime_neural::{NeuralBeamCandidate, RerankResult, RouteAResult};

fn key(code: u16, ascii: u8) -> KeyEvent {
    KeyEvent {
        key_code: code,
        ascii_char: ascii,
        shift: false,
        has_command_or_ctrl: false,
        secure_input: false,
    }
}
fn fixture() -> (ChimeEngine, u64) {
    let mut e = ChimeEngine::default();
    e.config.emoji_suggestions = false;
    e.config.kaomoji_suggestions = false;
    e.config.neural_ghost_tab = false;
    e.config.smart_punct_ghost = false;
    let sid = e.create_session("com.apple.TextEdit");
    let s = e.sessions.iter_mut().find(|s| s.id == sid).unwrap();
    s.raw_buffer = "gui".into();
    s.full_sentence_keys = "gui".into();
    s.left_context = "广西的简称是".into();
    s.generation_id = 7;
    s.all_candidates = ["归", "贵", "桂", "鬼", "规", "龟", "轨", "柜"]
        .iter()
        .enumerate()
        .map(|(i, t)| Candidate {
            text: (*t).into(),
            score: -(i as f32),
            consumed_bytes: 3,
            kind: MatchKind::Exact,
        })
        .collect();
    (e, sid)
}
fn route(sid: u64, generation: u64, elapsed_ms: u64) -> RouteAResult {
    RouteAResult {
        session_id: sid,
        generation_id: generation,
        elapsed_ms,
        candidates: vec![NeuralBeamCandidate {
            text: "桂".into(),
            score: -1.0,
            lm_log_prob: -1.0,
            channel_cost: 0.0,
            is_exact: true,
            consumed_bytes: 3,
        }],
    }
}
fn apply(e: &mut ChimeEngine, sid: u64, r: RouteAResult) -> Option<EngineResponse> {
    e.apply_async_results(sid, vec![], vec![r], vec![])
}
#[test]
fn intel_cpu_late_context_result_promotes_first() {
    for elapsed in [250, 750, 3_200, 9_500] {
        let (mut e, sid) = fixture();
        let r = apply(&mut e, sid, route(sid, 7, elapsed)).unwrap();
        assert_eq!(r.candidates[0].text, "桂");
    }
}
#[test]
fn intel_cpu_stale_or_other_session_result_cannot_mutate_candidates() {
    let (mut e, sid) = fixture();
    assert!(apply(&mut e, sid, route(sid, 6, 500)).is_none());
    let other = e.create_session("com.apple.Notes");
    assert!(apply(&mut e, other, route(sid, 7, 500)).is_none());
    assert_eq!(
        e.sessions
            .iter()
            .find(|s| s.id == sid)
            .unwrap()
            .all_candidates[0]
            .text,
        "归"
    );
}
#[test]
fn intel_cpu_navigation_locks_entire_order_and_highlight() {
    for code in [0x30, 0x7B, 0x7C, 0x7D, 0x7E, 0x74, 0x79] {
        let (mut e, sid) = fixture();
        e.process_key(sid, key(code, 0), 100);
        let s = e.sessions.iter().find(|s| s.id == sid).unwrap();
        let before = (
            s.all_candidates.clone(),
            s.selected_global_idx,
            s.grid_expanded,
        );
        assert!(s.candidate_order_locked);
        assert!(apply(&mut e, sid, route(sid, 7, 900)).is_none());
        let s = e.sessions.iter().find(|s| s.id == sid).unwrap();
        assert_eq!(
            (
                s.all_candidates.clone(),
                s.selected_global_idx,
                s.grid_expanded
            ),
            before
        );
    }
}
#[test]
fn intel_cpu_paging_shortcuts_lock_order() {
    for ascii in [b'=', b'-', b'[', b']', b',', b'.'] {
        let (mut e, sid) = fixture();
        e.config.minus_equal_paging = true;
        e.config.bracket_paging = true;
        e.config.comma_period_paging = true;
        e.process_key(sid, key(0, ascii), 100);
        assert!(
            e.sessions
                .iter()
                .find(|s| s.id == sid)
                .unwrap()
                .candidate_order_locked
        );
        assert!(apply(&mut e, sid, route(sid, 7, 900)).is_none());
    }
}
#[test]
fn intel_cpu_stage2_obeys_same_interaction_guard() {
    for locked in [false, true] {
        let (mut e, sid) = fixture();
        e.sessions
            .iter_mut()
            .find(|s| s.id == sid)
            .unwrap()
            .candidate_order_locked = locked;
        let result = RerankResult {
            session_id: sid,
            generation_id: 7,
            bonus_scores: vec![0.0, 0.0, 100.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            elapsed_ms: 800,
        };
        let r = e.apply_async_results(sid, vec![result], vec![], vec![]);
        if locked {
            assert!(r.is_none());
        } else {
            assert_eq!(r.unwrap().candidates[0].text, "桂");
        }
    }
}
#[test]
fn intel_cpu_new_keystroke_unlocks_but_invalidates_old_result() {
    let (mut e, sid) = fixture();
    e.process_key(sid, key(0x7C, 0), 100);
    e.process_key(sid, key(0, b'h'), 100);
    let s = e.sessions.iter().find(|s| s.id == sid).unwrap();
    assert!(!s.candidate_order_locked);
    assert_eq!(s.generation_id, 8);
    assert!(apply(&mut e, sid, route(sid, 7, 900)).is_none());
}
#[test]
fn intel_cpu_commit_or_cancel_never_resurrects_late_result() {
    for code in [0x31, 0x35, 0x24] {
        let (mut e, sid) = fixture();
        let r = e.process_key(sid, key(code, 0), 100);
        if code == 0x31 {
            assert_eq!(r.committed_text, "归");
        }
        assert!(apply(&mut e, sid, route(sid, 7, 900)).is_none());
        assert!(
            !e.sessions
                .iter()
                .find(|s| s.id == sid)
                .unwrap()
                .is_composing()
        );
    }
    let (mut e, sid) = fixture();
    e.reset_session(sid);
    assert!(apply(&mut e, sid, route(sid, 7, 900)).is_none());
}
