# Why this is not `burn-candle`

`harper-core` (the grammar check) runs a small language model with `burn`,
on the plain CPU backend. `burn` can also use Candle; DocuGrid never turns
that on, so none of it is built. But Cargo still writes it into `Cargo.lock`
with everything it needs, `zip` 7 with eight open security advisories among
it, and `cargo audit` checks the whole lock file.

`[patch.crates-io]` in the root `Cargo.toml` puts this empty crate in its
place, which keeps all of that out of the lock file. It has only the feature
names `burn` mentions.

Remove it when `burn` or `harper-core` moves on and `cargo audit` passes
without it.
