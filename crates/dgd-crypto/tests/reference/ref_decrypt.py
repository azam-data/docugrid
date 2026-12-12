# Independent reference decrypter for DocuGrid Mode A v1 (.dgd, DGPQ), written
# from docs/phase-1.md only, using libargon2 (argon2-cffi), OpenSSL AES-GCM-SIV
# (cryptography) and libsodium XChaCha20-Poly1305 (PyNaCl).
# Usage: python ref_decrypt.py FILE.dgd KEYFILE.dgdkey PASSPHRASE EXPECTED_PLAINTEXT
# pip install argon2-cffi cryptography pynacl
import sys, struct, hashlib, hmac
from argon2.low_level import hash_secret_raw, Type
from cryptography.hazmat.primitives.ciphers.aead import AESGCMSIV
from cryptography.hazmat.primitives.kdf.hkdf import HKDF
from cryptography.hazmat.primitives import hashes
import nacl.bindings as nb
import unicodedata

blob = open(sys.argv[1],'rb').read()
kf = open(sys.argv[2],'rb').read()
pw = unicodedata.normalize('NFC', sys.argv[3]).encode()
expect = open(sys.argv[4],'rb').read()
h = blob[:160]
assert h[:8] == b'DGPQ\x00\x01\x00\x00'
ver, flags = struct.unpack('<HH', h[8:12])
m, t, p, cs = struct.unpack('<IIII', h[16:32])
salt, fnonce, mac = h[32:64], h[64:96], h[96:160]
assert kf[:8] == b'DGKF\x00\x01\x00\x00' and hashlib.sha512(kf[:40]).digest()[:8] == kf[40:48]
master = hash_secret_raw(pw, salt, time_cost=t, memory_cost=m, parallelism=p, hash_len=32, type=Type.ID, version=19)
ikm = master + (kf[8:40] if flags & 1 else b'')
def sub(info):
    return HKDF(algorithm=hashes.SHA512(), length=32, salt=fnonce, info=info).derive(ikm)
k1 = sub(b"DocuGrid dgd v1 K_enc_1 AES-256-GCM-SIV")
k2 = sub(b"DocuGrid dgd v1 K_enc_2 XChaCha20-Poly1305")
kh = sub(b"DocuGrid dgd v1 K_hdr HMAC-SHA-512")
assert hmac.compare_digest(hmac.new(kh, h[:96], hashlib.sha512).digest(), mac), "header MAC"
hh = hashlib.sha512(h).digest()
body = blob[160:]; full = cs + 32
n = (len(body) + full - 1) // full
out = b''
for i in range(n):
    c = body[i*full:(i+1)*full]
    aad = struct.pack('>H', ver) + hh + struct.pack('>Q', i) + bytes([1 if i == n-1 else 0])
    inner = nb.crypto_aead_xchacha20poly1305_ietf_decrypt(c, aad, b'\0'*16 + struct.pack('>Q', i), k2)
    out += AESGCMSIV(k1).decrypt(b'\0'*4 + struct.pack('>Q', i), inner, aad)
assert out == expect, "plaintext mismatch"
print("independent decrypt OK:", len(out), "bytes,", n, "chunks, params", m, t, p)
