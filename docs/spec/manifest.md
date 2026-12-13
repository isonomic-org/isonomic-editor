# Extension API: the manifest format

A declared block (B30) is a manifest: one JSON object, read by `editor_blocks::read_manifest` into a `BlockSpec`. The reader is given the text and opens nothing; it is total, and names the first fault (`ManifestError`).

| Field | Value | |
|---|---|---|
| `manifest` | The format, now `1` | Required. Above what the reader reads: `ManifestError::Format` |
| `api_level` | The `API_LEVEL` it needs, now at most `3` | Required. Above the editor's: `ManifestError::Level` |
| `type` | An app's type name, `acme.poll` | Required |
| `version` | The type's version, from 1 | Default 1 |
| `content` | `inline`, `plain` or `none` | Required |
| `children` | `any`, `none`, or a list of type names, each once | Required |
| `enter` | `same_kind`, `paragraph` or `line_break` | Default as for any type (B24) |
| `props` | A list of `{ name, type, default, rule }`; `type` is `bool`, `int`, `float`, `text`, `list`, `map` or `any`; `rule` is `{ "range": [min, max] }`, `{ "max_bytes": n }`, `{ "one_of": [...] }` or `{ "items": { "type": t, "max": n } }` | Default none |
| `menu` | A list of `{ title, keywords, props, group }`: insert menu rows, whose properties must be declared and fit; `group` is the header the row is shown under, 1 to 128 bytes, and needs `api_level` 3 (without it the row shows under Other) | Default none |
| `markdown` | `fence`, the lossless form, or `text`, the block's text in readable Markdown (a type with text only) | Default `fence` |
| `tunes` | `all`, `none`, or a list of tune names, each once: the registered tunes the type takes (`TunePolicy`) | Default `all`. Needs `api_level` 2 |

Format and level are checked before anything else, so a manifest for a later reader is refused as such. After that a field the reader does not know, at any level, is refused: a later format is not read wrongly. A key given twice counts with its last value. Values `0` for the format or the level are refused. A whole number given for a `float` property (or in a list of them) reads as that float.

Limits, past which the manifest is refused: its text at most 64 KiB (`MOST_MANIFEST_BYTES`) and nested at most 16 levels; and those of B27: a name of at most 64 bytes, at most 64 properties, 64 types in a list of children, 64 tunes in a list of tunes (`MOST_ONLY_TUNES`), 16 menu rows, a title of 1 to 128 bytes, 16 keywords of at most 128 bytes each. The type is then checked as registration checks it, so a manifest that reads registers.

**Tunes.** `tunes` gives the type's tune policy. A list names each tune once, by a standard tune's name (`align`, `background`) or an app's (`acme.status`); an empty list takes none, as `none` does. A name need not be registered: the set the type joins registers its tunes, and a name nobody registers takes nothing. A list that is not all names, or any other value, is `ManifestError::Field("tunes")`; a name that is not a tune's name, or one listed twice, is `ManifestError::Tune` with that name; more than 64 is `ManifestError::Limit`. A manifest declares no tunes of its own: an app registers its tunes in code (`TuneDef`), and a manifest's type takes them by name.

**Levels and the format.** `tunes` came at API level 2, with no new format: the format stays `1`, as a field added under a new level cannot be read wrongly. A reader of level 1 refuses a manifest of level 2 before it looks at any field (`ManifestError::Level`), and a manifest of level 1 that gives `tunes` is refused (`ManifestError::Field("tunes")`), so a manifest of level 1 reads the same on every editor. A manifest without `tunes` may name level 1 or 2. A menu row's `group` came at level 3 in the same way: a manifest below level 3 that gives one is refused (`ManifestError::Field("menu.group")`).

The strings a spec hands out for the life of the program (its name, its menu's titles and keywords) are kept once each: reading the same manifest again keeps nothing new.
