Pins #5: the items of a tight list, with and without wrapping.

- **Block**: a tree-sitter `block` node. This covers function and method bodies, closures with braces, `if`/`else` branches, loop bodies, `match` arms written as blocks, `unsafe`/`async`/`const` blocks, labelled blocks and the `else` of `let … else`.
- **Sibling**: a named child of a block.
  - A nested item.
  - Another nested item.
- **Trailing comment**: a comment that starts on the row where the sibling before it ends.

> - A tight list
> - in a block quote
