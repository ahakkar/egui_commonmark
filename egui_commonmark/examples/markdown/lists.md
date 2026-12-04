- a
    1. a2
    2. a3
    3. a4
- b
    1. b
        - [ ] tasklist
        - [X] tasklist done
    2. c
- c
    - g
        - g1
        - g2
    - h

-------------------

1.
    1. Lorem ipsum dolor sit amet, consectetur __adipiscing elit, sed__ do
    eiusmod tempor incididunt _ut_ labore ~~et~~ dolore magna aliqua. Ut enim
    ad minim veniam, quis nostrud exercitation
    2. Lorem ipsum dolor sit amet, consectetur __adipiscing elit, sed__ do
    eiusmod tempor incididunt _ut_ labore ~~et~~ dolore magna aliqua. Ut enim
    ad minim veniam, quis nostrud exercitation
        - Lorem ipsum dolor sit amet, consectetur __adipiscing elit, sed__ do
        eiusmod tempor incididunt _ut_ labore ~~et~~ dolore magna aliqua. Ut enim
        ad minim veniam, quis nostrud exercitation


-------------------

1. A code block inside a list item gets a line of its own, at full width:
   ```rust
   let a_rather_long_line = "otherwise this is squeezed into the width left over";
   ```
2. Text after the block starts on a new line again.

-------------------

1. A table inside a list item gets a line of its own, at full width:

   | Column | Another column with a rather long header |
   |--------|------------------------------------------|
   | a      | otherwise this is squeezed into the rest |

2. Text after the table starts on a new line again.

-------------------

1. A block quote inside a list item gets a line of its own, at full width:
   > A rather long quote that would otherwise be squeezed into the width left over
   > on the item's line.
2. Text after the quote starts on a new line again.

-------------------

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
