---@type vim.lsp.Config
return {
  cmd = { "word-dsl", "lsp" },
  filetypes = { "word_dsl" },
  root_markers = { ".git" },
  workspace_required = false,
}
