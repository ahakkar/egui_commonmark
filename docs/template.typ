// Page, headings and tables for the docs PDF. One column on A4 portrait.
#let conf(title: "", subtitle: none, version: "", date: none, body) = {
  set document(title: title)
  set page(
    paper: "a4",
    margin: (x: 2cm, y: 2cm),
  )
  // Paragraphs are 12pt for reading on screen, and the rest is smaller.
  set text(size: 12pt)
  set par(justify: false)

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
  show heading.where(level: 1): it => {
    // The outline's own title is not outlined and must not break the page.
    if it.outlined { pagebreak(weak: true) }
    block(width: 100%, below: 1.5em, {
      set text(size: 22pt, weight: "bold")
      if it.numbering != none [#counter(heading).display(it.numbering)#h(0.6em)]
      it.body
      v(-0.4em)
      line(length: 100%, stroke: 0.8pt + luma(120))
    })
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
