use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use ssh_core::error::CoreError;
use ssh_core::sftp::{ConflictPolicy, DualSftpClient, SftpEntryKind};
use ssh_core::ssh::{
    AuthMethod, ConnectConfig, HostKeyChallenge, HostKeyDecision, HostKeyPrompter,
    MemoryKnownHostsStore, SessionEvent, SshSession,
};
use tokio::sync::mpsc;
use zeroize::Zeroizing;

struct AcceptOncePrompter;

impl HostKeyPrompter for AcceptOncePrompter {
    fn verify(
        &self,
        _challenge: HostKeyChallenge,
    ) -> ssh_core::ssh::host_key::BoxFuture<'_, HostKeyDecision> {
        Box::pin(async { HostKeyDecision::AcceptOnce })
    }
}

async fn connect_test_session(port: u16) -> (SshSession, mpsc::UnboundedReceiver<SessionEvent>) {
    let known_hosts = Arc::new(MemoryKnownHostsStore::new());
    let prompter = Arc::new(AcceptOncePrompter);
    let (tx, rx) = mpsc::unbounded_channel();
    let cfg = ConnectConfig::new(
        "127.0.0.1",
        port,
        "testuser",
        AuthMethod::Password(Zeroizing::new("testpass".to_string())),
    );
    let session = SshSession::connect(cfg, known_hosts, prompter, tx)
        .await
        .expect("SSH connect should succeed");
    (session, rx)
}

#[tokio::test]
async fn sftp_list_dir_handles_spaces_quotes_symlinks_truncation_and_noperm() {
    let (session, _rx) = connect_test_session(2221).await;
    let sftp = DualSftpClient::new(session.ssh_handle());

    // 1. /srv contains space dir, quote dir, symlink to dir, bigdir, noperm
    let srv = sftp
        .list_dir("/srv", 500, true)
        .await
        .expect("list /srv ok");
    assert!(!srv.truncated);
    let team_docs = srv
        .entries
        .iter()
        .find(|e| e.name == "team docs")
        .expect("team docs present");
    assert!(team_docs.is_dir);
    assert_eq!(team_docs.full_path, "/srv/team docs");

    let symlink = srv
        .entries
        .iter()
        .find(|e| e.name == "symlink_docs")
        .expect("symlink_docs present");
    assert_eq!(symlink.kind, SftpEntryKind::Symlink);
    assert!(symlink.is_dir, "symlink to directory should resolve is_dir=true");

    // 2. Listing inside space directory works cleanly
    let nested = sftp
        .list_dir("/srv/team docs", 500, true)
        .await
        .expect("list /srv/team docs ok");
    assert!(nested.entries.iter().any(|e| e.name == "readme.txt"));
    assert!(nested.entries.iter().any(|e| e.name == "sub dir" && e.is_dir));

    // 3. Large directory (/srv/bigdir with 2000 files) respects truncation cap
    let big = sftp
        .list_dir("/srv/bigdir", 200, true)
        .await
        .expect("list /srv/bigdir ok");
    assert!(big.truncated);
    assert_eq!(big.entries.len(), 200);
    assert_eq!(big.total_seen, 2000);

    // 4. Permission denied returns distinct SftpPermissionDenied error
    let noperm = sftp.list_dir("/srv/noperm", 100, true).await;
    assert!(
        matches!(noperm, Err(CoreError::SftpPermissionDenied(_))),
        "expected SftpPermissionDenied, got {noperm:?}"
    );

    session.disconnect().unwrap();
}

#[tokio::test]
async fn sftp_disabled_server_degrades_gracefully_while_pty_works() {
    let (session, mut rx) = connect_test_session(2222).await;
    let sftp = DualSftpClient::new(session.ssh_handle());

    // SFTP must fail cleanly with SftpUnavailable
    let err = sftp
        .list_dir("/srv", 100, true)
        .await
        .expect_err("SFTP should fail on ssh-nosftp");
    assert!(
        matches!(err, CoreError::SftpUnavailable(_)),
        "expected SftpUnavailable, got {err:?}"
    );

    // Meanwhile the SSH PTY on the exact same session keeps working normally!
    session
        .send_input(b"echo PTY_STILL_ALIVE_WITHOUT_SFTP\n".to_vec())
        .unwrap();
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    let mut out = String::new();
    while tokio::time::Instant::now() < deadline && !out.contains("PTY_STILL_ALIVE_WITHOUT_SFTP") {
        if let Ok(Some(SessionEvent::Output { data, .. })) =
            tokio::time::timeout(Duration::from_millis(500), rx.recv()).await
        {
            session.ack_output(data.len());
            out.push_str(&String::from_utf8_lossy(&data));
        }
    }
    assert!(out.contains("PTY_STILL_ALIVE_WITHOUT_SFTP"));
    session.disconnect().unwrap();
}

#[tokio::test]
async fn sftp_atomic_upload_download_and_cancel_preserves_existing_file() {
    let (session, _rx) = connect_test_session(2221).await;
    let sftp = DualSftpClient::new(session.ssh_handle());

    let tmp_dir = std::env::temp_dir().join(format!("sshwork-sftp-test-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&tmp_dir).unwrap();

    // 1. Upload initial file v1
    let src_v1 = tmp_dir.join("sample.bin");
    let v1_bytes: Vec<u8> = (0..200_000u32).map(|i| (i % 251) as u8).collect();
    std::fs::write(&src_v1, &v1_bytes).unwrap();

    let target_filename = format!("atomic_{}.bin", uuid::Uuid::new_v4());
    let remote_target = format!("/home/testuser/upload_test/{target_filename}");
    let up1 = sftp
        .upload_file(
            &src_v1,
            &remote_target,
            ConflictPolicy::FailIfExists,
            "t1".into(),
            Arc::new(AtomicBool::new(false)),
            None,
        )
        .await
        .expect("initial upload should succeed");
    assert_eq!(up1.bytes_written, v1_bytes.len() as u64);

    // 2. FailIfExists rejects overwrite
    let conflict = sftp
        .upload_file(
            &src_v1,
            &remote_target,
            ConflictPolicy::FailIfExists,
            "t2".into(),
            Arc::new(AtomicBool::new(false)),
            None,
        )
        .await;
    assert!(matches!(conflict, Err(CoreError::SftpTargetExists(_))));

    // 3. Cancelled overwrite mid-stream preserves v1 intact and cleans up `.part` temp file!
    let src_big = tmp_dir.join("big_cancel.bin");
    let big_bytes = vec![0xAAu8; 8 * 1024 * 1024];
    std::fs::write(&src_big, &big_bytes).unwrap();

    let cancel_flag = Arc::new(AtomicBool::new(false));
    let cancel_trigger = Arc::clone(&cancel_flag);
    let (prog_tx, mut prog_rx) = mpsc::unbounded_channel();

    tokio::spawn(async move {
        if prog_rx.recv().await.is_some() {
            cancel_trigger.store(true, Ordering::Release);
        }
    });

    let cancelled_res = sftp
        .upload_file(
            &src_big,
            &remote_target,
            ConflictPolicy::Overwrite,
            "t3".into(),
            cancel_flag,
            Some(prog_tx),
        )
        .await;
    assert!(
        matches!(cancelled_res, Err(CoreError::TransferCancelled)),
        "expected TransferCancelled, got {cancelled_res:?}"
    );

    // Verify original v1 file is completely intact after cancelled overwrite
    let dl_after_cancel = tmp_dir.join("downloaded_v1.bin");
    sftp.download_file(
        &remote_target,
        &dl_after_cancel,
        "d1".into(),
        Arc::new(AtomicBool::new(false)),
        None,
    )
    .await
    .expect("download after cancel should succeed");
    assert_eq!(std::fs::read(&dl_after_cancel).unwrap(), v1_bytes);

    // Verify no leftover `.part` temp files remain for this target file
    let listing = sftp
        .list_dir("/home/testuser/upload_test", 500, true)
        .await
        .expect("list upload_test ok");
    let part_prefix = format!(".{target_filename}.termpulse.");
    assert!(
        !listing
            .entries
            .iter()
            .any(|e| e.name.starts_with(&part_prefix) && e.name.ends_with(".part")),
        "cancelled upload must clean up its own .part files: {:?}",
        listing.entries
    );

    // 4. Atomic Overwrite with v2 succeeds via posix-rename
    let src_v2 = tmp_dir.join("sample_v2.bin");
    let v2_bytes = b"atomic replacement version 2 payload!".to_vec();
    std::fs::write(&src_v2, &v2_bytes).unwrap();
    let up2 = sftp
        .upload_file(
            &src_v2,
            &remote_target,
            ConflictPolicy::Overwrite,
            "t4".into(),
            Arc::new(AtomicBool::new(false)),
            None,
        )
        .await
        .expect("atomic overwrite should succeed");
    assert!(up2.atomic_replaced, "OpenSSH 9.9 supports posix-rename atomic replace");

    let dl_v2 = tmp_dir.join("downloaded_v2.bin");
    sftp.download_file(
        &remote_target,
        &dl_v2,
        "d2".into(),
        Arc::new(AtomicBool::new(false)),
        None,
    )
    .await
    .expect("download v2 ok");
    assert_eq!(std::fs::read(&dl_v2).unwrap(), v2_bytes);

    let _ = std::fs::remove_dir_all(&tmp_dir);
    session.disconnect().unwrap();
}

#[tokio::test]
async fn sftp_large_upload_does_not_block_concurrent_meta_readdir() {
    let (session, _rx) = connect_test_session(2221).await;
    let sftp = Arc::new(DualSftpClient::new(session.ssh_handle()));

    // Create a 32MB local payload (large enough to sustain active transfer over local loopback)
    let tmp_dir = std::env::temp_dir().join(format!("sshwork-sftp-conc-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&tmp_dir).unwrap();
    let src_large = tmp_dir.join("large_32mb.bin");
    std::fs::write(&src_large, vec![0x5Au8; 32 * 1024 * 1024]).unwrap();

    let remote_path = format!("/home/testuser/upload_test/large_{}.bin", uuid::Uuid::new_v4());
    let (prog_tx, mut prog_rx) = mpsc::unbounded_channel();

    let upload_sftp = Arc::clone(&sftp);
    let upload_src = src_large.clone();
    let upload_remote = remote_path.clone();
    let upload_task = tokio::spawn(async move {
        upload_sftp
            .upload_file(
                &upload_src,
                &upload_remote,
                ConflictPolicy::Overwrite,
                "large1".into(),
                Arc::new(AtomicBool::new(false)),
                Some(prog_tx),
            )
            .await
    });

    // Wait until transfer has actively started streaming chunks
    prog_rx
        .recv()
        .await
        .expect("upload should emit first progress event");

    // Perform multiple live uncached SFTP-Meta directory listings concurrently with active upload
    for _ in 0..3 {
        let started = Instant::now();
        let res = sftp
            .list_dir("/srv/team docs", 100, true)
            .await
            .expect("concurrent SFTP-Meta list_dir must succeed without timeout");
        assert!(res.entries.iter().any(|e| e.name == "readme.txt"));
        assert!(
            started.elapsed() < Duration::from_secs(2),
            "meta list_dir took too long during upload: {:?}",
            started.elapsed()
        );
    }

    let outcome = upload_task
        .await
        .expect("upload task join")
        .expect("large upload should complete");
    assert_eq!(outcome.bytes_written, 32 * 1024 * 1024);

    let _ = std::fs::remove_dir_all(&tmp_dir);
    session.disconnect().unwrap();
}

#[tokio::test]
async fn sftp_crud_home_dir_mkdir_rename_and_recursive_delete() {
    let (session, _rx) = connect_test_session(2221).await;
    let sftp = DualSftpClient::new(session.ssh_handle());

    let home = sftp.home_dir().await.expect("home_dir ok");
    assert_eq!(home, "/home/testuser");

    let base_dir = format!("/home/testuser/upload_test/crud_{}", uuid::Uuid::new_v4());
    sftp.create_dir(&base_dir).await.expect("mkdir base ok");
    let renamed_dir = format!("{base_dir}_renamed");
    sftp.rename_path(&base_dir, &renamed_dir)
        .await
        .expect("rename dir ok");

    // Upload a local directory recursively into renamed_dir/nested
    let local_root = std::env::temp_dir().join(format!("sshwork-dir-up-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(local_root.join("sub")).unwrap();
    std::fs::write(local_root.join("a.txt"), b"hello a").unwrap();
    std::fs::write(local_root.join("sub").join("b.txt"), b"hello b").unwrap();

    let remote_nested = format!("{renamed_dir}/nested");
    let up = sftp
        .upload_dir_recursive(
            &local_root,
            &remote_nested,
            ConflictPolicy::Overwrite,
            "dir1".into(),
            Arc::new(AtomicBool::new(false)),
            None,
        )
        .await
        .expect("recursive dir upload ok");
    assert_eq!(up.bytes_written, 14);

    let sub_list = sftp
        .list_dir(&format!("{remote_nested}/sub"), 50, true)
        .await
        .expect("list nested/sub ok");
    assert!(sub_list.entries.iter().any(|e| e.name == "b.txt"));

    // Recursive delete cleans up entire tree
    sftp.delete_path(&renamed_dir, true)
        .await
        .expect("recursive delete ok");
    let check_gone = sftp.list_dir(&renamed_dir, 50, true).await;
    assert!(matches!(check_gone, Err(CoreError::SftpNotFound(_))));

    // Recursive download of `/srv/team docs` restores nested files accurately
    let dl_dir = std::env::temp_dir().join(format!("sshwork-dir-dl-{}", uuid::Uuid::new_v4()));
    let dl_out = sftp
        .download_dir_recursive(
            "/srv/team docs",
            &dl_dir,
            "dirdl1".into(),
            Arc::new(AtomicBool::new(false)),
            None,
        )
        .await
        .expect("recursive dir download ok");
    assert!(dl_out.bytes_written > 0);
    assert_eq!(
        std::fs::read_to_string(dl_dir.join("readme.txt")).unwrap().trim(),
        "Hello from team docs"
    );
    assert_eq!(
        std::fs::read_to_string(dl_dir.join("sub dir").join("notes.txt"))
            .unwrap()
            .trim(),
        "Nested space dir"
    );
    let _ = std::fs::remove_dir_all(&dl_dir);

    let _ = std::fs::remove_dir_all(&local_root);
    session.disconnect().unwrap();
}

#[tokio::test]
async fn sftp_concurrent_dir_upload_progress_and_inline_text_editor_roundtrip() {
    let (session, _rx) = connect_test_session(2221).await;
    let sftp = DualSftpClient::new(session.ssh_handle());

    // 1. Concurrent multi-file folder upload with aggregate progress check
    let local_root = std::env::temp_dir().join(format!("sshwork-fastdir-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(local_root.join("nested/deep")).unwrap();
    let mut expected_total = 0u64;
    for i in 0..12 {
        let content = format!("config-entry-{i}=value\n").repeat(200);
        expected_total += content.len() as u64;
        let p = if i % 2 == 0 {
            local_root.join(format!("cfg_{i}.conf"))
        } else {
            local_root.join("nested/deep").join(format!("sub_{i}.yaml"))
        };
        std::fs::write(p, content).unwrap();
    }

    let remote_dir = format!("/home/testuser/upload_test/fast_{}", uuid::Uuid::new_v4());
    let (prog_tx, mut prog_rx) = mpsc::unbounded_channel();
    let out = sftp
        .upload_dir_recursive(
            &local_root,
            &remote_dir,
            ConflictPolicy::Overwrite,
            "fastdir1".into(),
            Arc::new(AtomicBool::new(false)),
            Some(prog_tx),
        )
        .await
        .expect("concurrent dir upload ok");
    assert_eq!(out.bytes_written, expected_total);

    let mut events = Vec::new();
    while let Ok(ev) = prog_rx.try_recv() {
        events.push(ev);
    }
    assert!(!events.is_empty(), "should emit aggregate folder progress events");
    let last = events.last().unwrap();
    assert_eq!(last.total_bytes, expected_total);
    assert_eq!(last.transferred_bytes, expected_total);
    assert_eq!(last.files_total, Some(12));
    assert_eq!(last.files_done, Some(12));

    // 2. Inline remote text editor read + atomic write roundtrip
    let edit_target = format!("{remote_dir}/cfg_0.conf");
    let loaded = sftp
        .read_text_file(&edit_target, ssh_core::sftp::MAX_INLINE_EDIT_BYTES)
        .await
        .expect("read_text_file ok");
    assert!(loaded.content.contains("config-entry-0=value"));

    let updated_text = "# edited live inside TermPulse\nport=8080\n";
    let saved = sftp
        .write_text_file_atomic(&edit_target, updated_text)
        .await
        .expect("write_text_file_atomic ok");
    assert!(saved.atomic_replaced);
    assert_eq!(saved.bytes_written, updated_text.len() as u64);

    let reloaded = sftp
        .read_text_file(&edit_target, ssh_core::sftp::MAX_INLINE_EDIT_BYTES)
        .await
        .expect("re-read edited text ok");
    assert_eq!(reloaded.content, updated_text);

    // 3. Binary file containing NUL bytes must be rejected by read_text_file
    let local_bin = local_root.join("bin.dat");
    std::fs::write(&local_bin, [0u8, 1, 2, 3, 255]).unwrap();
    let remote_bin = format!("{remote_dir}/bin.dat");
    sftp.upload_file(
        &local_bin,
        &remote_bin,
        ConflictPolicy::Overwrite,
        "bin1".into(),
        Arc::new(AtomicBool::new(false)),
        None,
    )
    .await
    .expect("upload bin ok");
    let bin_err = sftp
        .read_text_file(&remote_bin, ssh_core::sftp::MAX_INLINE_EDIT_BYTES)
        .await;
    assert!(matches!(bin_err, Err(CoreError::InvalidArgument(_))));

    let _ = sftp.delete_path(&remote_dir, true).await;
    let _ = std::fs::remove_dir_all(&local_root);
    session.disconnect().unwrap();
}

#[tokio::test]
async fn sftp_resumable_upload_and_download_pause_resume_and_byte_integrity() {
    use ssh_core::sftp::TransferSignal;

    let (session, _rx) = connect_test_session(2221).await;
    let sftp = DualSftpClient::new(session.ssh_handle());

    let tmp_dir = std::env::temp_dir().join(format!("sshwork-resume-test-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&tmp_dir).unwrap();

    // 4 MB deterministic payload so multiple 256 KiB chunks flow and pause catches mid-stream
    let payload_len = 4 * 1024 * 1024usize;
    let payload: Vec<u8> = (0..payload_len)
        .map(|i| ((i.wrapping_mul(31).wrapping_add(7)) % 251) as u8)
        .collect();
    let src_file = tmp_dir.join("resumable_payload.bin");
    std::fs::write(&src_file, &payload).unwrap();

    let remote_name = format!("resume_{}.bin", uuid::Uuid::new_v4());
    let remote_path = format!("/home/testuser/upload_test/{remote_name}");

    // 1. Pause upload after first chunk -> TransferPaused & .part preserved on server
    let up_sig_1 = Arc::new(TransferSignal::new());
    let up_pause_trigger = Arc::clone(&up_sig_1);
    let (up_tx1, mut up_rx1) = mpsc::unbounded_channel();
    tokio::spawn(async move {
        if up_rx1.recv().await.is_some() {
            up_pause_trigger.request_pause();
        }
    });

    let up_paused = sftp
        .upload_file_resumable(
            &src_file,
            &remote_path,
            ConflictPolicy::Overwrite,
            "res-up-1".into(),
            up_sig_1,
            true,
            Some(up_tx1),
        )
        .await;
    assert!(
        matches!(up_paused, Err(CoreError::TransferPaused)),
        "expected TransferPaused on upload pause, got {up_paused:?}"
    );

    let part_prefix = format!(".{remote_name}.termpulse.r-");
    let listing_mid = sftp
        .list_dir("/home/testuser/upload_test", 500, true)
        .await
        .expect("list mid-resume ok");
    assert!(
        listing_mid
            .entries
            .iter()
            .any(|e| e.name.starts_with(&part_prefix) && e.name.ends_with(".part")),
        "paused resumable upload must preserve its .part file"
    );

    // 2. Resume upload -> picks up from partial offset and finishes cleanly
    let up_done = sftp
        .upload_file_resumable(
            &src_file,
            &remote_path,
            ConflictPolicy::Overwrite,
            "res-up-2".into(),
            Arc::new(TransferSignal::new()),
            true,
            None,
        )
        .await
        .expect("resumed upload should succeed");
    assert!(
        up_done.resumed_from_bytes.is_some_and(|n| n > 0),
        "expected resumed_from_bytes > 0, got {:?}",
        up_done.resumed_from_bytes
    );
    assert_eq!(up_done.bytes_written, payload_len as u64);

    // 3. Pause download mid-stream -> TransferPaused & local .part preserved
    let dst_file = tmp_dir.join("downloaded_resumed.bin");
    let dl_sig_1 = Arc::new(TransferSignal::new());
    let dl_pause_trigger = Arc::clone(&dl_sig_1);
    let (dl_tx1, mut dl_rx1) = mpsc::unbounded_channel();
    tokio::spawn(async move {
        if dl_rx1.recv().await.is_some() {
            dl_pause_trigger.request_pause();
        }
    });

    let dl_paused = sftp
        .download_file_resumable(
            &remote_path,
            &dst_file,
            "res-dl-1".into(),
            dl_sig_1,
            true,
            Some(dl_tx1),
        )
        .await;
    assert!(
        matches!(dl_paused, Err(CoreError::TransferPaused)),
        "expected TransferPaused on download pause, got {dl_paused:?}"
    );

    // 4. Resume download -> finishes from offset & matches exact 4 MB source byte-for-byte
    let dl_done = sftp
        .download_file_resumable(
            &remote_path,
            &dst_file,
            "res-dl-2".into(),
            Arc::new(TransferSignal::new()),
            true,
            None,
        )
        .await
        .expect("resumed download should succeed");
    assert!(
        dl_done.resumed_from_bytes.is_some_and(|n| n > 0),
        "expected download resumed_from_bytes > 0, got {:?}",
        dl_done.resumed_from_bytes
    );
    assert_eq!(dl_done.bytes_written, payload_len as u64);
    assert_eq!(std::fs::read(&dst_file).unwrap(), payload);

    let _ = sftp.delete_path(&remote_path, false).await;
    let _ = std::fs::remove_dir_all(&tmp_dir);
    session.disconnect().unwrap();
}
