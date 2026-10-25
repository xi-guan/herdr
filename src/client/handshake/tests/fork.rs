use super::*;

/// read as a protocol mismatch, this refusal would park Local as needing attention.
#[cfg(unix)]
#[test]
fn a_server_mid_handoff_refuses_with_its_shutdown_reason() {
    use interprocess::local_socket::traits::Listener as _;

    let path = std::env::temp_dir().join(format!(
        "herdr-handoff-handshake-{}.sock",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&path);
    let listener = crate::ipc::bind_private_local_listener(&path).unwrap();
    let mut client = crate::ipc::connect_local_stream(&path).unwrap();
    let mut server = listener.accept().unwrap();
    let _ = std::fs::remove_file(&path);
    protocol::write_message(
        &mut server,
        &ServerMessage::ServerShutdown {
            reason: Some(protocol::HANDOFF_SHUTDOWN_REASON.to_owned()),
        },
    )
    .unwrap();

    let err = do_handshake(
        &mut client,
        80,
        24,
        0,
        0,
        HandshakePixelCapabilities {
            exact_geometry: false,
            sgr_mouse: false,
        },
        Some((crate::protocol::ClientSurfaceSize { cols: 80, rows: 24 }, 0)),
        false,
        false,
        false,
        true,
        &AtomicBool::new(false),
    )
    .unwrap_err();

    assert!(matches!(
        err,
        ClientError::ServerShutdown { reason }
            if reason.as_deref() == Some(protocol::HANDOFF_SHUTDOWN_REASON)
    ));
}
