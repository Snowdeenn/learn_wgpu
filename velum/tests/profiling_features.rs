#[test]
fn scope_definition_is_available_to_downstream_crates() {
    let definition = velum::scope_definition!("external scope", "profiling tests");
    assert_eq!(definition.descriptor().name, "external scope");
    assert_eq!(definition.descriptor().category, "profiling tests");
}

#[cfg(feature = "profiling-cpu")]
#[test]
fn profile_scope_returns_a_cpu_scope() {
    let guard = velum::profile_scope!("external scope");
    assert!(!guard.is_active());
}

#[cfg(not(feature = "profiling-cpu"))]
#[test]
fn profile_scope_is_a_no_op_without_the_feature() {
    let _: () = velum::profile_scope!("disabled");
    let _: () = velum::profile_scope!(undefined_name(), undefined_category());
}

#[test]
fn frame_collection_respects_config_and_available_cpu_feature() {
    use velum::profiling::{
        CollectionStatus, FrameError, ProfilingConfig, begin_frame, complete_cpu_collection,
        cpu_collection_status, create_session, end_frame, finalize_frame,
    };

    for config in [ProfilingConfig::DISABLED, ProfilingConfig::FULL] {
        let mut session = create_session(config);
        let frame = begin_frame(&mut session).unwrap().frame().unwrap();
        let enabled = cfg!(feature = "profiling-cpu") && config.cpu;
        let expected = if enabled {
            CollectionStatus::Pending
        } else {
            CollectionStatus::Disabled
        };
        assert_eq!(cpu_collection_status(&session, frame).unwrap(), expected);
        end_frame(&mut session, frame).unwrap();
        let expected = if enabled {
            assert_eq!(
                finalize_frame(&mut session, frame).unwrap_err(),
                FrameError::CpuCollectionPending
            );
            complete_cpu_collection(&mut session, frame).unwrap();
            CollectionStatus::Complete
        } else {
            CollectionStatus::Disabled
        };
        let profile = finalize_frame(&mut session, frame).unwrap();
        assert_eq!(profile.cpu.status, expected);
        assert!(profile.cpu.threads.is_empty());
    }
}
