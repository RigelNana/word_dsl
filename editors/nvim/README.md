# word-dsl for Neovim

零外部依赖的官方 Neovim 插件（原生支持 Neovim 0.11+ `vim.lsp.config` / `vim.lsp.enable`，并兼容 Neovim 0.10），为 `.wdsl` 文件提供：

- 自动文件类型识别（`*.wdsl` → `word_dsl`）与 `// %s` 注释配置
- **Tree-sitter 语法解析与多语言注入**（内置 `editors/tree-sitter-word-dsl/` 与 `queries/word_dsl/`）：支持双模式语法高亮、折叠、缩进、`$...$` / `$$...$$` / `@math` 内嵌 LaTeX 高亮、`@code(lang: "...")` 动态语言高亮（并保留 Vim syntax 作为回退）
- **完整 `word-dsl lsp` 能力**：
  - 跨文件实时诊断（打开子章节或模板时自动通过父入口 `main.wdsl` 解析上下文与 `assets/` 路径，消除误报）
  - 上下文补全、悬停文档、跳转定义、查找引用、安全重命名（`prepareRename` / `rename`）、文档高亮（`documentHighlight`）
  - 签名提示（`signatureHelp`，覆盖内置指令与自定义 `fn` / `component`）
  - Inlay Hints（中文字号 `.小四` → `: 12pt`、交叉引用目标预览、BibTeX 引文作者年份预览）
  - 颜色色块与拾色器（`documentColor` / `colorPresentation`）
  - 可点击路径链接（`documentLink`：`import` / `@include` / `bibliography` / `@image` / `@link`）
  - 代码折叠（`foldingRange`）、语义着色（`semanticTokens/full`）、文档大纲与工作区符号（`workspace/symbol`）、整文件规范格式化
- 缓冲区命令：`:WordDslBuild`、`:WordDslPdf`、`:WordDslCheck`、`:WordDslFormat`、`:WordDslInstallParser`（子章节自动重定向至父入口构建，自动探测 `assets/`，错误相对路径自动解析到 Quickfix）

## 1. 安装 `word-dsl` 二进制

先将 `word-dsl` 安装到 `PATH`（例如 `~/.local/bin` 或 `~/.cargo/bin`）：

```bash
cargo install --path /path/to/word_dsl --force
```

确认可执行：

```bash
word-dsl --version
```

## 2. 安装 Tree-sitter 解析器（推荐）

仓库内置已生成的 C 解析器（无需 Node.js 或 `tree-sitter-cli`，仅需系统 C 编译器 `cc`/`gcc`）：

```bash
bash /path/to/word_dsl/editors/tree-sitter-word-dsl/build.sh
```

或在 Neovim 中打开任意 `.wdsl` 文件后执行：

```vim
:WordDslInstallParser
```

解析器将安装到 `${XDG_DATA_HOME:-~/.local/share}/nvim/site/parser/word_dsl.so`，查询文件随 `editors/nvim/queries/word_dsl/` 自动加载。如需 LaTeX 公式与 `@code` 代码块内部高亮，请在 Neovim 中安装对应语言（如 `latex`、`rust`、`python`）的 Tree-sitter parser。

## 3. 使用 `lazy.nvim` 接入

### 方式 A：直接加载本地仓库目录（推荐开发期使用）

新建 `~/.config/nvim/lua/plugins/word_dsl.lua`：

```lua
return {
  {
    dir = "/path/to/word_dsl/editors/nvim",
    name = "word-dsl.nvim",
    ft = { "word_dsl" },
    event = { "BufReadPre *.wdsl", "BufNewFile *.wdsl" },
    init = function()
      vim.filetype.add({
        extension = {
          wdsl = "word_dsl",
        },
      })
    end,
    opts = {
      -- 默认开启 Tree-sitter 与 LSP
      -- treesitter = true,
      -- 可选：显式指定默认图片资产目录（不填时自动向上探测 assets/）
      -- asset_root = "assets",
      -- 如果没有使用 conform.nvim，可以开启内置保存格式化：
      -- format_on_save = true,
    },
  },
  -- 可选：配合 conform.nvim 使用 `word-dsl fmt --stdin`
  {
    "stevearc/conform.nvim",
    optional = true,
    opts = {
      formatters_by_ft = {
        word_dsl = { "word_dsl" },
      },
      formatters = {
        word_dsl = {
          command = "word-dsl",
          args = { "fmt", "--stdin" },
          stdin = true,
        },
      },
    },
  },
}
```

### 方式 B：直接从 GitHub 安装（`lazy.nvim` 子目录插件）

```lua
return {
  {
    "RigelNana/word_dsl",
    ft = { "word_dsl" },
    event = { "BufReadPre *.wdsl", "BufNewFile *.wdsl" },
    init = function()
      vim.filetype.add({
        extension = {
          wdsl = "word_dsl",
        },
      })
    end,
    config = function(plugin)
      vim.opt.rtp:append(plugin.dir .. "/editors/nvim")
      require("word_dsl").setup({})
    end,
  },
}
```

## 4. 可用命令

在任意 `.wdsl` buffer 中可直接使用：

| 命令 | 说明 |
|---|---|
| `:WordDslBuild [output.docx]` | 编译当前文件为 DOCX（在子章节或模板文件中自动定位父入口 `main.wdsl` 并探测 `assets/`）；存在诊断时自动打开 Quickfix |
| `:WordDslPdf [output.pdf] [build args...]` | 编译为 DOCX 并自动调用 PDF 转换器（默认按 `wps2pdf` → `soffice` → `libreoffice` 自动探测，可通过 `pdf_converter` 指定）导出 PDF |
| `:WordDslCheck [--params file.json]` | 运行完整编译校验但不写出 DOCX |
| `:WordDslFormat` | 调用已附加的 LSP 或 `word-dsl fmt --stdin` 格式化当前缓冲区 |
| `:WordDslInstallParser` | 编译并安装内置 `word_dsl` Tree-sitter 解析器到 Neovim `site/parser/` |
