# Isonomic Editor

A document is a tree of **blocks**. Text carries *marks*, such as `code`, ~~strike~~ and [links](https://isonomic.com).

```isonomic:table_of_contents
{"children":[],"content":null,"id":"00000000000000000000000000001001","props":{},"tunes":{},"type":"table_of_contents"}
```

## Lists

- A bulleted item
  - A nested item
    1. Numbered inside
    2. And again

- [x] A finished to-do
- [ ] An open to-do

> A quote
> on two lines

---

```rust
fn main() {
    println!("code keeps its spacing");
}
```

```isonomic:callout
{"children":[],"content":{"text":"A callout keeps its icon"},"id":"00000000000000000000000000001002","props":{"icon":"📌"},"tunes":{},"type":"callout"}
```

```isonomic:toggle
{"children":[{"children":[],"content":{"text":"Hidden until opened"},"id":"00000000000000000000000000001004","props":{},"tunes":{},"type":"paragraph"}],"content":{"text":"A toggle heading hides what it holds"},"id":"00000000000000000000000000001003","props":{"level":2},"tunes":{},"type":"toggle"}
```

### The end
