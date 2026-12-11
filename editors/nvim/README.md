# word-dsl for Neovim

零外部依赖的官方 Neovim 插件（原生支持 Neovim 0.11+ `vim.lsp.config` / `vim.lsp.enable`，并兼容 Neovim 0.10），为 `.wdsl` 文件提供：

- 自动文件类型识别（`*.wdsl` → `word_dsl`）与 `// %s` 注释配置
- 针对 Word DSL 双模式语法（顶部 `--- ... ---` Code preamble + `@` Markup body）的语法高亮
- 内置 `word-dsl lsp` 接入：实时诊断、整文件格式化、上下文补全、符号大纲、悬停提示与跳转定义
- 缓冲区命令：`:WordDslBuild`、`:WordDslCheck`、`:WordDslFormat`（错误自动写入 Quickfix）

## 1. 安装 `word-dsl` 二进制

先将 `word-dsl` 安装到 `PATH`（例如 `~/.cargo/bin`）：

```bash
cargo install --path /path/to/word_dsl --force
```

确认可执行：

```bash
word-dsl --version
```

## 2. 使用 `lazy.nvim` 接入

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

## 3. 可用命令

在任意 `.wdsl` buffer 中可直接使用：

| 命令 | 说明 |
|---|---|
| `:WordDslBuild [output.docx]` | 编译当前文件为 DOCX；存在诊断时自动打开 Quickfix |
| `:WordDslCheck [--params file.json]` | 运行完整编译校验但不写出 DOCX |
| `:WordDslFormat` | 调用已附加的 LSP 或 `word-dsl fmt --stdin` 格式化当前缓冲区 |
