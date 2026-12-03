//! Apple Keychain-backed P-256 device identity.
use super::identity::{digest, DeviceIdentityStore, Domain, KeyAvailability, PublicIdentity};
use super::tls::{self, CertificateRole, NativeTls13};
use super::{Result, SecurityError as E};
use core_foundation::{
    base::{TCFType, ToVoid},
    boolean::CFBoolean,
    data::CFData,
    dictionary::CFMutableDictionary,
    number::CFNumber,
    string::CFString,
};
use security_framework::{
    item::{ItemClass, ItemSearchOptions, KeyClass, Limit, Reference, SearchResult},
    key::{Algorithm, SecKey},
};
use security_framework_sys::{
    base::errSecItemNotFound,
    item::*,
    key::{SecKeyCreateRandomKey, SecKeyCreateWithData},
};
use std::ptr;
use uuid::Uuid;

pub(crate) struct AppleIdentity(Uuid);

impl AppleIdentity {
    pub fn slot(slot: Uuid) -> Self {
        Self(slot)
    }

    pub fn metadata_slot(&self) -> Uuid {
        self.0
    }

    fn label(&self) -> String {
        format!("dev.kaloyan.arthur.device-identity.{}", self.0)
    }

    fn open(&self) -> Result<SecKey> {
        let matches = ItemSearchOptions::new()
            .class(ItemClass::key())
            .key_class(KeyClass::private())
            .label(&self.label())
            .load_refs(true)
            .limit(Limit::All)
            .search()
            .map_err(|error| match error.code() {
                errSecItemNotFound => E::MissingKey,
                _ => E::KeyUnavailable,
            })?;
        match matches.as_slice() {
            [SearchResult::Ref(Reference::Key(key))] => Ok(key.clone()),
            _ => Err(E::KeyUnavailable),
        }
    }
}

fn public_identity(key: &SecKey) -> Result<PublicIdentity> {
    let public = key.public_key().ok_or(E::KeyUnavailable)?;
    let data = public.external_representation().ok_or(E::KeyUnavailable)?;
    PublicIdentity::from_sec1(data.bytes().to_vec())
}

impl DeviceIdentityStore for AppleIdentity {
    fn create_identity(&self) -> Result<PublicIdentity> {
        match self.open() {
            Err(E::MissingKey) => {}
            Ok(_) => return Err(E::AlreadyExists),
            Err(error) => return Err(error),
        }
        let label = CFString::new(&self.label());
        let permanent = CFBoolean::true_value();
        let size = CFNumber::from(256_i32);
        // Security.framework owns generation and storage. Only the public key is exported.
        let attributes = unsafe {
            let private = CFMutableDictionary::from_CFType_pairs(&[
                (kSecAttrIsPermanent.to_void(), permanent.to_void()),
                (kSecAttrLabel.to_void(), label.to_void()),
            ]);
            CFMutableDictionary::from_CFType_pairs(&[
                (
                    kSecAttrKeyType.to_void(),
                    kSecAttrKeyTypeECSECPrimeRandom.to_void(),
                ),
                (kSecAttrKeySizeInBits.to_void(), size.to_void()),
                (kSecPrivateKeyAttrs.to_void(), private.to_void()),
            ])
        };
        let key =
            unsafe { SecKeyCreateRandomKey(attributes.as_concrete_TypeRef(), ptr::null_mut()) };
        if key.is_null() {
            return Err(E::KeyUnavailable);
        }
        // The Create rule transfers one reference to the caller.
        let key = unsafe { SecKey::wrap_under_create_rule(key) };
        public_identity(&key)
    }

    fn public_identity(&self) -> Result<PublicIdentity> {
        public_identity(&self.open()?)
    }

    fn sign_domain_separated(&self, domain: Domain, bytes: &[u8]) -> Result<Vec<u8>> {
        let signature = self
            .open()?
            .create_signature(Algorithm::ECDSASignatureRFC4754, &digest(domain, bytes)?)
            .map_err(|_| E::Signature)?;
        if signature.len() != 64 {
            return Err(E::Signature);
        }
        Ok(signature)
    }

    fn key_availability(&self) -> KeyAvailability {
        match self.open() {
            Ok(_) => KeyAvailability::Available,
            Err(E::MissingKey) => KeyAvailability::Missing,
            Err(_) => KeyAvailability::Unavailable,
        }
    }

    fn invalidate_identity(&self) -> Result<()> {
        self.open()?.delete().map_err(|_| E::KeyUnavailable)
    }
}

impl NativeTls13 for AppleIdentity {
    fn sign_tls13(&self, role: CertificateRole, message: &[u8]) -> Result<Vec<u8>> {
        tls::validate_message(role, message)?;
        self.open()?
            .create_signature(Algorithm::ECDSASignatureMessageX962SHA256, message)
            .map_err(|_| E::Signature)
    }
}

fn import_public(identity: &PublicIdentity) -> Result<SecKey> {
    let data = CFData::from_buffer(identity.sec1());
    let key = unsafe {
        let attributes = CFMutableDictionary::from_CFType_pairs(&[
            (
                kSecAttrKeyType.to_void(),
                kSecAttrKeyTypeECSECPrimeRandom.to_void(),
            ),
            (kSecAttrKeyClass.to_void(), kSecAttrKeyClassPublic.to_void()),
        ]);
        SecKeyCreateWithData(
            data.as_concrete_TypeRef(),
            attributes.as_concrete_TypeRef(),
            ptr::null_mut(),
        )
    };
    if key.is_null() {
        return Err(E::Invalid);
    }
    // The Create rule transfers one reference to the caller.
    Ok(unsafe { SecKey::wrap_under_create_rule(key) })
}

pub(super) fn validate(identity: &PublicIdentity) -> Result<()> {
    import_public(identity).map(|_| ())
}

pub(super) fn verify(identity: &PublicIdentity, digest: &[u8; 32], signature: &[u8]) -> Result<()> {
    if import_public(identity)?
        .verify_signature(Algorithm::ECDSASignatureRFC4754, digest, signature)
        .map_err(|_| E::Signature)?
    {
        Ok(())
    } else {
        Err(E::Signature)
    }
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use crate::{
        async_util::BoxFuture,
        native_security::identity::DeviceIdentityStore,
        runtime::NativeRuntime,
        storage::{
            device_identity_store::OwnedDeviceIdentity,
            pairing_ceremony::{Approver, JoinerOutcome, PendingDevice},
            pairing_endpoint::{join, HostOutcome, PairingHost},
        },
    };
    use std::{
        net::{IpAddr, Ipv4Addr},
        sync::Arc,
    };

    struct Approve;

    impl Approver for Approve {
        fn decide<'a>(&'a self, _: PendingDevice) -> BoxFuture<'a, bool> {
            Box::pin(async { true })
        }
    }

    struct TestDevice {
        owner: Arc<NativeRuntime>,
        _root: tempfile::TempDir,
    }

    impl TestDevice {
        fn new() -> Self {
            let root = tempfile::tempdir().unwrap();
            let owner = NativeRuntime::acquire(root.path()).unwrap();
            Self { owner, _root: root }
        }
    }

    impl Drop for TestDevice {
        fn drop(&mut self) {
            if let Ok(identity) = OwnedDeviceIdentity::reopen(self.owner.store()) {
                identity
                    .invalidate_identity()
                    .expect("delete disposable Keychain key");
            }
        }
    }

    #[test]
    fn two_apple_identities_pair_over_tls() {
        let mac = TestDevice::new();
        let phone = TestDevice::new();
        let (host, invitation) = PairingHost::start(
            mac.owner.clone(),
            Arc::new(Approve),
            &[IpAddr::V4(Ipv4Addr::LOCALHOST)],
        )
        .unwrap();
        let joined = tauri::async_runtime::block_on(join(&phone.owner, &invitation, "Test phone"));
        assert_eq!(joined.unwrap(), JoinerOutcome::Paired);
        assert_eq!(host.finish(), HostOutcome::Paired);
    }
}
