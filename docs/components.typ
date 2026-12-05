// Functions that the chapters call through <!--raw-typst ... --> comments.

#import "@preview/merman:0.4.0": mermaid

// A Mermaid diagram from diagrams/<name>.mmd, labelled <fig-name>. Text refers to it
// with <!--raw-typst #ref(<fig-name>)-->. A wide diagram, such as a sequence diagram,
// takes `wide: true` and runs into the side margins, 1cm from each edge of the page.
#let diagram(name, caption, height: 11cm, wide: false) = [
  #let image = mermaid(
    read("diagrams/" + name + ".mmd"),
    site-config: (layout: "dagre"),
    width: 100%,
    height: height,
    fit: "contain",
  )
  #figure(
    // The page's margins are 2.8cm on the left and 2cm on the right.
    if wide { pad(left: -1.8cm, right: -1cm, image) } else { image },
    caption: caption,
  ) #label("fig-" + name)
]
