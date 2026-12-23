# Why this is not `zip`

`harper-core` 3.2.0 (the grammar check, `crates/docugrid-grammar`) needs
`zip` 8 for one thing: reading and writing "Weirpacks", files of extra
rules. DocuGrid never opens or makes one. The last `zip` 8 release has eight
open security advisories (RUSTSEC-2026-0367 to 0369, 0429, 0545 to 0548),
fixed in the `zip` 9 that DocuGrid itself uses for `.dgd` files.

So `[patch.crates-io]` in the root `Cargo.toml` gives harper-core this empty
crate in its place. It has only the names harper-core compiles against, and
every call answers with an error. None of `zip` 8's code is built or shipped.

Remove it once harper-core uses `zip` 9 or makes rule packs a feature. When
harper-core is updated, a build error here means that it uses more of `zip`.
