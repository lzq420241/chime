use super::*;
fn rerank(generation_id: u64) -> ActorCmd {
    ActorCmd::Async(RerankJob {
        session_id: 1,
        generation_id,
        app_bundle_id: String::new(),
        left_context: String::new(),
        candidate_texts: vec![],
        scoring_mode: ScoringMode::ClosedSentence,
        dispatched_at: Instant::now(),
    })
}
fn beam(generation_id: u64) -> ActorCmd {
    ActorCmd::RouteATimedOrAsync {
        session_id: 1,
        generation_id,
        dispatched_at: Instant::now(),
        sync_reply_tx: flume::bounded(1).0,
        req: RouteADecodeRequest {
            app_bundle_id: String::new(),
            left_context: String::new(),
            raw_input: "nihao".into(),
            scheme: ShuangpinScheme::Full,
            fuzzy: FuzzyConfig::default(),
            pangu_spacing: true,
            scoring_mode: ScoringMode::ClosedSentence,
            beam_width: 2,
            extra_stage1_candidates: vec![],
            session_entities: vec![],
            dynamic_entities: vec![],
        },
    }
}
#[test]
fn intel_cpu_debounce_coalesces_across_rerank_and_beam_types() {
    let (tx, rx) = flume::bounded(8);
    tx.send(beam(2)).unwrap();
    tx.send(rerank(3)).unwrap();
    tx.send(beam(4)).unwrap();
    drop(tx);
    let mut pending = None;
    let latest = coalesce_cpu_typing(rerank(1), &rx, &mut pending);
    assert!(matches!(
        latest,
        ActorCmd::RouteATimedOrAsync {
            generation_id: 4,
            ..
        }
    ));
    assert!(pending.is_none());
}
#[test]
fn intel_cpu_debounce_preserves_control_command_and_reply() {
    let (tx, rx) = flume::bounded(8);
    let (reply_tx, reply_rx) = flume::bounded(1);
    tx.send(ActorCmd::MeanCharLogProb {
        left_context: String::new(),
        candidate_texts: vec![],
        reply_tx,
    })
    .unwrap();
    tx.send(beam(2)).unwrap();
    let mut pending = None;
    assert!(matches!(
        coalesce_cpu_typing(rerank(1), &rx, &mut pending),
        ActorCmd::Async(_)
    ));
    match pending.unwrap() {
        ActorCmd::MeanCharLogProb { reply_tx, .. } => reply_tx.send(vec![]).unwrap(),
        _ => panic!("control command lost"),
    }
    assert!(reply_rx.try_recv().is_ok());
    assert!(matches!(
        rx.try_recv().unwrap(),
        ActorCmd::RouteATimedOrAsync {
            generation_id: 2,
            ..
        }
    ));
}

#[test]
fn intel_cpu_last_actor_owner_joins_before_allocator_shutdown() {
    let (tx, rx) = flume::bounded::<()>(1);
    let done = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&done);
    let worker = std::thread::spawn(move || {
        assert!(rx.recv().is_err());
        flag.store(true, Ordering::Release);
    });
    let owner = Arc::new(CpuWorkerThread(Some(worker)));
    let last = Arc::clone(&owner);
    drop(owner);
    assert!(!done.load(Ordering::Acquire));
    drop(tx);
    drop(last);
    assert!(done.load(Ordering::Acquire));
}

#[test]
fn intel_cpu_beam_cancellation_observes_new_work_only_on_actor_thread() {
    assert!(!cpu_request_superseded());
    let (tx, rx) = flume::bounded(2);
    CPU_COMMAND_QUEUE.with(|slot| *slot.borrow_mut() = Some(rx.clone()));
    assert!(!cpu_request_superseded());
    tx.send(beam(2)).unwrap();
    assert!(cpu_request_superseded());
    rx.try_recv().unwrap();
    assert!(!cpu_request_superseded());
    CPU_COMMAND_QUEUE.with(|slot| *slot.borrow_mut() = None);
}

#[test]
fn intel_cpu_debounce_uses_latest_dispatch_deadline() {
    let now = Instant::now();
    let mut old = rerank(1);
    if let ActorCmd::Async(job) = &mut old {
        job.dispatched_at = now - Duration::from_secs(1);
    }
    let mut fresh = beam(2);
    if let ActorCmd::RouteATimedOrAsync { dispatched_at, .. } = &mut fresh {
        *dispatched_at = now;
    }
    assert_eq!(
        cpu_typing_deadline(&fresh).unwrap() - cpu_typing_deadline(&old).unwrap(),
        Duration::from_secs(1)
    );

    let (tx, rx) = flume::bounded(2);
    tx.send(ActorCmd::Ghost(GhostJob {
        session_id: 1,
        generation_id: 1,
        left_context: String::new(),
        enable_eagle: false,
        enable_smart_punct: false,
    })).unwrap();
    tx.send(fresh).unwrap();
    let latest = coalesce_cpu_typing(old, &rx, &mut None);
    assert!(matches!(latest, ActorCmd::RouteATimedOrAsync { generation_id: 2, .. }));
    assert!(Instant::now() >= now + Duration::from_millis(55));
}
