vim.bo.commentstring = "// %s"
vim.bo.comments = "://"
vim.bo.expandtab = true
vim.bo.shiftwidth = 2
vim.bo.tabstop = 2
vim.bo.softtabstop = 2

local ok, word_dsl = pcall(require, "word_dsl")
if ok then
  word_dsl.attach_buffer_commands(vim.api.nvim_get_current_buf())
end
