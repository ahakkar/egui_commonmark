// Page, headings and tables for the docs PDF. One column on A4 portrait.
#let conf(title: "", subtitle: none, version: "", date: none, body) = {
  set document(title: title)
  // The text is indented from the headings, which sit `indent` further left.
  let indent = 0.8cm
  set page(
    paper: "a4",
    margin: (left: 2cm + indent, right: 2cm, y: 2cm),
  )
  // Paragraphs are 12pt for reading on screen, and the rest is smaller.
  set text(size: 12pt)
  set par(justify: false)
  // Lists are indented from the text, as in Word.
  set list(indent: 1em)
  set enum(indent: 1em)

  set table(
    stroke: 0.5pt + luma(180),
    inset: 5pt,
    fill: (_, y) => if y == 0 { luma(220) } else if calc.even(y) { luma(245) },
  )
  show table.cell.where(y: 0): strong
  show table: set text(size: 10pt)

  // Code blocks get a light background so they stand apart from the text.
  show raw.where(block: true): block.with(
    fill: luma(245),
    inset: 6pt,
    radius: 2pt,
    width: 100%,
  )

  // Chapters: 1, 1.1, 1.1.1.
  set heading(numbering: "1.1.1", supplement: [Section])
  show heading.where(level: 1): set heading(supplement: [Chapter])
  show heading: set block(above: 1.4em, below: 0.8em)
  // Headings are blue, as in Word's default style, and stick out into the margin.
  let accent = rgb("#2f5496")
  show heading: set text(fill: accent)
  // Deeper headings only stick out into the margin.
  show heading: it => if it.level >= 3 { pad(left: -indent, it) } else { it }
  // Sections get a thin line below them.
  show heading.where(level: 2): it => pad(left: -indent, {
    it
    v(-0.6em)
    line(length: 100%, stroke: 0.5pt + accent.lighten(60%))
    v(0.2em)
  })
  show heading.where(level: 1): it => {
    // The outline's own title is not outlined and must not break the page.
    if it.outlined { pagebreak(weak: true) }
    pad(left: -indent, block(width: 100%, below: 1.5em, {
      set text(size: 22pt, weight: "bold")
      if it.numbering != none [#counter(heading).display(it.numbering)#h(0.6em)]
      it.body
      v(-0.4em)
      line(length: 100%, stroke: 0.8pt + accent)
    }))
  }

  // Figures stay where the chapter puts them.
  show figure.caption: set text(size: 10pt, fill: luma(60))

  // Cover page.
  page(numbering: none, align(center + horizon)[
    #text(size: 32pt, weight: "bold", title) \
    #if subtitle != none { v(0.4em); text(size: 18pt, fill: luma(80), subtitle) }
    #v(2em)
    #text(fill: luma(100))[
      Version #version
      #if date != none [ \ #date.display("[year]-[month]-[day]")]
    ]
  ])

  // Table of contents.
  page(numbering: none, outline(depth: 2))

  counter(page).update(1)
  set page(numbering: "1 / 1")
  body
}
