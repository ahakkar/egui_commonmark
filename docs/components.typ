// Functions that the chapters call through <!--raw-typst ... --> comments.

#import "@preview/merman:0.4.0": mermaid

// A Mermaid diagram from diagrams/<name>.mmd, labelled <fig-name>. Text refers to it
// with <!--raw-typst #ref(<fig-name>)-->.
#let diagram(name, caption, height: 11cm) = [
  #figure(
    mermaid(
      read("diagrams/" + name + ".mmd"),
      site-config: (layout: "dagre"),
      width: 100%,
      height: height,
      fit: "contain",
    ),
    caption: caption,
  ) #label("fig-" + name)
]
