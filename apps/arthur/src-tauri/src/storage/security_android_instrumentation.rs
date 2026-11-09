//! REAL ANDROID instrumentation only; never a frontend API or release feature.
#[cfg(not(debug_assertions))]
compile_error!("android-identity-tests is forbidden in release builds");
use crate::sync::security::{
    android::{self, AndroidIdentity},
    identity::*,
    Result, SecurityError as E,
};
use crate::{runtime::NativeRuntime, storage::device_identity_store::OwnedDeviceIdentity};
use jni::{
    objects::JClass,
    sys::{jboolean, jint},
    JNIEnv,
};
use std::sync::{Arc, Barrier};
use uuid::Uuid;

fn require(value: bool) -> Result<()> {
    if value {
        Ok(())
    } else {
        Err(E::State)
    }
}
struct Key(AndroidIdentity);
impl Key {
    fn new() -> Result<Self> {
        Ok(Self(AndroidIdentity::slot(Uuid::new_v4())?))
    }
}
impl Drop for Key {
    fn drop(&mut self) {
        let _ = self.0.invalidate_identity();
    }
}
fn disposable(work: impl FnOnce(&Arc<NativeRuntime>) -> Result<()>) -> Result<()> {
    let root = android::bridge()?.test_directory()?;
    std::fs::create_dir(&root).map_err(|_| E::Storage)?;
    let outcome = (|| {
        let owner = NativeRuntime::acquire(&root).map_err(|_| E::Storage)?;
        // Explicit disposable fixture installation only. No production migration.
        owner
            .store()
            .connection
            .lock()
            .map_err(|_| E::Storage)?
            .execute_batch(include_str!("enrollment_candidate.sql"))
            .map_err(|_| E::Storage)?;
        owner
            .store()
            .connection
            .lock()
            .map_err(|_| E::Storage)?
            .execute_batch(include_str!("enrollment_e2.sql"))
            .map_err(|_| E::Storage)?;
        work(&owner)
    })();
    // root is generated here under the dedicated test application's cache only.
    let _ = std::fs::remove_dir_all(root);
    outcome
}
fn scenario(case: jint) -> Result<()> {
    // Even a debug harness refuses the user's production app id/data root.
    android::bridge()?.test_directory()?;
    match case {
        1 => std::thread::spawn(|| {
            // EB01-06/09/14/15/18: native-created thread, no Activity/WebView.
            let key = Key::new()?;
            let public = key.0.create_identity()?;
            require(public.sec1().len() == 65)?;
            require(key.0.public_identity()? == public)?;
            let reopened = AndroidIdentity::slot(key.0.metadata_slot())?;
            require(reopened.public_identity()? == public)?;
            let message = [0, 1, 127, 128, 255, 0];
            let other = Key::new()?;
            let other_public = other.0.create_identity()?;
            for domain in [
                Domain::Registry,
                Domain::EnrollmentReceipt,
                Domain::OriginalEvent,
                Domain::SessionReceipt,
            ] {
                let signature = reopened.sign_domain_separated(domain, &message)?;
                verify(&public, domain, &message, &signature)?;
                require(verify(&public, domain, &[1], &signature).is_err())?;
                require(verify(&other_public, domain, &message, &signature).is_err())?;
                let wrong = match domain {
                    Domain::Registry => Domain::OriginalEvent,
                    _ => Domain::Registry,
                };
                require(verify(&public, wrong, &message, &signature).is_err())?;
                let mut modified = signature;
                modified[0] ^= 1;
                require(verify(&public, domain, &message, &modified).is_err())?;
            }
            require(
                reopened
                    .sign_domain_separated(Domain::Registry, &vec![0; 1024 * 1024 + 1])
                    .is_err(),
            )?;
            require(AndroidIdentity::slot(Uuid::nil()).is_err())?;
            require(PublicIdentity::from_sec1(vec![4; 65]).is_err())?;
            key.0.invalidate_identity()?;
            require(matches!(reopened.public_identity(), Err(E::KeyUnavailable)))?;
            require(
                reopened
                    .sign_domain_separated(Domain::Registry, &message)
                    .is_err(),
            )?;
            // An exception must have been cleared; the next independent call succeeds.
            require(other.0.public_identity()? == other_public)
        })
        .join()
        .map_err(|_| E::State)?,
        2 => disposable(|owner| {
            // EB03/08/10: exact SQL/OS anchor and invalidation of cached handles.
            let identity = OwnedDeviceIdentity::initialize(owner.store())?;
            let cleanup = Key(AndroidIdentity::slot(identity.slot_for_instrumentation())?);
            let public = identity.public_identity()?;
            require(matches!(
                identity.sign_domain_separated(Domain::Registry, &vec![0; 1024 * 1024 + 1]),
                Err(E::Limit)
            ))?;
            let reopened = OwnedDeviceIdentity::reopen(owner.store())?;
            require(reopened.public_identity()? == public)?;
            let wrong = Key::new()?;
            let wrong_public = wrong.0.create_identity()?;
            {
                let c = owner.store().connection.lock().map_err(|_| E::Storage)?;
                c.execute(
                    "UPDATE e_identity SET slot=?1",
                    [wrong.0.metadata_slot().to_string()],
                )
                .map_err(|_| E::Storage)?;
            }
            require(
                reopened
                    .sign_domain_separated(Domain::Registry, b"synthetic")
                    .is_err(),
            )?;
            require(OwnedDeviceIdentity::reopen(owner.store()).is_err())?;
            require(wrong.0.public_identity()? == wrong_public)?;
            {
                let c = owner.store().connection.lock().map_err(|_| E::Storage)?;
                c.execute(
                    "UPDATE e_identity SET slot=?1",
                    [cleanup.0.metadata_slot().to_string()],
                )
                .map_err(|_| E::Storage)?;
            }
            identity.invalidate_identity()?;
            require(
                reopened
                    .sign_domain_separated(Domain::Registry, b"synthetic")
                    .is_err(),
            )?;
            require(OwnedDeviceIdentity::reopen(owner.store()).is_err())?;
            require(OwnedDeviceIdentity::initialize(owner.store()).is_err())
        }),
        3 => disposable(|owner| {
            // EB11: OS create succeeds, SQL publication fails, marker survives.
            owner.store().connection.lock().map_err(|_| E::Storage)?.execute_batch(
                "CREATE TRIGGER e2b_fail_activation BEFORE UPDATE ON e_identity BEGIN SELECT RAISE(ABORT,'fixture'); END;"
            ).map_err(|_| E::Storage)?;
            require(OwnedDeviceIdentity::initialize(owner.store()).is_err())?;
            let slot: String = owner
                .store()
                .connection
                .lock()
                .map_err(|_| E::Storage)?
                .query_row(
                    "SELECT slot FROM e_identity WHERE state='creating'",
                    [],
                    |r| r.get(0),
                )
                .map_err(|_| E::Storage)?;
            let cleanup = Key(AndroidIdentity::slot(
                Uuid::parse_str(&slot).map_err(|_| E::Invalid)?,
            )?);
            let original = cleanup.0.public_identity()?;
            require(OwnedDeviceIdentity::reopen(owner.store()).is_err())?;
            require(OwnedDeviceIdentity::initialize(owner.store()).is_err())?;
            require(cleanup.0.public_identity()? == original)
        }),
        4 => disposable(|owner| {
            // EB11: a marker without an OS key is recovery, never re-creation.
            let slot = Uuid::new_v4();
            owner
                .store()
                .connection
                .lock()
                .map_err(|_| E::Storage)?
                .execute(
                    "INSERT INTO e_identity VALUES(1,?1,NULL,'creating')",
                    [slot.to_string()],
                )
                .map_err(|_| E::Storage)?;
            require(OwnedDeviceIdentity::reopen(owner.store()).is_err())?;
            require(OwnedDeviceIdentity::initialize(owner.store()).is_err())?;
            require(AndroidIdentity::slot(slot)?.public_identity().is_err())
        }),
        5 => disposable(|owner| {
            // EB12: crash after invalidation marker, before OS deletion.
            let identity = OwnedDeviceIdentity::initialize(owner.store())?;
            let cleanup = Key(AndroidIdentity::slot(identity.slot_for_instrumentation())?);
            let public = cleanup.0.public_identity()?;
            owner
                .store()
                .connection
                .lock()
                .map_err(|_| E::Storage)?
                .execute("UPDATE e_identity SET state='invalidated'", [])
                .map_err(|_| E::Storage)?;
            require(cleanup.0.public_identity()? == public)?;
            require(
                identity
                    .sign_domain_separated(Domain::Registry, b"synthetic")
                    .is_err(),
            )?;
            require(OwnedDeviceIdentity::reopen(owner.store()).is_err())?;
            require(OwnedDeviceIdentity::initialize(owner.store()).is_err())
        }),
        6 => disposable(|owner| {
            // EB13: both calls start together; owner lock orders complete sign vs marker.
            let identity = OwnedDeviceIdentity::initialize(owner.store())?;
            let _cleanup = Key(AndroidIdentity::slot(identity.slot_for_instrumentation())?);
            let public = identity.public_identity()?;
            let start = Barrier::new(2);
            std::thread::scope(|scope| -> Result<()> {
                let signing = scope.spawn(|| {
                    start.wait();
                    identity.sign_domain_separated(Domain::Registry, b"synthetic")
                });
                start.wait();
                identity.invalidate_identity()?;
                if let Ok(signature) = signing.join().map_err(|_| E::State)? {
                    verify(&public, Domain::Registry, b"synthetic", &signature)?;
                }
                require(
                    identity
                        .sign_domain_separated(Domain::Registry, b"synthetic")
                        .is_err(),
                )
            })
        }),
        7 => {
            // EB16: independent global refs, explicit close, no stale JNI handle use.
            let isolated = android::bridge()?.isolated()?;
            let key = Key::new()?;
            let public = key.0.create_identity()?;
            isolated.validate(public.sec1())?;
            isolated.close();
            require(isolated.validate(public.sec1()).is_err())?;
            require(key.0.public_identity()? == public)
        }
        8 => {
            // EB17: actual Android implementation verifies committed CNG public fixture.
            let fields: std::collections::BTreeMap<_, _> = include_str!(
                "../../gen/android/app/src/androidTest/assets/identity-cng-public.properties"
            )
            .lines()
            .filter_map(|l| l.split_once('='))
            .collect();
            fn hex(s: &str) -> Vec<u8> {
                (0..s.len())
                    .step_by(2)
                    .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
                    .collect()
            }
            let key = PublicIdentity::from_sec1(hex(fields["public"]))?;
            for (name, domain) in [
                ("Registry", Domain::Registry),
                ("EnrollmentReceipt", Domain::EnrollmentReceipt),
                ("OriginalEvent", Domain::OriginalEvent),
                ("SessionReceipt", Domain::SessionReceipt),
            ] {
                verify(&key, domain, &hex(fields["message"]), &hex(fields[name]))?;
            }
            Ok(())
        }
        9 => disposable(|owner| {
            // EB20: real bridge/key availability cannot mint channel authorization.
            let identity = OwnedDeviceIdentity::initialize(owner.store())?;
            let _cleanup = Key(AndroidIdentity::slot(identity.slot_for_instrumentation())?);
            let peer = identity.public_identity()?.peer_id();
            require(
                crate::sync::TrustVerifier::verify(
                    &crate::sync::ClosedTrust,
                    &crate::sync::PeerHello {
                        network: Uuid::new_v4(),
                        session: Uuid::new_v4(),
                        local: peer,
                        peer,
                        epoch: 1,
                    },
                )
                .is_err(),
            )?;
            require(crate::sync::security::enrollment::live_pairing().is_err())?;
            require(
                crate::sync::security::transport::ClosedLan
                    .dial("192.168.1.2:7431")
                    .is_err(),
            )?;
            require(
                owner
                    .store()
                    .connection
                    .lock()
                    .map_err(|_| E::Storage)?
                    .query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
                    .map_err(|_| E::Storage)?
                    == 10,
            )
        }),
        10 => disposable(|owner| {
            // EB09: an active SQL anchor cannot regenerate a missing OS key.
            let identity = OwnedDeviceIdentity::initialize(owner.store())?;
            let cleanup = Key(AndroidIdentity::slot(identity.slot_for_instrumentation())?);
            cleanup.0.invalidate_identity()?;
            require(identity.public_identity().is_err())?;
            require(
                identity
                    .sign_domain_separated(Domain::Registry, b"synthetic")
                    .is_err(),
            )?;
            require(OwnedDeviceIdentity::reopen(owner.store()).is_err())?;
            require(OwnedDeviceIdentity::initialize(owner.store()).is_err())?;
            require(cleanup.0.public_identity().is_err())
        }),
        11 => disposable(|owner| {
            // EB08/15: malformed durable slot and public anchor are refused.
            let identity = OwnedDeviceIdentity::initialize(owner.store())?;
            let cleanup = Key(AndroidIdentity::slot(identity.slot_for_instrumentation())?);
            owner
                .store()
                .connection
                .lock()
                .map_err(|_| E::Storage)?
                .execute(
                    "UPDATE e_identity SET slot=?1",
                    [cleanup.0.metadata_slot().simple().to_string()],
                )
                .map_err(|_| E::Storage)?;
            require(OwnedDeviceIdentity::reopen(owner.store()).is_err())?;
            owner
                .store()
                .connection
                .lock()
                .map_err(|_| E::Storage)?
                .execute(
                    "UPDATE e_identity SET slot=?1,key=zeroblob(65)",
                    [cleanup.0.metadata_slot().to_string()],
                )
                .map_err(|_| E::Storage)?;
            require(OwnedDeviceIdentity::reopen(owner.store()).is_err())?;
            require(
                identity
                    .sign_domain_separated(Domain::Registry, b"synthetic")
                    .is_err(),
            )
        }),
        12 => disposable(|owner| {
            // Real Android registry reconstruction, local OS binding and revocation.
            use crate::sync::security::enrollment::{Action, Role};
            let identity = OwnedDeviceIdentity::initialize(owner.store())?;
            let _cleanup = Key(AndroidIdentity::slot(identity.slot_for_instrumentation())?);
            let peer = Key::new()?;
            let public = peer.0.create_identity()?;
            let local = identity.public_identity()?.peer_id();
            let registry =
                crate::storage::enrollment_store::NetworkRegistry::candidate(owner.store())?;
            registry.create_network(&identity)?;
            let grant = registry.next(
                Action::Grant {
                    device: public.clone(),
                    role: Role::Member,
                    capabilities: 3,
                    enrollment: Uuid::new_v4(),
                    expires: 1000,
                    origins: vec![Uuid::new_v4()],
                },
                &identity,
            )?;
            registry.apply(&grant)?;
            registry.binding(local, &public, 10)?;
            let revoke = registry.next(
                Action::Revoke {
                    device: public.clone(),
                },
                &identity,
            )?;
            registry.apply(&revoke)?;
            require(registry.binding(local, &public, 10).is_err())?;
            identity.invalidate_identity()?;
            require(registry.binding(local, &public, 10).is_err())
        }),
        13 => {
            // EB11/12: actual owner/connection teardown and disk reopen for each marker.
            for mode in 0..3 {
                let root = android::bridge()?.test_directory()?;
                std::fs::create_dir(&root).map_err(|_| E::Storage)?;
                let result = (|| {
                    let cleanup = Key::new()?;
                    let mut original = None;
                    {
                        let owner = NativeRuntime::acquire(&root).map_err(|_| E::Storage)?;
                        let c = owner.store().connection.lock().map_err(|_| E::Storage)?;
                        c.execute_batch(include_str!("enrollment_candidate.sql"))
                            .map_err(|_| E::Storage)?;
                        c.execute(
                            "INSERT INTO e_identity VALUES(1,?1,NULL,'creating')",
                            [cleanup.0.metadata_slot().to_string()],
                        )
                        .map_err(|_| E::Storage)?;
                        drop(c);
                        if mode > 0 {
                            original = Some(cleanup.0.create_identity()?);
                        }
                        if mode == 2 {
                            owner
                                .store()
                                .connection
                                .lock()
                                .map_err(|_| E::Storage)?
                                .execute(
                                    "UPDATE e_identity SET key=?1,state='invalidated'",
                                    [original.as_ref().ok_or(E::State)?.sec1()],
                                )
                                .map_err(|_| E::Storage)?;
                        }
                    }
                    let owner = NativeRuntime::acquire(&root).map_err(|_| E::Storage)?;
                    require(OwnedDeviceIdentity::reopen(owner.store()).is_err())?;
                    require(OwnedDeviceIdentity::initialize(owner.store()).is_err())?;
                    match original {
                        Some(public) => require(cleanup.0.public_identity()? == public),
                        None => require(cleanup.0.public_identity().is_err()),
                    }
                })();
                let _ = std::fs::remove_dir_all(root);
                result?;
            }
            Ok(())
        }
        14 => super::security_tls_tests::native_signatures(),
        15 => super::security_tls_tests::scheme_input(),
        16 => super::security_tls_tests::lifecycle(),
        17 => super::security_tls_tests::mutual_tls(),
        18 => super::security_tls_tests::composition_checks(),
        19 => crate::sync::security::possession::confirmation_cases(),
        20 => crate::sync::security::possession::negative_cases(),
        21 => super::security_pairing_tests::attempts_and_wrong_code(),
        22 => super::security_pairing_tests::concurrent_reservations_and_restart(),
        23 => super::security_pairing_tests::approval_exact_key_consumed_and_atomic(),
        24 => super::security_pairing_tests::expiry_and_native_key_loss(),
        25 => super::security_pairing_tests::actual_context_and_initial_pin_substitution(),
        26 => super::security_tls_tests::tls_hash_inputs(),
        27 => super::security_tls_tests::reverse_tls_roles(),
        28 => super::security_pairing_tests::reservation_substitution(),
        29 => super::security_pairing_tests::dormant_transport_no_effects(),
        30 => super::security_pairing_tests::stale_ticket_preserves_code(),
        31 => super::security_pairing_tests::n7b_dormant_owner_no_effects(),
        32 => {
            let result = crate::sync::security::route_observer::acquire(
                "192.168.1.3:7431".parse().map_err(|_| E::Invalid)?,
            );
            require(matches!(
                result,
                Err(crate::sync::security::route_observer::Unavailable::MissingPermission)
            ))
        }
        33 => crate::sync::security::network_watch::qualify_android(false),
        34 => crate::sync::security::network_watch::qualify_android(true),
        35 => crate::sync::security::native_io_lab::qualify_fast(),
        36 => crate::sync::security::native_io_lab::qualify_deadlines(),
        37..=41 => super::journal::tls_qualification::run(case),
        48 => super::journal::tls_qualification::run(case),
        42 => super::security_tls_tests::committed_revocation()
            .and_then(|_| super::security_tls_tests::revocation_tls()),
        47 => disposable(|owner| {
            crate::sync::security::native_io_lab::qualify_selected_network(owner)
        }),
        43..=46 | 49 | 50 => super::journal::cross_device_qualification::run(case),
        51 => upgrade_scenario(),
        52 => recovery_scenario(),
        _ => Err(E::Invalid),
    }
}

// ---- v9 to v10 upgrade on the device -------------------------------------------------------------
// A real v9 database is built on the phone with the public store API, then the app's own opener
// upgrades it. Everything lives under the dedicated test application's cache and is removed.
fn storage<T, X>(result: std::result::Result<T, X>) -> Result<T> {
    result.map_err(|_| E::Storage)
}
fn user_version(store: &crate::storage::capture_store::CaptureStore) -> Result<i64> {
    storage(
        storage(store.connection.lock())?
            .query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0)),
    )
}
fn scalar(store: &crate::storage::capture_store::CaptureStore, sql: &str) -> Result<i64> {
    storage(storage(store.connection.lock())?.query_row(sql, [], |r| r.get::<_, i64>(0)))
}
fn upgrade_fixture(
    seed: impl FnOnce(&crate::storage::capture_store::CaptureStore) -> Result<()>,
    work: impl FnOnce(&std::path::Path) -> Result<()>,
) -> Result<()> {
    let root = android::bridge()?.test_directory()?;
    storage(std::fs::create_dir(&root))?;
    let outcome = (|| {
        {
            let v9 = storage(crate::storage::capture_store::CaptureStore::open_v9(
                &root.join("arthur.db"),
            ))?;
            seed(&v9)?;
        }
        work(&root)
    })();
    let _ = std::fs::remove_dir_all(root);
    outcome
}
fn seed_knowledge(v9: &crate::storage::capture_store::CaptureStore) -> Result<()> {
    use crate::storage::{
        capture_store::CreateCaptureInput, knowledge_store::NewKnowledgeObject,
        lineage_store::Changes,
    };
    let project = storage(v9.create_project("Alpha"))?;
    let capture = storage(v9.create(CreateCaptureInput {
        source: "text".into(),
        content: "Android upgrade \u{1f980} \u{043f}\u{044a}\u{0440}\u{0432}\u{0430} \u{043c}\u{0438}\u{0441}\u{043b}. Second thought.".into(),
        project_id: Some(project.id),
    }))?;
    let objects = storage(v9.record_distillation(
        &capture.id,
        vec![
            NewKnowledgeObject {
                kind: "idea".into(),
                title: "First".into(),
                body: "First idea".into(),
                source_start: 0,
                source_end: 7,
            },
            NewKnowledgeObject {
                kind: "task".into(),
                title: "Second".into(),
                body: "Second task".into(),
                source_start: 8,
                source_end: 14,
            },
        ],
    ))?;
    storage(v9.update_object(
        &objects[0].id,
        Changes {
            title: Some("First edited".into()),
            ..Default::default()
        },
    ))?;
    Ok(())
}
fn save(store: &crate::storage::capture_store::CaptureStore, text: &str) -> Result<()> {
    storage(
        store.create(crate::storage::capture_store::CreateCaptureInput {
            source: "text".into(),
            content: text.into(),
            project_id: None,
        }),
    )
    .map(|_| ())
}
/// Everything the user can see, to compare before and after.
fn visible(
    store: &crate::storage::capture_store::CaptureStore,
) -> Result<(
    Vec<crate::storage::capture_store::Capture>,
    Vec<crate::storage::knowledge_store::KnowledgeObject>,
)> {
    Ok((
        storage(store.list())?,
        storage(store.list_knowledge_objects())?,
    ))
}

fn upgrade_scenario() -> Result<()> {
    use crate::storage::{capture_store::CaptureStore, journal::JournalState};
    upgrade_fixture(seed_knowledge, |root| {
        let db = root.join("arthur.db");
        let before = {
            let v9 = storage(CaptureStore::open_v9(&db))?;
            require(user_version(&v9)? == 9)?;
            visible(&v9)?
        };
        let bytes = std::fs::metadata(&db).map(|m| m.len()).unwrap_or(0);
        require(bytes > 0 && !root.join("arthur.db.v9.bak").exists())?;
        let events = {
            // The app's own opener: backup, v10 schema, journal.
            let owner = storage(NativeRuntime::acquire(root))?;
            let store = owner.store();
            require(user_version(store)? == 10)?;
            require(visible(store)? == before)?;
            require(store.sync_status().journal == JournalState::Active)?;
            // The backup is a consistent v9 copy of what the user had.
            let backup = storage(CaptureStore::open_v9(&root.join("arthur.db.v9.bak")))?;
            require(user_version(&backup)? == 9 && visible(&backup)? == before)?;
            // A new write is exactly one journal event.
            let e0 = scalar(store, "SELECT count(*) FROM sync_bundles")?;
            save(store, "written after the upgrade")?;
            require(scalar(store, "SELECT count(*) FROM sync_bundles")? == e0 + 1)?;
            e0 + 1
        };
        // A restart keeps the journal and the data, and writes still work.
        let owner = storage(NativeRuntime::acquire(root))?;
        let store = owner.store();
        require(store.sync_status().journal == JournalState::Active)?;
        require(scalar(store, "SELECT count(*) FROM sync_bundles")? == events)?;
        require(storage(store.list())?.len() == before.0.len() + 1)?;
        save(store, "written after the restart")?;
        require(scalar(store, "SELECT count(*) FROM sync_bundles")? == events + 1)
    })
}

fn recovery_scenario() -> Result<()> {
    use crate::storage::{
        capture_store::CaptureStore,
        journal::{JournalState, RecoveryReason},
    };
    upgrade_fixture(
        |v9| {
            seed_knowledge(v9)?;
            // A row the journal cannot record (its id is not a UUID): the upgrade must not lose
            // the app, only the journal.
            storage(storage(v9.connection.lock())?.execute(
                "INSERT INTO captures(id,source,content,created_at,project_id) VALUES('not-a-uuid','text','legacy','2026-01-01T00:00:00Z',?1)",
                [crate::storage::migrations::INBOX_PROJECT_ID],
            ))
            .map(|_| ())
        },
        |root| {
            let before = visible(&storage(CaptureStore::open_v9(&root.join("arthur.db")))?)?;
            {
                let owner = storage(NativeRuntime::acquire(root))?;
                let store = owner.store();
                let status = store.sync_status();
                require(status.journal == JournalState::Recovery)?;
                require(status.recovery_reason == Some(RecoveryReason::StartFailed))?;
                require(status.recovered_at.is_some())?;
                require(user_version(store)? == 10)?;
                require(root.join("arthur.db.v9.bak").exists())?;
                require(visible(store)? == before)?;
                require(scalar(store, "SELECT count(*) FROM sqlite_master WHERE type='trigger' AND name LIKE 'sync_observe_%'")? == 0)?;
                // Capture keeps working without the journal.
                save(store, "still saving in recovery")?;
                require(storage(store.list())?.len() == before.0.len() + 1)?;
            }
            // The recovery survives a restart; writes still work.
            let owner = storage(NativeRuntime::acquire(root))?;
            let store = owner.store();
            require(store.sync_status().journal == JournalState::Recovery)?;
            save(store, "and after the restart")?;
            require(storage(store.list())?.len() == before.0.len() + 2)
        },
    )
}
#[no_mangle]
pub extern "system" fn Java_dev_kaloyan_arthur_security_NativeIdentityBridgeTest_runScenario(
    env: JNIEnv<'_>,
    _: JClass<'_>,
    case: jint,
) -> jboolean {
    let result = std::panic::catch_unwind(|| scenario(case));
    if env.exception_check().unwrap_or(true) {
        let _ = env.exception_clear();
        return 0;
    }
    u8::from(matches!(result, Ok(Ok(()))))
}

fn restart_tls(owner: Arc<NativeRuntime>, public: PublicIdentity) -> Result<()> {
    use crate::sync::security::tls::{self, CertificateRole};
    let key =
        super::tls_identity::OwnedTlsKey::lab(owner, public.clone(), CertificateRole::Server)?;
    let message = super::security_tls_tests::preimage(CertificateRole::Server);
    let signature = rustls::sign::Signer::sign(key.as_ref(), &message).map_err(|_| E::Signature)?;
    tls::verify(&public, CertificateRole::Server, &message, &signature)
}

// Two explicitly selected instrumentation invocations, separated by force-stop.
// This database exists only beneath the dedicated test application's cache.
fn restart(phase: jint) -> Result<()> {
    let generated = android::bridge()?.test_directory()?;
    let root = generated
        .parent()
        .ok_or(E::State)?
        .join("e2b-process-restart");
    if phase == 1 {
        std::fs::create_dir(&root).map_err(|_| E::Storage)?;
        let owner = NativeRuntime::acquire(&root).map_err(|_| E::Storage)?;
        owner
            .store()
            .connection
            .lock()
            .map_err(|_| E::Storage)?
            .execute_batch(include_str!("enrollment_candidate.sql"))
            .map_err(|_| E::Storage)?;
        let identity = OwnedDeviceIdentity::initialize(owner.store())?;
        let public = identity.public_identity()?;
        let signature = identity.sign_domain_separated(Domain::Registry, b"synthetic restart")?;
        verify(&public, Domain::Registry, b"synthetic restart", &signature)?;
        restart_tls(owner.clone(), public.clone())?;
        owner
            .store()
            .connection
            .lock()
            .map_err(|_| E::Storage)?
            .execute_batch(include_str!("enrollment_e2.sql"))
            .map_err(|_| E::Storage)?;
        let registry = super::enrollment_store::NetworkRegistry::candidate(owner.store())?;
        registry.create_network(&identity)?;
        let boot = registry.startup()?;
        let mut challenge = registry.issue_fixture(boot, 10)?;
        let _ticket = registry.reserve(&mut challenge, 11)?;
        let secret = challenge.code.as_ref().ok_or(E::State)?;
        let _transient = crate::sync::security::possession::Verifier::new(
            secret,
            *challenge.id.as_bytes(),
            public.device_id(),
        )?;
        Ok(())
    } else if phase == 2 {
        let outcome = (|| {
            let owner = NativeRuntime::acquire(&root).map_err(|_| E::Storage)?;
            let identity = OwnedDeviceIdentity::reopen(owner.store())?;
            let cleanup = Key(AndroidIdentity::slot(identity.slot_for_instrumentation())?);
            let public = identity.public_identity()?;
            let signature =
                identity.sign_domain_separated(Domain::Registry, b"synthetic restart")?;
            verify(&public, Domain::Registry, b"synthetic restart", &signature)?;
            restart_tls(owner.clone(), public)?;
            let registry = super::enrollment_store::NetworkRegistry::candidate(owner.store())?;
            let scalar = |query: &str| -> Result<i64> {
                owner
                    .store()
                    .connection
                    .lock()
                    .map_err(|_| E::Storage)?
                    .query_row(query, [], |r| r.get(0))
                    .map_err(|_| E::Storage)
            };
            require(scalar("SELECT count(*) FROM e_enrollments WHERE state='reserved'")? == 1)?;
            registry.startup()?;
            require(scalar("SELECT count(*) FROM e_enrollments WHERE state='cancelled'")? == 1)?;
            require(scalar("SELECT attempts FROM e_abuse")? == 1)?;
            require(scalar("SELECT count(*) FROM e_members")? == 1)?;
            identity.invalidate_identity()?;
            require(cleanup.0.public_identity().is_err())
        })();
        let _ = std::fs::remove_dir_all(root);
        outcome
    } else {
        Err(E::Invalid)
    }
}
#[no_mangle]
pub extern "system" fn Java_dev_kaloyan_arthur_security_NativeIdentityRestartTest_runPhase(
    env: JNIEnv<'_>,
    _: JClass<'_>,
    phase: jint,
) -> jboolean {
    let result = std::panic::catch_unwind(|| restart(phase));
    if env.exception_check().unwrap_or(true) {
        let _ = env.exception_clear();
        return 0;
    }
    u8::from(matches!(result, Ok(Ok(()))))
}
