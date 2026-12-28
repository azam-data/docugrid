
#import "prelude.typ": *
#import "latex/standard.typ": package as latex-std

// 1. import all the packages and form a mitex-scope for mitex to use
#let packages = (latex-std,)
#let mitex-scope = packages.map(pkg => pkg.scope).sum()

// DocuGrid: Typst has renamed these since MiTeX 0.2.4, which still writes the
// old names (\partial, \cap, \langle, \oplus, \otimes, \hbar, ...).
#let mitex-scope = mitex-scope + (
  diff: symbol("∂"),
  sect: symbol("∩", ("big", "⋂"), ("double", "⋒"), ("sq", "⊓")),
  angle: symbol("∠", ("l", "⟨"), ("r", "⟩"), ("arc", "∡"), ("spheric", "∢")),
  plus: symbol("+", ("circle", "⊕"), ("circle.big", "⨁"), ("dot", "∔"), ("minus", "±"), ("square", "⊞")),
  minus: symbol("−", ("circle", "⊖"), ("plus", "∓"), ("square", "⊟"), ("tilde", "≂")),
  times: symbol(
    "×", ("circle", "⊗"), ("circle.big", "⨂"), ("div", "⋇"), ("l", "⋉"), ("r", "⋊"),
    ("square", "⊠"), ("three.l", "⋋"), ("three.r", "⋌"),
  ),
  planck: symbol("ℎ", ("reduce", "ℏ")),
  ohm: symbol("Ω", ("inv", "℧")),
)

// 2. export all packages with specs by metadata and <mitex-packages> label,
//    mitex-cli can fetch them by
//    `typst query --root . ./packages/mitex/specs/mod.typ "<mitex-packages>"`
#metadata(packages) <mitex-packages>
