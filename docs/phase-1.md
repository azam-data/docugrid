# Phase 1: Vault, Mode A PQC & AST

Blueprint v2.2, Phase 1 (sessions S04–S10). This phase builds the parts of
DocuGrid that hold a document: the `.dgd` container, its encryption and the
Canonical AST with undo/redo. There is no new UI in this phase; the editor and
the unlock screen arrive with Phase 4.

## What is in the repository

| Path | Purpose |
|---|---|
| `crates/dgd-crypto` | Mode A encryption: Argon2id, HKDF-SHA-512, chunked AES-256-GCM-SIV inside XChaCha20-Poly1305, keyfiles, passphrase checks, locked memory, crash-dump guard |
| `crates/dgd-vault` | `.dgd` container: magic headers, hardened in-memory ZIP, manifest, atomic saves, encrypted auto-recovery drafts, the `dgd` test tool |
| `crates/docugrid-ast` | Canonical AST (`document.json`), validation, commands, undo/redo |
| `crates/dgd-crypto/tests/reference/ref_decrypt.py` | Independent Python decrypter used to cross-check the format |

## File format

Every file starts with an 8-byte magic. Nothing else is parsed until it
matches one of these:

| Magic | Meaning |
|---|---|
| `DGRD 00 01 00 00` | Unprotected document: magic + ZIP package |
| `DGPQ 00 01 00 00` | Protected document: Mode A stream whose plaintext is the ZIP package |
| `DGRC 00 01 00 00` | Protected auto-recovery draft (same format, separate keys) |

Encrypted header (160 bytes, little-endian numbers):

| Bytes | Field |
|---|---|
| 0–7 | magic |
| 8–9 | format version (1) |
| 10–11 | flags (bit 0: keyfile required; other bits must be 0) |
| 12 | KDF id (1 = Argon2id v1.3) |
| 13 | cipher suite id (1 = AES-256-GCM-SIV inside XChaCha20-Poly1305) |
| 14–15 | reserved, 0 |
| 16–27 | Argon2 memory (KiB), iterations, lanes |
| 28–31 | chunk size (65536) |
| 32–63 | Argon2 salt |
| 64–95 | per-save file nonce |
| 96–159 | HMAC-SHA-512 over bytes 0–95 (key `K_hdr`) |

Keys: `master = Argon2id(NFC(passphrase), salt, 256 MiB, t=4, p=4)`. Then
`HKDF-SHA-512(salt = file_nonce, ikm = master ‖ keyfile)` gives four
independent keys: `K_enc_1` (AES-GCM-SIV), `K_enc_2` (XChaCha20-Poly1305),
`K_hdr` (header MAC) and `K_tmp` (recovery drafts, which re-derive their own
three keys from it). A fresh file nonce on every save means every save uses
new keys and the master key can stay in locked memory without re-running
Argon2.

Body: 64 KiB chunks, each `XChaCha20-Poly1305(K_enc_2, AES-256-GCM-SIV(K_enc_1, chunk))`,
32 bytes of tags per chunk. Both layers authenticate the same associated data:
format version, SHA-512 of the whole header, the chunk index and a "final
chunk" flag. The last chunk is always present (it may be empty) and is the
only one marked final. That is what stops truncation, appending, reordering,
dropping, duplicating chunks and splicing chunks between files or between a
document and its draft. A failed chunk wipes everything decrypted so far.

Keyfile (`.dgdkey`, 48 bytes): `DGKF 00 01 00 00`, 32 random bytes, 8-byte
checksum.

Package (the ZIP): `manifest.json`, `document.json`, and optionally
`theme.json`, `data_queries.json`, `bibliography.bib`, `model.xlsx`,
`assets/<blake3>.{svg,png,jpg}`, `snapshots/<name>.parquet`. Nothing else is
accepted.

## How the exit gate is met

| Gate | Where it is tested |
|---|---|
| Zip-Slip rejected | `dgd-vault/tests/vault.rs`: 19 traversal/absolute/UNC/drive/device/stream/case/Unicode names, NUL in names, symlinks, directories |
| Zip bombs rejected | high-ratio entry (20 MiB in < 200 KiB) refused *before* decompression; entry, total and count limits; overlapping entries; ZIP64; sizes that lie up or down; CRC failures |
| Chunk tamper / truncation / reorder | `dgd-crypto/tests/stream_tamper.rs`: every header byte, bit flips in every chunk, truncation, reorder, drop, replay, append, splice between files, document/draft relabel, keyfile flag cleared, hostile Argon2 parameters refused in < 0.5 s |
| No plaintext temp spills | `protected_documents_never_touch_disk_in_plaintext`: saves, overwrites and drafts a document holding a Bangla canary, then scans every file for it (UTF-8 and UTF-16); failed saves leave no temp file |

Also: a property test runs random sequences of edits and checks that undoing
them all returns the original document exactly and redoing them returns the
final one; another corrupts saved packages at random and checks nothing
panics and nothing wrong gets through; a frozen test file must keep opening,
and an independent Python implementation decrypts it with off-the-shelf
libraries.

## Decisions to review

1. **The encryption cascade is built as written.** The earlier review
   suggested replacing it with an `age`-style STREAM. The chunk layout here
   follows the same STREAM idea (index and final flag bound into every
   chunk), so it gets the same truncation and reorder protection, but the
   two-cipher cascade itself is custom and has not had outside review.
   An external review before real confidential documents go in is
   recommended.
2. **Passphrase generator uses the BIP-39 English list (8 words, 88 bits).**
   The EFF list is CC BY 3.0 (attribution needed, outside the allowed
   licences); BIP-39's list is CC0. Five Diceware words would be about 65
   bits, below the 80-bit minimum, so 8 words are used.
3. **Argon2 limits when opening:** 64 MiB–1 GiB memory, 3–16 iterations,
   1–16 lanes. A file asking for more is refused before any work is done.
4. **Unprotected documents' drafts are not encrypted.** There is no secret to
   encrypt them with that would survive a crash. They sit in the app's own
   folder and are no more exposed than the document itself.
5. **Strict package reading.** Unknown entries, ZIP64 and archive comments
   are refused. Files over 1 GiB are refused. These can be relaxed later if a
   real need appears.
6. **`blake3` is built in pure-Rust mode** so the build needs no C compiler.

## What Phase 1 cannot guarantee

- **The editor will see decrypted text.** From Phase 4 the document is shown
  in WebView2, whose renderer process, GPU process and caches are outside
  this code's control. Locked memory and zeroizing apply to the Rust side
  only.
- **Not every copy of a secret is wiped.** Keys, the decrypted package and
  saved bytes live in locked or zeroizing buffers, but parsed text (AST
  strings), zxcvbn's and Argon2's internal working memory, and the
  compressor's buffers are ordinary heap memory.
- **Locked memory is best effort.** Windows can still write locked pages to
  the hibernation file, and an administrator or debugger can read process
  memory.
- **Crash-dump protection is per process.** It stops Windows Error Reporting
  from including the heap and kills the process on a crash, but an
  administrator's `LocalDumps` policy, a debugger or a full system memory
  dump can still capture memory.
- **No signature or tamper evidence for whole files beyond encryption.**
  Unprotected documents can be edited by anyone; the hash-based checks only
  stop accidents and malformed files. Signing is a later phase.

## Licences added

All new crates are MIT, Apache-2.0 or BSD-3-Clause (or already covered by
`deny.toml`: `zlib-rs`, `foldhash`, Unicode-3.0). `blake3` is
CC0/Apache-2.0. The BIP-39 word list is CC0 (`crates/dgd-crypto/data/README.md`).

## Windows gate checklist (on your PC)

Download the `docugrid-phase1-windows-unsigned` artifact from the pull
request's CI run and unzip it. Open PowerShell in that folder as your normal
(not administrator) user. `dgd.exe` is unsigned, so SmartScreen may warn.

1. **Self-check:** run `.\dgd.exe selfcheck`. Every line should say `yes` and
   the last line `PASS`. Note the Argon2id time; anything up to about 3 s is
   fine on an office PC.
2. **Locked memory:** in the self-check, "master key locked in RAM
   (VirtualLock)" says `yes`.
3. **Crash-dump settings:** the three "crash dumps" lines say `yes`.
4. **Crash test:** run `.\dgd.exe crash-test`, then `$LASTEXITCODE`. It should
   print `4474692`, and no "DocuGrid has stopped working" window should
   appear. Then check `%LOCALAPPDATA%\CrashDumps` has no new `dgd.exe` dump.
5. **Protected file round trip:** run `.\dgd.exe passphrase` and copy the
   8 words. Run `.\dgd.exe new-keyfile test.dgdkey`, then
   `.\dgd.exe demo test.dgd test.dgdkey` and paste the words. Then
   `.\dgd.exe open test.dgd test.dgdkey` and paste them again: it shows the
   sample title, 1 section and 3 blocks.
6. **Wrong secrets:** `.\dgd.exe open test.dgd` (no keyfile) says it needs
   its keyfile; opening with a wrong passphrase says "wrong passphrase or
   keyfile".
7. **No plaintext on disk:** open `test.dgd` in Notepad; it is unreadable
   binary with no words like "Liquidity".
8. **Weak passphrase:** `.\dgd.exe demo weak.dgd` with `password123` is
   refused with a hint.

The app itself (`docugrid.exe`) is unchanged from Phase 0.

## How to run locally

```
cargo test --workspace
cargo run -p dgd-vault --example dgd --release -- selfcheck
python crates/dgd-crypto/tests/reference/ref_decrypt.py \
  crates/dgd-crypto/tests/fixtures/mode_a_v1_keyfile.dgdpq \
  crates/dgd-crypto/tests/fixtures/mode_a_v1.dgdkey \
  "অর্থ-مال-ledger-২০২৬" crates/dgd-crypto/tests/fixtures/mode_a_v1.plain
```
