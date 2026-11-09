//! QR invitation payload for pairing Mode A (`m05-pairing-design-DRAFT.md`, section 4.1).
//!
//! Pure, bounded and strictly validated; no network, storage or clock. The issuer
//! encodes one invitation per pairing attempt. The text is uppercase hexadecimal
//! so a QR encoder can use its compact alphanumeric mode. It carries the 128-bit
//! secret, so it must be shown only on the local screen and never logged, stored,
//! copied or put in a notification. Address hints are untrusted routing hints.
//!
//! Binary layout (big endian):
//! `version(1) network(16) admin(32) issuer-key(65) enrollment(16) secret(16)`
//! `hint-count(1) { family(1: 4|6) address(4|16) port(2) }* checksum(4)`
//! where the checksum is the first four bytes of SHA-256 over everything before it.
//! The checksum catches mistyped or damaged codes; it is not authentication.
use super::enrollment::PairingSecret;
use super::identity::PublicIdentity;
use super::{Result, SecurityError as E};
use sha2::{Digest, Sha256};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use uuid::Uuid;

pub(crate) const PREFIX: &str = "ARTHUR1:";
const VERSION: u8 = 1;
pub(crate) const MAX_HINTS: usize = 4;
/// 146 fixed bytes + hint count + four IPv6 hints + checksum, as hex, plus the prefix.
const MAX_TEXT: usize = PREFIX.len() + 2 * (146 + 1 + MAX_HINTS * 19 + 4);

pub(crate) struct Invitation {
    pub network: Uuid,
    pub admin: [u8; 32],
    pub issuer: PublicIdentity,
    pub enrollment: Uuid,
    pub secret: PairingSecret,
    pub hints: Vec<SocketAddr>,
}

fn usable(addr: &SocketAddr) -> bool {
    let ip = addr.ip();
    addr.port() != 0
        && !ip.is_unspecified()
        && !ip.is_multicast()
        && ip != IpAddr::V4(Ipv4Addr::BROADCAST)
}

impl Invitation {
    /// The invitation for a live challenge: the issuer (the admin device) puts its own key, the
    /// network and the challenge's fresh secret in the code. Fails once the secret has been erased.
    pub fn issue(
        challenge: &super::enrollment::Challenge,
        network: Uuid,
        issuer: PublicIdentity,
        hints: Vec<SocketAddr>,
    ) -> Result<Self> {
        let secret = challenge.code.as_ref().ok_or(E::State)?;
        Ok(Self {
            network,
            admin: issuer.device_id(),
            issuer,
            enrollment: challenge.id,
            secret: PairingSecret::from_bytes(*secret.expose())?,
            hints,
        })
    }
    pub fn encode(&self) -> Result<String> {
        if self.hints.len() > MAX_HINTS
            || !self.hints.iter().all(usable)
            || self.network.is_nil()
            || self.enrollment.is_nil()
            || self.admin == [0; 32]
        {
            return Err(E::Invalid);
        }
        let mut b = Vec::with_capacity(MAX_TEXT / 2);
        b.push(VERSION);
        b.extend_from_slice(self.network.as_bytes());
        b.extend_from_slice(&self.admin);
        b.extend_from_slice(self.issuer.sec1());
        b.extend_from_slice(self.enrollment.as_bytes());
        b.extend_from_slice(self.secret.expose());
        b.push(self.hints.len() as u8);
        for hint in &self.hints {
            match hint.ip() {
                IpAddr::V4(ip) => {
                    b.push(4);
                    b.extend_from_slice(&ip.octets());
                }
                IpAddr::V6(ip) => {
                    b.push(6);
                    b.extend_from_slice(&ip.octets());
                }
            }
            b.extend_from_slice(&hint.port().to_be_bytes());
        }
        let sum = Sha256::digest(&b);
        b.extend_from_slice(&sum[..4]);
        let mut text = String::with_capacity(PREFIX.len() + b.len() * 2);
        text.push_str(PREFIX);
        for byte in &b {
            text.push_str(&format!("{byte:02X}"));
        }
        Ok(text)
    }

    pub fn decode(text: &str) -> Result<Self> {
        let body = text.strip_prefix(PREFIX).ok_or(E::Invalid)?;
        if text.len() > MAX_TEXT
            || body.is_empty()
            || !body.len().is_multiple_of(2)
            || !body
                .bytes()
                .all(|c| c.is_ascii_digit() || (b'A'..=b'F').contains(&c))
        {
            return Err(E::Invalid);
        }
        let bytes: Vec<u8> = (0..body.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&body[i..i + 2], 16))
            .collect::<std::result::Result<_, _>>()
            .map_err(|_| E::Invalid)?;
        // 146 fixed + count + checksum is the shortest valid payload.
        if bytes.len() < 146 + 1 + 4 {
            return Err(E::Invalid);
        }
        let (payload, sum) = bytes.split_at(bytes.len() - 4);
        if Sha256::digest(payload)[..4] != *sum {
            return Err(E::Invalid);
        }
        let mut r = Reader(payload);
        if r.byte()? != VERSION {
            return Err(E::Invalid);
        }
        let network = Uuid::from_bytes(r.array()?);
        let admin: [u8; 32] = r.array()?;
        let issuer = PublicIdentity::from_sec1(r.take(65)?.to_vec())?;
        let enrollment = Uuid::from_bytes(r.array()?);
        let secret = PairingSecret::from_bytes(r.array()?)?;
        let count = r.byte()? as usize;
        if count > MAX_HINTS || network.is_nil() || enrollment.is_nil() || admin == [0; 32] {
            return Err(E::Invalid);
        }
        let mut hints = Vec::with_capacity(count);
        for _ in 0..count {
            let ip = match r.byte()? {
                4 => IpAddr::V4(Ipv4Addr::from(r.array::<4>()?)),
                6 => IpAddr::V6(Ipv6Addr::from(r.array::<16>()?)),
                _ => return Err(E::Invalid),
            };
            let port = u16::from_be_bytes(r.array()?);
            let hint = SocketAddr::new(ip, port);
            if !usable(&hint) {
                return Err(E::Invalid);
            }
            hints.push(hint);
        }
        if !r.0.is_empty() {
            return Err(E::Invalid);
        }
        Ok(Self {
            network,
            admin,
            issuer,
            enrollment,
            secret,
            hints,
        })
    }
}

struct Reader<'a>(&'a [u8]);
impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        if self.0.len() < n {
            return Err(E::Invalid);
        }
        let (head, tail) = self.0.split_at(n);
        self.0 = tail;
        Ok(head)
    }
    fn byte(&mut self) -> Result<u8> {
        Ok(self.take(1)?[0])
    }
    fn array<const N: usize>(&mut self) -> Result<[u8; N]> {
        self.take(N)?.try_into().map_err(|_| E::Invalid)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ring::signature::{EcdsaKeyPair, KeyPair, ECDSA_P256_SHA256_FIXED_SIGNING};

    fn issuer() -> PublicIdentity {
        let rng = ring::rand::SystemRandom::new();
        let pkcs8 = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &rng).unwrap();
        let pair = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, pkcs8.as_ref(), &rng)
            .unwrap();
        PublicIdentity::from_sec1(pair.public_key().as_ref().to_vec()).unwrap()
    }
    fn sample(hints: Vec<SocketAddr>) -> Invitation {
        Invitation {
            network: Uuid::from_u128(1),
            admin: [2; 32],
            issuer: issuer(),
            enrollment: Uuid::from_u128(3),
            secret: PairingSecret::from_bytes([4; 16]).unwrap(),
            hints,
        }
    }
    fn hints() -> Vec<SocketAddr> {
        vec![
            "192.168.1.20:7431".parse().unwrap(),
            "[fe80::1]:7431".parse().unwrap(),
        ]
    }

    #[test]
    fn it_round_trips_and_stays_inside_the_documented_size() {
        for hints in [vec![], hints(), vec!["[fd00::2]:9".parse().unwrap(); 4]] {
            let original = sample(hints.clone());
            let text = original.encode().unwrap();
            assert!(text.starts_with(PREFIX));
            assert!(text.len() <= MAX_TEXT);
            assert!(text[PREFIX.len()..]
                .bytes()
                .all(|c| c.is_ascii_digit() || (b'A'..=b'F').contains(&c)));
            let back = Invitation::decode(&text).unwrap();
            assert_eq!(back.network, original.network);
            assert_eq!(back.admin, original.admin);
            assert!(back.issuer == original.issuer);
            assert_eq!(back.enrollment, original.enrollment);
            assert_eq!(back.secret.inspect(), original.secret.inspect());
            assert_eq!(back.hints, hints);
        }
    }

    #[test]
    fn every_kind_of_damage_is_refused() {
        let good = sample(hints()).encode().unwrap();
        let body = &good[PREFIX.len()..];
        let mut cases: Vec<String> = vec![
            String::new(),
            "ARTHUR1:".into(),
            good.to_lowercase(),
            good.replacen("ARTHUR1:", "ARTHUR2:", 1),
            good.replacen("ARTHUR1:", "", 1),
            format!("{good}00"),
            good[..good.len() - 2].to_string(),
            format!("{PREFIX}{}G", &body[..body.len() - 1]),
            format!("{good}{}", "0".repeat(2000)),
        ];
        // Flip every hex digit one at a time: the checksum (or a field rule) must refuse it.
        for i in 0..body.len() {
            let mut chars: Vec<char> = body.chars().collect();
            chars[i] = if chars[i] == '0' { '1' } else { '0' };
            cases.push(format!("{PREFIX}{}", chars.into_iter().collect::<String>()));
        }
        for case in cases {
            assert!(Invitation::decode(&case).is_err(), "accepted damaged input");
        }
    }

    #[test]
    fn well_formed_but_invalid_fields_are_refused_even_with_a_correct_checksum() {
        fn reseal(mut payload: Vec<u8>) -> String {
            let sum = Sha256::digest(&payload);
            payload.extend_from_slice(&sum[..4]);
            let hex: String = payload.iter().map(|b| format!("{b:02X}")).collect();
            format!("{PREFIX}{hex}")
        }
        let good = sample(hints()).encode().unwrap();
        let raw: Vec<u8> = (PREFIX.len()..good.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&good[i..i + 2], 16).unwrap())
            .collect();
        let payload = raw[..raw.len() - 4].to_vec();
        assert!(Invitation::decode(&reseal(payload.clone())).is_ok());
        let mutate = |f: &dyn Fn(&mut Vec<u8>)| {
            let mut p = payload.clone();
            f(&mut p);
            reseal(p)
        };
        // Offsets: version 0, network 1..17, admin 17..49, key 49..114,
        // enrollment 114..130, secret 130..146, count 146, first hint from 147.
        let cases = [
            mutate(&|p| p[0] = 2),
            mutate(&|p| p[1..17].fill(0)),
            mutate(&|p| p[17..49].fill(0)),
            mutate(&|p| p[49] = 5),
            mutate(&|p| p[114..130].fill(0)),
            mutate(&|p| p[130..146].fill(0)),
            mutate(&|p| p[146] = 5),
            mutate(&|p| p[147] = 9),
            mutate(&|p| p[148..152].fill(0)),
            mutate(&|p| {
                p[147 + 5] = 0;
                p[147 + 6] = 0;
            }),
            mutate(&|p| p.push(0)),
        ];
        for case in cases {
            assert!(Invitation::decode(&case).is_err());
        }
    }

    #[test]
    fn unusable_hints_and_overlong_lists_cannot_be_encoded() {
        for bad in [
            vec!["0.0.0.0:7431".parse().unwrap()],
            vec!["192.168.1.2:0".parse().unwrap()],
            vec!["224.0.0.1:7431".parse().unwrap()],
            vec!["255.255.255.255:7431".parse().unwrap()],
            vec!["[::]:7431".parse().unwrap()],
            vec!["192.168.1.2:7431".parse().unwrap(); 5],
        ] {
            assert!(sample(bad).encode().is_err());
        }
    }
}
