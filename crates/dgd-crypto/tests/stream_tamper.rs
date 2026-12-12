//! Phase 1 exit gate (crypto half): the chunked cascade must reject every
//! form of tampering, truncation, reordering, splicing and key mix-up.
#![allow(clippy::unwrap_used)]

use dgd_crypto::{
    CHUNK_OVERHEAD, CHUNK_SIZE, ContainerMagic, CryptoError, EncryptedHeader, HEADER_LEN,
    KdfParams, KdfPolicy, Keyfile, MasterKey, OpenLimits, Passphrase, SealedKind, open,
    open_with_master, seal,
};
use proptest::prelude::*;

const FULL: usize = CHUNK_SIZE + CHUNK_OVERHEAD;

fn fast() -> KdfParams {
    KdfParams {
        m_cost_kib: 8 * 1024,
        t_cost: 1,
        p_cost: 1,
    }
}

fn limits() -> OpenLimits {
    OpenLimits {
        kdf: KdfPolicy {
            min: fast(),
            ..KdfPolicy::default()
        },
        ..OpenLimits::default()
    }
}

fn pass() -> Passphrase {
    Passphrase::new("velvet-orbit-cabin-mango-tundra-quiet-ember-salad").unwrap()
}

fn master() -> MasterKey {
    MasterKey::create(&pass(), None, fast()).unwrap()
}

fn data(len: usize) -> Vec<u8> {
    (0..len).map(|i| (i * 31 % 251) as u8).collect()
}

fn open_ok(bytes: &[u8]) -> Vec<u8> {
    let (kind, _, plain) = open(bytes, &pass(), None, &limits()).unwrap();
    assert_eq!(kind, SealedKind::Document);
    plain.to_vec()
}

fn open_err(bytes: &[u8]) -> CryptoError {
    match open(bytes, &pass(), None, &limits()) {
        Ok(_) => panic!("tampered input was accepted"),
        Err(e) => e,
    }
}

/// Byte range of chunk `i` inside the sealed blob.
fn chunk(i: usize, total: usize) -> std::ops::Range<usize> {
    let start = HEADER_LEN + i * FULL;
    start..(start + FULL).min(total)
}

#[test]
fn round_trips_at_chunk_boundaries() {
    let mk = master();
    for len in [
        0,
        1,
        CHUNK_SIZE - 1,
        CHUNK_SIZE,
        CHUNK_SIZE + 1,
        3 * CHUNK_SIZE,
        3 * CHUNK_SIZE + 17,
    ] {
        let plain = data(len);
        let sealed = seal(SealedKind::Document, &mk, &plain).unwrap();
        let chunks = len / CHUNK_SIZE + 1;
        assert_eq!(
            sealed.len(),
            HEADER_LEN + len + chunks * CHUNK_OVERHEAD,
            "len {len}"
        );
        assert_eq!(&sealed[..8], &ContainerMagic::DOCUMENT);
        assert_eq!(open_ok(&sealed), plain, "len {len}");
        let (_, again) = open_with_master(&sealed, &mk, &limits()).unwrap();
        assert_eq!(again.as_slice(), plain.as_slice());
    }
}

#[test]
fn each_save_is_fresh_and_hides_plaintext() {
    let mk = master();
    let plain = b"CONFIDENTIAL: Tier 1 capital 14.8% -- board only".repeat(4000);
    let a = seal(SealedKind::Document, &mk, &plain).unwrap();
    let b = seal(SealedKind::Document, &mk, &plain).unwrap();
    assert_ne!(a, b, "file_nonce must change every save");
    assert_ne!(
        a[HEADER_LEN..HEADER_LEN + 64],
        b[HEADER_LEN..HEADER_LEN + 64]
    );
    let needle = b"CONFIDENTIAL";
    assert!(!a.windows(needle.len()).any(|w| w == needle));
}

#[test]
fn every_header_byte_is_protected() {
    let sealed = seal(SealedKind::Document, &master(), &data(1000)).unwrap();
    for i in 0..HEADER_LEN {
        for bit in [0x01u8, 0x80] {
            let mut bad = sealed.clone();
            bad[i] ^= bit;
            let _ = open_err(&bad); // any error is fine; acceptance is not
        }
    }
}

#[test]
fn bit_flips_anywhere_in_any_chunk_are_detected() {
    let sealed = seal(SealedKind::Document, &master(), &data(2 * CHUNK_SIZE + 500)).unwrap();
    for c in 0..3 {
        let r = chunk(c, sealed.len());
        let len = r.len();
        // first bytes, middle, the two tag regions, and the last byte
        let offsets = [0, 1, 15, 16, len / 2, len - 32, len - 17, len - 16, len - 1];
        for off in offsets {
            let mut bad = sealed.clone();
            bad[r.start + off] ^= 0x04;
            assert_eq!(
                open_err(&bad),
                CryptoError::Authentication,
                "chunk {c} off {off}"
            );
        }
    }
}

#[test]
fn truncation_is_detected() {
    let sealed = seal(SealedKind::Document, &master(), &data(3 * CHUNK_SIZE + 100)).unwrap();
    // Cut exactly at each chunk boundary: the new last chunk was sealed as
    // non-final, so the is_final bit in the AAD no longer matches.
    for keep in 1..4 {
        let cut = HEADER_LEN + keep * FULL;
        assert_eq!(
            open_err(&sealed[..cut]),
            CryptoError::Authentication,
            "keep {keep}"
        );
    }
    // Arbitrary cuts.
    for cut in [
        sealed.len() - 1,
        sealed.len() - 33,
        HEADER_LEN + 40,
        HEADER_LEN + FULL + 1,
    ] {
        let e = open_err(&sealed[..cut]);
        assert!(
            matches!(e, CryptoError::Authentication | CryptoError::Truncated),
            "cut {cut}: {e:?}"
        );
    }
    // Header only / shorter than header / shorter than magic.
    assert_eq!(open_err(&sealed[..HEADER_LEN]), CryptoError::Truncated);
    assert_eq!(open_err(&sealed[..HEADER_LEN + 31]), CryptoError::Truncated);
    assert_eq!(open_err(&sealed[..100]), CryptoError::Truncated);
    assert_eq!(open_err(&sealed[..4]), CryptoError::BadMagic);
    assert_eq!(open_err(&[]), CryptoError::BadMagic);
}

#[test]
fn reordering_dropping_and_replaying_chunks_is_detected() {
    let sealed = seal(SealedKind::Document, &master(), &data(4 * CHUNK_SIZE + 10)).unwrap();
    let total = sealed.len();
    let header = &sealed[..HEADER_LEN];
    let c: Vec<&[u8]> = (0..5).map(|i| &sealed[chunk(i, total)]).collect();
    let build = |order: &[usize]| {
        let mut v = header.to_vec();
        for &i in order {
            v.extend_from_slice(c[i]);
        }
        v
    };
    for order in [
        vec![1, 0, 2, 3, 4], // swap
        vec![0, 2, 1, 3, 4], // swap middle
        vec![0, 1, 3, 2, 4],
        vec![0, 1, 3, 4],       // drop middle
        vec![1, 2, 3, 4],       // drop first
        vec![0, 0, 1, 2, 3, 4], // replay
        vec![0, 1, 2, 3, 3, 4], // replay middle
        vec![0, 1, 2, 3, 4, 4], // replay final
        vec![0, 1, 2, 4, 3],    // final moved
    ] {
        assert_eq!(
            open_err(&build(&order)),
            CryptoError::Authentication,
            "{order:?}"
        );
    }
    assert_eq!(build(&[0, 1, 2, 3, 4]), sealed);
}

#[test]
fn appending_data_is_detected() {
    let sealed = seal(SealedKind::Document, &master(), &data(CHUNK_SIZE + 5)).unwrap();
    let mut extra = sealed.clone();
    extra.extend_from_slice(&[0u8; 40]);
    assert_eq!(open_err(&extra), CryptoError::Authentication);
    let mut extra_full = sealed.clone();
    extra_full.extend_from_slice(&sealed[chunk(0, sealed.len())]);
    assert_eq!(open_err(&extra_full), CryptoError::Authentication);
}

#[test]
fn splicing_between_files_is_detected() {
    let mk = master();
    let plain = data(3 * CHUNK_SIZE);
    // Two saves of the same document under the same passphrase and salt.
    let a = seal(SealedKind::Document, &mk, &plain).unwrap();
    let b = seal(SealedKind::Document, &mk, &plain).unwrap();
    assert_eq!(a.len(), b.len());
    // Header of B with the body of A.
    let mut hb_ba = b[..HEADER_LEN].to_vec();
    hb_ba.extend_from_slice(&a[HEADER_LEN..]);
    assert_eq!(open_err(&hb_ba), CryptoError::Authentication);
    // One chunk of B spliced into A.
    for i in 0..4 {
        let r = chunk(i, a.len());
        let mut mixed = a.clone();
        mixed[r.clone()].copy_from_slice(&b[r]);
        assert_eq!(open_err(&mixed), CryptoError::Authentication, "chunk {i}");
    }
    // A chunk from a file under a different salt (different master key).
    let other = MasterKey::create(&pass(), None, fast()).unwrap();
    let c = seal(SealedKind::Document, &other, &plain).unwrap();
    let r = chunk(1, a.len());
    let mut mixed = a.clone();
    mixed[r.clone()].copy_from_slice(&c[r]);
    assert_eq!(open_err(&mixed), CryptoError::Authentication);
}

#[test]
fn document_and_recovery_containers_cannot_be_swapped() {
    let mk = master();
    let doc = seal(SealedKind::Document, &mk, b"doc").unwrap();
    let draft = seal(SealedKind::Recovery, &mk, b"draft").unwrap();
    assert_eq!(&draft[..8], &ContainerMagic::RECOVERY);
    let (kind, _, plain) = open(&draft, &pass(), None, &limits()).unwrap();
    assert_eq!(
        (kind, plain.as_slice()),
        (SealedKind::Recovery, &b"draft"[..])
    );
    // Relabel each as the other kind.
    let mut relabelled = doc.clone();
    relabelled[..8].copy_from_slice(&ContainerMagic::RECOVERY);
    assert_eq!(open_err(&relabelled), CryptoError::Authentication);
    let mut relabelled = draft.clone();
    relabelled[..8].copy_from_slice(&ContainerMagic::DOCUMENT);
    assert_eq!(open_err(&relabelled), CryptoError::Authentication);
}

#[test]
fn wrong_passphrase_and_keyfile_mixups() {
    let kf = Keyfile::generate().unwrap();
    let other_kf = Keyfile::generate().unwrap();
    let with_kf = MasterKey::create(&pass(), Some(&kf), fast()).unwrap();
    let sealed = seal(SealedKind::Document, &with_kf, b"secret").unwrap();
    let wrong = Passphrase::new("velvet-orbit-cabin-mango-tundra-quiet-ember-salaD").unwrap();
    let l = limits();

    let (_, _, ok) = open(&sealed, &pass(), Some(&kf), &l).unwrap();
    assert_eq!(ok.as_slice(), b"secret");
    // Keyfile from disk round trip still works.
    let reloaded = Keyfile::from_bytes(&kf.to_bytes()).unwrap();
    assert!(open(&sealed, &pass(), Some(&reloaded), &l).is_ok());

    assert_eq!(
        open(&sealed, &pass(), None, &l).unwrap_err(),
        CryptoError::KeyfileRequired
    );
    assert_eq!(
        open(&sealed, &pass(), Some(&other_kf), &l).unwrap_err(),
        CryptoError::Authentication
    );
    assert_eq!(
        open(&sealed, &wrong, Some(&kf), &l).unwrap_err(),
        CryptoError::Authentication
    );

    let no_kf = seal(SealedKind::Document, &master(), b"secret").unwrap();
    assert_eq!(
        open(&no_kf, &pass(), Some(&kf), &l).unwrap_err(),
        CryptoError::KeyfileNotUsed
    );
    assert_eq!(
        open(&no_kf, &wrong, None, &l).unwrap_err(),
        CryptoError::Authentication
    );

    // Clearing the keyfile flag in the header does not let a passphrase-only
    // attempt through.
    let mut flag_cleared = sealed.clone();
    flag_cleared[10] = 0;
    assert_eq!(
        open(&flag_cleared, &pass(), None, &l).unwrap_err(),
        CryptoError::Authentication
    );
}

#[test]
fn master_key_from_another_file_is_refused() {
    let a = master();
    let b = master();
    let sealed = seal(SealedKind::Document, &a, b"x").unwrap();
    assert_eq!(
        open_with_master(&sealed, &b, &limits()).unwrap_err(),
        CryptoError::Authentication
    );
}

#[test]
fn hostile_kdf_parameters_are_refused_before_argon2_runs() {
    let sealed = seal(SealedKind::Document, &master(), b"x").unwrap();
    // 4 GiB of Argon2 memory: must be refused instantly, not attempted.
    let mut hostile = sealed.clone();
    hostile[16..20].copy_from_slice(&(4u32 * 1024 * 1024).to_le_bytes());
    let started = std::time::Instant::now();
    assert_eq!(
        open(&hostile, &pass(), None, &limits()).unwrap_err(),
        CryptoError::KdfParamsRejected
    );
    assert!(started.elapsed().as_millis() < 500);
    // Weak parameters are refused by the default policy.
    assert_eq!(
        open(&sealed, &pass(), None, &OpenLimits::default()).unwrap_err(),
        CryptoError::KdfParamsRejected
    );
}

#[test]
fn unknown_versions_flags_and_algorithms_are_refused() {
    let sealed = seal(SealedKind::Document, &master(), b"x").unwrap();
    for (at, value, why) in [
        (8usize, 2u8, "version"),
        (11, 0x80, "flags"),
        (12, 2, "kdf"),
        (13, 9, "suite"),
        (14, 1, "reserved"),
        (30, 2, "chunk size"),
    ] {
        let mut bad = sealed.clone();
        bad[at] = value;
        assert!(
            matches!(EncryptedHeader::parse(&bad), Err(CryptoError::BadHeader(_))),
            "{why}"
        );
    }
    let mut not_dgd = sealed.clone();
    not_dgd[..4].copy_from_slice(b"PK\x03\x04");
    assert_eq!(open_err(&not_dgd), CryptoError::BadMagic);
}

#[test]
fn plaintext_size_limit_is_enforced_before_decryption() {
    let sealed = seal(SealedKind::Document, &master(), &data(2 * CHUNK_SIZE)).unwrap();
    let small = OpenLimits {
        max_plaintext: CHUNK_SIZE,
        ..limits()
    };
    assert_eq!(
        open(&sealed, &pass(), None, &small).unwrap_err(),
        CryptoError::TooLarge
    );
}

#[test]
fn blueprint_parameters_round_trip() {
    // m = 256 MiB, t = 4, p = 4 exactly as shipped.
    let mk = MasterKey::create(&pass(), None, KdfParams::BLUEPRINT).unwrap();
    let sealed = seal(SealedKind::Document, &mk, b"blueprint").unwrap();
    let header = EncryptedHeader::parse(&sealed).unwrap();
    assert_eq!(header.params, KdfParams::BLUEPRINT);
    let (_, _, plain) = open(&sealed, &pass(), None, &OpenLimits::default()).unwrap();
    assert_eq!(plain.as_slice(), b"blueprint");
}

/// Frozen format: a file sealed by this code on 2026-12-12 must keep
/// opening. Also decrypted independently (see docs/phase-1.md).
#[test]
fn frozen_v1_fixture_still_opens() {
    let bytes = include_bytes!("fixtures/mode_a_v1_keyfile.dgdpq");
    let kf = Keyfile::from_bytes(include_bytes!("fixtures/mode_a_v1.dgdkey")).unwrap();
    let p = Passphrase::new(FIXTURE_PASSPHRASE).unwrap();
    let (kind, _, plain) = open(bytes, &p, Some(&kf), &limits()).unwrap();
    assert_eq!(kind, SealedKind::Document);
    assert_eq!(plain.as_slice(), fixture_plaintext().as_slice());
}

const FIXTURE_PASSPHRASE: &str = "অর্থ-مال-ledger-২০২৬";

fn fixture_plaintext() -> Vec<u8> {
    let mut v = "DocuGrid fixture — বাংলা — العربية\n".as_bytes().to_vec();
    v.extend(data(CHUNK_SIZE + 123));
    v
}

/// Regenerates the frozen fixture. Run only when the format version changes:
/// `DGD_WRITE_FIXTURE=1 cargo test -p dgd-crypto --test stream_tamper -- --ignored`
#[test]
#[ignore = "writes test fixtures"]
fn write_fixture() {
    if std::env::var_os("DGD_WRITE_FIXTURE").is_none() {
        return;
    }
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    std::fs::create_dir_all(&dir).unwrap();
    let kf = Keyfile::generate().unwrap();
    let p = Passphrase::new(FIXTURE_PASSPHRASE).unwrap();
    let mk = MasterKey::create(&p, Some(&kf), fast()).unwrap();
    let sealed = seal(SealedKind::Document, &mk, &fixture_plaintext()).unwrap();
    std::fs::write(dir.join("mode_a_v1_keyfile.dgdpq"), sealed).unwrap();
    std::fs::write(dir.join("mode_a_v1.dgdkey"), kf.to_bytes().as_slice()).unwrap();
    std::fs::write(dir.join("mode_a_v1.plain"), fixture_plaintext()).unwrap();
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    #[test]
    fn random_payloads_round_trip_and_random_flips_fail(
        len in 0usize..(3 * CHUNK_SIZE),
        flip_at in any::<prop::sample::Index>(),
        flip_bit in 0u8..8,
    ) {
        let mk = master();
        let plain = data(len);
        let sealed = seal(SealedKind::Document, &mk, &plain).unwrap();
        let (_, out) = open_with_master(&sealed, &mk, &limits()).unwrap();
        prop_assert_eq!(out.as_slice(), plain.as_slice());
        let mut bad = sealed.clone();
        let at = flip_at.index(bad.len());
        bad[at] ^= 1 << flip_bit;
        prop_assert!(open_with_master(&bad, &mk, &limits()).is_err());
    }
}
