# Vendored MiTeX Typst scope

These Typst files are the LaTeX command scope that the `mitex` crate's
output is evaluated against. They are copied from
https://github.com/mitex-rs/mitex at commit
`f69eb43b52372e141b35661c049ce522567adbf0` (the commit `mitex` 0.2.4 was
published from), under the Apache License 2.0 (see `LICENSE`).

They are compiled into the binary and served to the Typst world as
read-only sources; nothing is fetched at run time.

Changes from upstream:

* `specs/latex/standard.typ` imported `@preview/xarrow:0.2.0`. DocuGrid
  compiles with no package access, so that import is replaced by a small
  local `xarrow` (a stretched arrow with its label on top). Marked in the
  file.
* `specs/mod.typ` adds the symbols that Typst has renamed since, under the
  names that `mitex` 0.2.4 still writes, so that `\partial`, `\cap`,
  `\langle`, `\oplus`, `\otimes`, `\hbar` and the like can be drawn.
  Marked in the file.
