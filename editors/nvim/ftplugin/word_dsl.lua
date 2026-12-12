vim.bo.commentstring = "// %s"
vim.bo.comments = "://"
vim.bo.expandtab = true
vim.bo.shiftwidth = 2
vim.bo.tabstop = 2
vim.bo.softtabstop = 2

local ok, word_dsl = pcall(require, "word_dsl")
if ok then
  local bufnr = vim.api.nvim_get_current_buf()
  word_dsl.attach_buffer_commands(bufnr)
  word_dsl.maybe_start_treesitter(bufnr)
end
