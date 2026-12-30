# Project file format, version 1

A project groups collections that belong together. It is one small file,
`project.toml`, made to be committed: whoever has the repository opens the
same collections.

```
work/                        ← folder of the project
  project.toml
  shop-api/
    collection.toml
  billing-api/
    collection.toml
```

```toml
format = "api-client/project"
version = 1
id = "0193a8f2-7c1e-7b40-9d3a-5f2c8e1b4a70"
name = "Work"
collections = [
    "shop-api",
    "../shared/login-api",
]
```

| Key | Type | Meaning |
|---|---|---|
| `id` | string (UUID) | Identity of the project |
| `name` | string | Display name |
| `collections` | array of strings, optional | Folders of the collections, relative to `project.toml`, with `/` on every platform |

The [common rules](v1.md#common-rules) of collection files apply: comments and
unknown keys survive saving, and a file from a newer version is only read.

- A collection can be in several projects. It knows nothing about them.
- Collections outside the folder (`../…`) work for everyone who has the same
  folders next to each other. A collection on another Windows drive has no
  relative path and cannot be added.
- `project.toml` may be in the folder of a collection. It is told from a
  request of the same file name by its `format`.
