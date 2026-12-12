# Passphrase word list

`bip39-english.txt` is the 2,048-word English list from BIP-39, copied from
the `bip39` crate 3.0.0 (licence CC0-1.0, public domain dedication). Its
SHA-256 is `2f5eed53a4727b4bf8880d8f3f199efc90e58503646d9ff8eff3a2ed3b24dbda`,
the published value for the BIP-39 English list; a unit test checks it.

Each word carries exactly 11 bits, so the built-in generator uses 8 words
(88 bits), above the blueprint's ~80-bit floor. The EFF Diceware list was not
used because its licence is CC BY 3.0, outside the blueprint's licence set.
