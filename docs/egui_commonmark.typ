// The chapters in docs/ as one PDF. The Markdown is the source, and diagrams/ holds
// the Mermaid diagrams the chapters draw. Build from the repo root:
//   typst compile --root . docs/egui_commonmark.typ docs/egui_commonmark.pdf

#import "@preview/cmarker:0.1.10"
#import "template.typ": conf
#import "components.typ": diagram

#show: conf.with(
  title: "egui_commonmark",
  subtitle: "The fork's docs",
  version: toml("/Cargo.toml").workspace.package.version,
  date: datetime.today(),
)

#let md(path) = cmarker.render(
  read(path),
  set-document-title: false,
  scope: (diagram: diagram),
)

// Typst can't list a directory, so each chapter is named here in order.
#md("01-features.md")
#md("02-architecture.md")
#md("03-rendering.md")
#md("04-testing.md")
#md("05-merging-upstream.md")
