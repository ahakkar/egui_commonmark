Pins #3: blocks in list items are spaced as at the top level.

- **Ends with a block**: start at the statement and keep moving to its last child.

  | Statement | Ends with a block |
  |---|---|
  | `if … { … } else { … }` | yes |
  | `let v = vec![ … ];` | no, macro |

The rules only compare siblings in the same block.

- **Read aloud:** [§171.30] [§171.31]
  > The assault upon the North Gate was furious …

  > Catching a breather just past the fighting, …
- **Do:** the farms are a main food source, …

| Last | Table |
|---|---|
| one | two |

After the table.
