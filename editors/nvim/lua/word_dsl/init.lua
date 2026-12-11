local M = {}

---@class WordDslConfig
---@field cmd? string[] Command to launch the Word DSL LSP server. Defaults to `{ "word-dsl", "lsp" }`.
---@field binary? string Path to the `word-dsl` CLI executable. Defaults to `cmd[1]` or `"word-dsl"`.
---@field filetypes? string[] Filetypes handled by the LSP server. Defaults to `{ "word_dsl" }`.
---@field root_markers? string[] Root markers for workspace discovery. Defaults to `{ ".git" }`.
---@field lsp? boolean Enable LSP integration automatically. Defaults to `true`.
---@field format_on_save? boolean Enable built-in LSP format on save (leave `false` if using `conform.nvim`). Defaults to `false`.
---@field capabilities? table Optional LSP client capabilities override.
---@field on_attach? fun(client: vim.lsp.Client, bufnr: integer) Optional `LspAttach` callback for `word_dsl`.

---@type WordDslConfig
M.config = {
  cmd = { "word-dsl", "lsp" },
  binary = "word-dsl",
  filetypes = { "word_dsl" },
  root_markers = { ".git" },
  lsp = true,
  format_on_save = false,
}

local augroup = vim.api.nvim_create_augroup("WordDslNvim", { clear = true })

---@param name string
---@return string
local function resolve_binary(name)
  if vim.fn.executable(name) == 1 then
    return vim.fn.exepath(name)
  end
  if not name:find("/", 1, true) then
    for _, candidate in ipairs({
      vim.fn.expand("~/.local/bin/" .. name),
      vim.fn.expand("~/.cargo/bin/" .. name),
    }) do
      if vim.fn.executable(candidate) == 1 then
        return candidate
      end
    end
  end
  return name
end

---@param bufnr integer
---@return string
local function resolve_root(bufnr)
  local markers = M.config.root_markers or { ".git" }
  local root = vim.fs.root(bufnr, markers)
  if root then
    return root
  end
  local name = vim.api.nvim_buf_get_name(bufnr)
  if name ~= "" then
    return vim.fs.dirname(name)
  end
  return vim.fn.getcwd()
end

---@param bufnr integer
local function ensure_lsp_attached(bufnr)
  if not vim.api.nvim_buf_is_valid(bufnr) then
    return
  end
  local filetypes = M.config.filetypes or { "word_dsl" }
  if not vim.tbl_contains(filetypes, vim.bo[bufnr].filetype) then
    return
  end
  local existing = vim.lsp.get_clients({ bufnr = bufnr, name = "word_dsl" })
  if #existing > 0 then
    return
  end

  local cmd = M.config.cmd or { "word-dsl", "lsp" }
  if vim.fn.executable(cmd[1]) ~= 1 then
    vim.notify(
      string.format("word-dsl: executable `%s` not found in PATH", cmd[1]),
      vim.log.levels.WARN
    )
    return
  end

  if vim.lsp.config and vim.lsp.enable then
    -- Re-trigger FileType when lazy-loaded after buffer open so native vim.lsp.enable attaches.
    vim.api.nvim_exec_autocmds("FileType", { buffer = bufnr, modeline = false })
    if #vim.lsp.get_clients({ bufnr = bufnr, name = "word_dsl" }) > 0 then
      return
    end
  end

  vim.lsp.start({
    name = "word_dsl",
    cmd = cmd,
    root_dir = resolve_root(bufnr),
    capabilities = M.config.capabilities,
  }, { bufnr = bufnr })
end

---@param opts? WordDslConfig
function M.setup(opts)
  M.config = vim.tbl_deep_extend("force", M.config, opts or {})
  if opts and opts.cmd and not opts.binary then
    M.config.binary = opts.cmd[1]
  end
  M.config.binary = resolve_binary(M.config.binary or "word-dsl")
  if M.config.cmd and M.config.cmd[1] then
    M.config.cmd = vim.deepcopy(M.config.cmd)
    M.config.cmd[1] = resolve_binary(M.config.cmd[1])
  end

  vim.filetype.add({
    extension = {
      wdsl = "word_dsl",
    },
  })

  vim.api.nvim_clear_autocmds({ group = augroup })

  if M.config.lsp ~= false then
    if vim.lsp.config and vim.lsp.enable then
      local server_cfg = {
        cmd = M.config.cmd,
        filetypes = M.config.filetypes,
        root_markers = M.config.root_markers,
        workspace_required = false,
      }
      if M.config.capabilities then
        server_cfg.capabilities = M.config.capabilities
      end
      vim.lsp.config("word_dsl", server_cfg)
      vim.lsp.enable("word_dsl")
    else
      vim.api.nvim_create_autocmd("FileType", {
        group = augroup,
        pattern = M.config.filetypes,
        callback = function(args)
          ensure_lsp_attached(args.buf)
        end,
      })
    end

    if type(M.config.on_attach) == "function" then
      vim.api.nvim_create_autocmd("LspAttach", {
        group = augroup,
        callback = function(args)
          local client = vim.lsp.get_client_by_id(args.data.client_id)
          if client and client.name == "word_dsl" then
            M.config.on_attach(client, args.buf)
          end
        end,
      })
    end

    -- Attach immediately to any already-open word_dsl buffers (handles lazy.nvim ft-loading).
    for _, bufnr in ipairs(vim.api.nvim_list_bufs()) do
      if vim.api.nvim_buf_is_loaded(bufnr) then
        ensure_lsp_attached(bufnr)
      end
    end
  end

  if M.config.format_on_save then
    vim.api.nvim_create_autocmd("BufWritePre", {
      group = augroup,
      pattern = "*.wdsl",
      callback = function(args)
        M.format(args.buf)
      end,
    })
  end
end

---@param bufnr? integer
function M.format(bufnr)
  bufnr = bufnr or vim.api.nvim_get_current_buf()
  local clients = vim.lsp.get_clients({ bufnr = bufnr, name = "word_dsl" })
  if #clients > 0 then
    vim.lsp.buf.format({
      bufnr = bufnr,
      filter = function(client)
        return client.name == "word_dsl"
      end,
      timeout_ms = 2000,
    })
    return
  end

  local bin = M.config.binary or "word-dsl"
  if vim.fn.executable(bin) ~= 1 then
    vim.notify("word-dsl: binary not found in PATH", vim.log.levels.ERROR)
    return
  end
  local lines = vim.api.nvim_buf_get_lines(bufnr, 0, -1, false)
  local input = table.concat(lines, "\n") .. "\n"
  local result = vim.system({ bin, "fmt", "--stdin" }, { stdin = input, text = true }):wait()
  if result.code ~= 0 then
    vim.notify("word-dsl fmt failed: " .. (result.stderr or ""), vim.log.levels.ERROR)
    return
  end
  local formatted = result.stdout or ""
  local out_lines = vim.split(formatted:gsub("\n$", ""), "\n", { plain = true })
  vim.api.nvim_buf_set_lines(bufnr, 0, -1, false, out_lines)
end

---@param report table
---@param fallback_file string
local function populate_quickfix(report, fallback_file)
  local qf = {}
  for _, diag in ipairs(report.diagnostics or {}) do
    local span = diag.span or {}
    qf[#qf + 1] = {
      filename = diag.file or report.file or fallback_file,
      lnum = span.start_line or 1,
      col = span.start_column or 1,
      text = string.format("[%s] %s", diag.code or "WD", diag.message or ""),
      type = "E",
    }
  end
  vim.fn.setqflist({}, "r", { title = "word-dsl", items = qf })
  if #qf > 0 then
    vim.cmd("copen")
  end
end

---@param args? string[]
function M.build(args)
  local file = vim.api.nvim_buf_get_name(0)
  if file == "" then
    vim.notify("word-dsl: save the buffer before building", vim.log.levels.WARN)
    return
  end
  if vim.bo.modified then
    vim.cmd("write")
  end
  local bin = M.config.binary or "word-dsl"
  if vim.fn.executable(bin) ~= 1 then
    vim.notify("word-dsl: binary not found in PATH", vim.log.levels.ERROR)
    return
  end
  local cmd = { bin, "build", "--format", "json", file }
  if args and #args > 0 then
    if #args == 1 and not vim.startswith(args[1], "-") then
      vim.list_extend(cmd, { "--output", args[1] })
    else
      vim.list_extend(cmd, args)
    end
  end
  vim.system(cmd, { text = true }, vim.schedule_wrap(function(result)
    local ok, report = pcall(vim.json.decode, result.stdout or "")
    if result.code == 0 and ok and report and report.ok then
      vim.fn.setqflist({}, "r", { title = "word-dsl", items = {} })
      vim.notify("word-dsl: wrote " .. (report.output or "DOCX"), vim.log.levels.INFO)
      return
    end
    if ok and report and report.diagnostics then
      populate_quickfix(report, file)
      vim.notify(
        string.format("word-dsl: build failed with %d diagnostic(s)", #report.diagnostics),
        vim.log.levels.ERROR
      )
      return
    end
    vim.notify("word-dsl build failed:\n" .. (result.stderr or result.stdout or ""), vim.log.levels.ERROR)
  end))
end

---@param args? string[]
function M.check(args)
  local file = vim.api.nvim_buf_get_name(0)
  if file == "" then
    vim.notify("word-dsl: save the buffer before checking", vim.log.levels.WARN)
    return
  end
  if vim.bo.modified then
    vim.cmd("write")
  end
  local bin = M.config.binary or "word-dsl"
  if vim.fn.executable(bin) ~= 1 then
    vim.notify("word-dsl: binary not found in PATH", vim.log.levels.ERROR)
    return
  end
  local cmd = { bin, "check", "--format", "json", file }
  if args and #args > 0 then
    vim.list_extend(cmd, args)
  end
  vim.system(cmd, { text = true }, vim.schedule_wrap(function(result)
    local ok, report = pcall(vim.json.decode, result.stdout or "")
    if result.code == 0 and ok and report and report.ok then
      vim.fn.setqflist({}, "r", { title = "word-dsl", items = {} })
      vim.notify("word-dsl: check passed (" .. vim.fn.fnamemodify(file, ":t") .. ")", vim.log.levels.INFO)
      return
    end
    if ok and report and report.diagnostics then
      populate_quickfix(report, file)
      vim.notify(
        string.format("word-dsl: check failed with %d diagnostic(s)", #report.diagnostics),
        vim.log.levels.ERROR
      )
      return
    end
    vim.notify("word-dsl check failed:\n" .. (result.stderr or result.stdout or ""), vim.log.levels.ERROR)
  end))
end

---@param bufnr integer
function M.attach_buffer_commands(bufnr)
  vim.api.nvim_buf_create_user_command(bufnr, "WordDslBuild", function(cmd_opts)
    M.build(cmd_opts.fargs)
  end, {
    nargs = "*",
    complete = "file",
    desc = "Build current Word DSL file into DOCX",
  })

  vim.api.nvim_buf_create_user_command(bufnr, "WordDslCheck", function(cmd_opts)
    M.check(cmd_opts.fargs)
  end, {
    nargs = "*",
    complete = "file",
    desc = "Validate current Word DSL file without emitting DOCX",
  })

  vim.api.nvim_buf_create_user_command(bufnr, "WordDslFormat", function()
    M.format(bufnr)
  end, {
    desc = "Format current Word DSL buffer canonically",
  })
end

return M
