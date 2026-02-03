# HQL Language Server

A Language Server Protocol (LSP) implementation for HQL (Helix Query Language).

## Features

- **Syntax Diagnostics**: Real-time error detection from the tree-sitter parser
- **Semantic Diagnostics**: Undefined type references, schema validation
- **Autocompletion**: Context-aware completions for:
  - Keywords (QUERY, RETURN, FOR, WHERE, etc.)
  - Types (String, I32, F64, etc.)
  - Graph operations (Out, In, OutE, InE, etc.)
  - Creation operations (AddN, AddE, AddV, etc.)
  - Search operations (SearchV, SearchBM25, Embed, etc.)
  - User-defined types (nodes, edges, vectors)
  - User-defined queries
- **Hover Information**: Documentation for keywords, operators, types, and user-defined symbols
- **Go to Definition**: Navigate to type and query definitions
- **Find References**: Find all usages of types, queries, and variables
- **Document Symbols**: Outline view of schemas, queries, nodes, edges, and vectors
- **Rename Support**: Rename symbols across the document

## Installation

### From Source

```bash
cd hql-lsp
cargo build --release
```

The binary will be at `target/release/hql-lsp`.

### Add to PATH

```bash
# Linux/macOS
cp target/release/hql-lsp ~/.local/bin/

# Or add to your PATH
export PATH="$PATH:/path/to/hql-lsp/target/release"
```

## Editor Integration

### Zed

The HQL Zed extension automatically manages the language server. Install the extension from the Zed extension marketplace or from source.

For manual configuration, add to your Zed `settings.json`:

```json
{
  "lsp": {
    "hql-lsp": {
      "binary": {
        "path": "/path/to/hql-lsp"
      }
    }
  },
  "languages": {
    "HQL": {
      "language_servers": ["hql-lsp"]
    }
  }
}
```

### Neovim (with nvim-lspconfig)

```lua
local lspconfig = require('lspconfig')
local configs = require('lspconfig.configs')

if not configs.hql_lsp then
  configs.hql_lsp = {
    default_config = {
      cmd = { 'hql-lsp' },
      filetypes = { 'hql' },
      root_dir = lspconfig.util.root_pattern('.git', 'schema.hx'),
      settings = {},
    },
  }
end

lspconfig.hql_lsp.setup{}
```

### VS Code

Create a VS Code extension or use a generic LSP client extension with this configuration:

```json
{
  "languageServerExample.serverPath": "/path/to/hql-lsp"
}
```

### Helix

Add to `~/.config/helix/languages.toml`:

```toml
[[language]]
name = "hql"
scope = "source.hql"
file-types = ["hx"]
roots = []
language-server = { command = "hql-lsp" }
```

## Development

### Building

```bash
cargo build
```

### Running Tests

```bash
cargo test
```

### Logging

Enable debug logging:

```bash
RUST_LOG=debug hql-lsp
```

## Architecture

```
hql-lsp/
├── src/
│   ├── main.rs          # Entry point
│   ├── lib.rs           # Library exports
│   ├── server.rs        # LSP server implementation
│   ├── document.rs      # Document management
│   ├── parser.rs        # Tree-sitter integration
│   ├── semantic.rs      # Semantic analysis
│   ├── diagnostics.rs   # Error/warning generation
│   ├── completion.rs    # Completion provider
│   ├── hover.rs         # Hover provider
│   └── definition.rs    # Go-to-definition & references
└── Cargo.toml
```

## License

MIT
