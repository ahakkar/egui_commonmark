# Block quotes

> This is a simple block quote

> A block quote with more other blocks inside it
>
> ```rust
> fn main() {
>     println!("Hello, World!");
> }
> ```

> Tables, lists, definition lists and other block quotes work in a block quote
>
> | Block | Works |
> |-------|-------|
> | Table | Yes   |
>
> - A list item with enough text in it to wrap onto a second row when the window
>   is narrow
>
> Term
> : Definition
>
> > A nested block quote

## Alerts

Alerts build upon block quotes.

```markdown
> [!NOTE]
> note alert
```

or

```markdown
> [!NOTE]
>
> note alert
```

will be displayed as:

> [!NOTE]
> note alert

> [!TIP]
> tip alert

<!-- The trailing whitespaces are deliberate on important and warning -->
<!-- Case insensitivity --->
> [!imporTant] 
> important alert

> [!WARNING] 
> warning alert

> [!CAUTION]
>
> caution alert

The alerts are completely customizable. An arbitrary amount of alerts can be
added
