local M = {}

---@class WordDslConfig
---@field cmd? string[] Command to launch the Word DSL LSP server. Defaults to `{ "word-dsl", "lsp" }`.
---@field binary? string Path to the `word-dsl` CLI executable. Defaults to `cmd[1]` or `"word-dsl"`.
---@field asset_root? string Optional default `--asset-root` directory for builds/checks and LSP asset resolution.
---@field pdf_converter? string PDF converter executable for `:WordDslPdf` (`"auto"`, `"wps2pdf"`, `"soffice"`, `"libreoffice"`, or a custom path). Defaults to `"auto"`.
---@field filetypes? string[] Filetypes handled by the LSP server. Defaults to `{ "word_dsl" }`.
---@field root_markers? string[] Root markers for workspace discovery. Defaults to `{ ".git" }`.
---@field lsp? boolean Enable LSP integration automatically. Defaults to `true`.
---@field treesitter? boolean Automatically call `vim.treesitter.start` on `word_dsl` buffers when the parser is installed. Defaults to `true`.
---@field format_on_save? boolean Enable built-in LSP format on save (leave `false` if using `conform.nvim`). Defaults to `false`.
---@field capabilities? table Optional LSP client capabilities override.
---@field on_attach? fun(client: vim.lsp.Client, bufnr: integer) Optional `LspAttach` callback for `word_dsl`.

---@type WordDslConfig
M.config = {
  cmd = { "word-dsl", "lsp" },
  binary = "word-dsl",
  asset_root = nil,
  pdf_converter = "auto",
  filetypes = { "word_dsl" },
  root_markers = { ".git" },
  lsp = true,
  treesitter = true,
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

  local init_options = nil
  if M.config.asset_root then
    init_options = { assetRoot = vim.fn.fnamemodify(M.config.asset_root, ":p") }
  end

  vim.lsp.start({
    name = "word_dsl",
    cmd = cmd,
    root_dir = resolve_root(bufnr),
    init_options = init_options,
    capabilities = M.config.capabilities,
  }, { bufnr = bufnr })
end

---@param bufnr integer
function M.maybe_start_treesitter(bufnr)
  if M.config.treesitter == false or not vim.api.nvim_buf_is_valid(bufnr) then
    return
  end
  if vim.bo[bufnr].filetype ~= "word_dsl" then
    return
  end
  if vim.treesitter and vim.treesitter.start then
    pcall(vim.treesitter.start, bufnr, "word_dsl")
  end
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

  if M.config.treesitter ~= false then
    vim.api.nvim_create_autocmd("FileType", {
      group = augroup,
      pattern = M.config.filetypes,
      callback = function(args)
        M.maybe_start_treesitter(args.buf)
      end,
    })
  end

  if M.config.lsp ~= false then
    local init_options = nil
    if M.config.asset_root then
      init_options = { assetRoot = vim.fn.fnamemodify(M.config.asset_root, ":p") }
    end
    if vim.lsp.config and vim.lsp.enable then
      local server_cfg = {
        cmd = M.config.cmd,
        filetypes = M.config.filetypes,
        root_markers = M.config.root_markers,
        workspace_required = false,
      }
      if init_options then
        server_cfg.init_options = init_options
      end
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

  if M.config.treesitter ~= false then
    for _, bufnr in ipairs(vim.api.nvim_list_bufs()) do
      if vim.api.nvim_buf_is_loaded(bufnr) then
        M.maybe_start_treesitter(bufnr)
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

  local bin = resolve_binary(M.config.binary or "word-dsl")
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

---@param path string
---@return boolean
local function is_abs_path(path)
  return vim.startswith(path, "/") or path:match("^[A-Za-z]:[/\\]") ~= nil
end

---@param args? string[]
---@param flag string
---@return string?
local function find_flag_value(args, flag)
  if not args then
    return nil
  end
  for i = 1, #args do
    if args[i] == flag and args[i + 1] then
      return args[i + 1]
    elseif vim.startswith(args[i], flag .. "=") then
      return args[i]:sub(#flag + 2)
    end
  end
  return nil
end

---@param args? string[]
---@param flag string
---@return boolean
local function has_flag(args, flag)
  if not args then
    return false
  end
  for _, a in ipairs(args) do
    if a == flag or vim.startswith(a, flag .. "=") then
      return true
    end
  end
  return false
end

---If `file` has no `@document` root (e.g. a sub-chapter or template module) and is referenced by
---a nearby `main.wdsl` / `index.wdsl` / `thesis.wdsl`, return that parent entry file instead.
---@param file string
---@return string, boolean
local function resolve_entry_file(file)
  local abs = vim.fn.fnamemodify(file, ":p")
  local ok, lines = pcall(vim.fn.readfile, abs)
  if ok and lines then
    for _, line in ipairs(lines) do
      if line:match("@document%f[%W]") then
        return abs, false
      end
    end
  end
  local dir = vim.fs.dirname(abs)
  local search_dirs = { dir }
  local parent = vim.fs.dirname(dir)
  if parent and parent ~= dir then
    search_dirs[#search_dirs + 1] = parent
    local grandparent = vim.fs.dirname(parent)
    if grandparent and grandparent ~= parent then
      search_dirs[#search_dirs + 1] = grandparent
    end
  end
  for _, sdir in ipairs(search_dirs) do
    local prefix = sdir:sub(-1) == "/" and sdir or (sdir .. "/")
    if vim.startswith(abs, prefix) then
      local rel = abs:sub(#prefix + 1):gsub("\\", "/")
      for _, name in ipairs({ "main.wdsl", "index.wdsl", "thesis.wdsl" }) do
        local candidate = vim.fs.joinpath(sdir, name)
        if candidate ~= abs and vim.fn.filereadable(candidate) == 1 then
          local pok, plines = pcall(vim.fn.readfile, candidate)
          if pok and plines then
            local content = table.concat(plines, "\n")
            if content:find('"' .. rel .. '"', 1, true) then
              return candidate, true
            end
          end
        end
      end
    end
  end
  return abs, false
end

---Detect a sensible `--asset-root` directory when none is explicitly provided.
---@param target_file string
---@param bufnr integer
---@param args? string[]
---@return string?
local function detect_asset_root(target_file, bufnr, args)
  if has_flag(args, "--asset-root") then
    return nil
  end
  if M.config.asset_root then
    return vim.fn.fnamemodify(M.config.asset_root, ":p")
  end
  local dir = vim.fs.dirname(target_file)
  local project_root = resolve_root(bufnr)
  local cur = dir
  for _ = 1, 5 do
    if not cur or cur == "" then
      break
    end
    local cand = vim.fs.joinpath(cur, "assets")
    if vim.fn.isdirectory(cand) == 1 then
      return cand
    end
    if project_root and cur == project_root then
      break
    end
    local next_dir = vim.fs.dirname(cur)
    if not next_dir or next_dir == cur then
      break
    end
    if project_root and not vim.startswith(next_dir, project_root) then
      break
    end
    cur = next_dir
  end
  return nil
end

---@param report table
---@param fallback_file string
---@param base_dir string
local function populate_quickfix(report, fallback_file, base_dir)
  local qf = {}
  for _, diag in ipairs(report.diagnostics or {}) do
    local span = diag.span or {}
    local raw_file = diag.file or report.file or fallback_file
    local resolved_file = raw_file
    if not is_abs_path(raw_file) then
      local joined = vim.fs.joinpath(base_dir, raw_file)
      if vim.fn.filereadable(joined) == 1 then
        resolved_file = joined
      else
        resolved_file = vim.fn.fnamemodify(raw_file, ":p")
      end
    end
    qf[#qf + 1] = {
      filename = resolved_file,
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
  local bufnr = vim.api.nvim_get_current_buf()
  local file = vim.api.nvim_buf_get_name(bufnr)
  if file == "" then
    vim.notify("word-dsl: save the buffer before building", vim.log.levels.WARN)
    return
  end
  if vim.bo.modified then
    vim.cmd("write")
  end
  local bin = resolve_binary(M.config.binary or "word-dsl")
  if vim.fn.executable(bin) ~= 1 then
    vim.notify("word-dsl: binary not found in PATH", vim.log.levels.ERROR)
    return
  end
  local target_file, redirected = resolve_entry_file(file)
  if redirected then
    vim.notify("word-dsl: building parent entry " .. vim.fn.fnamemodify(target_file, ":."), vim.log.levels.INFO)
  end
  local cmd = { bin, "build", "--format", "json", target_file }
  local asset_root = detect_asset_root(target_file, bufnr, args)
  if asset_root then
    vim.list_extend(cmd, { "--asset-root", asset_root })
  end
  if args and #args > 0 then
    if #args == 1 and not vim.startswith(args[1], "-") then
      vim.list_extend(cmd, { "--output", vim.fn.fnamemodify(args[1], ":p") })
    else
      vim.list_extend(cmd, args)
    end
  end
  local module_root = find_flag_value(args, "--module-root")
  local base_dir = module_root and vim.fn.fnamemodify(module_root, ":p") or vim.fs.dirname(target_file)
  vim.system(cmd, { text = true }, vim.schedule_wrap(function(result)
    local ok, report = pcall(vim.json.decode, result.stdout or "")
    if result.code == 0 and ok and report and report.ok then
      vim.fn.setqflist({}, "r", { title = "word-dsl", items = {} })
      vim.notify("word-dsl: wrote " .. (report.output or "DOCX"), vim.log.levels.INFO)
      return
    end
    if ok and report and report.diagnostics then
      populate_quickfix(report, target_file, base_dir)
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
  local bufnr = vim.api.nvim_get_current_buf()
  local file = vim.api.nvim_buf_get_name(bufnr)
  if file == "" then
    vim.notify("word-dsl: save the buffer before checking", vim.log.levels.WARN)
    return
  end
  if vim.bo.modified then
    vim.cmd("write")
  end
  local bin = resolve_binary(M.config.binary or "word-dsl")
  if vim.fn.executable(bin) ~= 1 then
    vim.notify("word-dsl: binary not found in PATH", vim.log.levels.ERROR)
    return
  end
  local target_file, redirected = resolve_entry_file(file)
  if redirected then
    vim.notify("word-dsl: checking parent entry " .. vim.fn.fnamemodify(target_file, ":."), vim.log.levels.INFO)
  end
  local cmd = { bin, "check", "--format", "json", target_file }
  local asset_root = detect_asset_root(target_file, bufnr, args)
  if asset_root then
    vim.list_extend(cmd, { "--asset-root", asset_root })
  end
  if args and #args > 0 then
    vim.list_extend(cmd, args)
  end
  local module_root = find_flag_value(args, "--module-root")
  local base_dir = module_root and vim.fn.fnamemodify(module_root, ":p") or vim.fs.dirname(target_file)
  vim.system(cmd, { text = true }, vim.schedule_wrap(function(result)
    local ok, report = pcall(vim.json.decode, result.stdout or "")
    if result.code == 0 and ok and report and report.ok then
      vim.fn.setqflist({}, "r", { title = "word-dsl", items = {} })
      vim.notify("word-dsl: check passed (" .. vim.fn.fnamemodify(target_file, ":t") .. ")", vim.log.levels.INFO)
      return
    end
    if ok and report and report.diagnostics then
      populate_quickfix(report, target_file, base_dir)
      vim.notify(
        string.format("word-dsl: check failed with %d diagnostic(s)", #report.diagnostics),
        vim.log.levels.ERROR
      )
      return
    end
    vim.notify("word-dsl check failed:\n" .. (result.stderr or result.stdout or ""), vim.log.levels.ERROR)
  end))
end

---@return string?, string?
local function resolve_pdf_converter()
  local configured = M.config.pdf_converter or "auto"
  local candidates = configured == "auto" and { "wps2pdf", "soffice", "libreoffice" } or { configured }
  for _, candidate in ipairs(candidates) do
    local resolved = resolve_binary(candidate)
    if vim.fn.executable(resolved) == 1 then
      local base = vim.fs.basename(resolved):lower()
      if base:find("soffice", 1, true) or base:find("libreoffice", 1, true) then
        return resolved, "soffice"
      end
      return resolved, "wps2pdf"
    end
  end
  return nil, nil
end

---@param args? string[]
function M.build_pdf(args)
  local bufnr = vim.api.nvim_get_current_buf()
  local file = vim.api.nvim_buf_get_name(bufnr)
  if file == "" then
    vim.notify("word-dsl: save the buffer before building PDF", vim.log.levels.WARN)
    return
  end
  if vim.bo.modified then
    vim.cmd("write")
  end
  local bin = resolve_binary(M.config.binary or "word-dsl")
  if vim.fn.executable(bin) ~= 1 then
    vim.notify("word-dsl: binary not found in PATH", vim.log.levels.ERROR)
    return
  end
  local converter, kind = resolve_pdf_converter()
  if not converter then
    vim.notify(
      "word-dsl: no PDF converter found (install `wps2pdf` or `libreoffice`, or set `pdf_converter`)",
      vim.log.levels.ERROR
    )
    return
  end

  local target_file, redirected = resolve_entry_file(file)
  if redirected then
    vim.notify("word-dsl: building PDF from parent entry " .. vim.fn.fnamemodify(target_file, ":."), vim.log.levels.INFO)
  end

  local pdf_override = nil
  local build_args = {}
  if args and #args > 0 then
    if not vim.startswith(args[1], "-") and args[1]:lower():sub(-4) == ".pdf" then
      pdf_override = vim.fn.fnamemodify(args[1], ":p")
      for i = 2, #args do
        build_args[#build_args + 1] = args[i]
      end
    else
      vim.list_extend(build_args, args)
    end
  end

  local cmd = { bin, "build", "--format", "json", target_file }
  local asset_root = detect_asset_root(target_file, bufnr, build_args)
  if asset_root then
    vim.list_extend(cmd, { "--asset-root", asset_root })
  end
  if #build_args > 0 then
    if #build_args == 1 and not vim.startswith(build_args[1], "-") then
      vim.list_extend(cmd, { "--output", vim.fn.fnamemodify(build_args[1], ":p") })
    else
      vim.list_extend(cmd, build_args)
    end
  end

  local module_root = find_flag_value(build_args, "--module-root")
  local base_dir = module_root and vim.fn.fnamemodify(module_root, ":p") or vim.fs.dirname(target_file)
  vim.system(cmd, { text = true }, vim.schedule_wrap(function(result)
    local ok, report = pcall(vim.json.decode, result.stdout or "")
    if not (result.code == 0 and ok and report and report.ok and report.output) then
      if ok and report and report.diagnostics then
        populate_quickfix(report, target_file, base_dir)
        vim.notify(
          string.format("word-dsl: build failed with %d diagnostic(s)", #report.diagnostics),
          vim.log.levels.ERROR
        )
        return
      end
      vim.notify("word-dsl build failed:\n" .. (result.stderr or result.stdout or ""), vim.log.levels.ERROR)
      return
    end

    vim.fn.setqflist({}, "r", { title = "word-dsl", items = {} })
    local docx_path = is_abs_path(report.output)
      and report.output
      or vim.fs.joinpath(base_dir, report.output)
    docx_path = vim.fn.fnamemodify(docx_path, ":p")
    local pdf_path = pdf_override or (docx_path:gsub("%.docx$", "") .. ".pdf")
    local pdf_dir = vim.fs.dirname(pdf_path)

    local pdf_cmd
    if kind == "soffice" then
      pdf_cmd = { converter, "--headless", "--convert-to", "pdf", "--outdir", pdf_dir, docx_path }
    else
      pdf_cmd = { converter, "-q", docx_path, "-o", pdf_path }
    end

    vim.notify("word-dsl: converting to PDF via " .. vim.fs.basename(converter) .. "...", vim.log.levels.INFO)
    vim.system(pdf_cmd, { text = true }, vim.schedule_wrap(function(pdf_result)
      if pdf_result.code ~= 0 then
        vim.notify(
          "word-dsl PDF conversion failed:\n" .. (pdf_result.stderr or pdf_result.stdout or ""),
          vim.log.levels.ERROR
        )
        return
      end
      if kind == "soffice" then
        local generated = vim.fs.joinpath(pdf_dir, vim.fn.fnamemodify(docx_path, ":t:r") .. ".pdf")
        if generated ~= pdf_path and vim.fn.filereadable(generated) == 1 then
          os.rename(generated, pdf_path)
        end
      end
      vim.notify("word-dsl: wrote " .. pdf_path, vim.log.levels.INFO)
    end))
  end))
end

---Compile and install the bundled `word_dsl` Tree-sitter parser into Neovim's site parser dir.
function M.install_parser()
  local source_path = debug.getinfo(1, "S").source:sub(2)
  local nvim_dir = vim.fs.dirname(vim.fs.dirname(vim.fs.dirname(source_path)))
  local editors_dir = vim.fs.dirname(nvim_dir)
  local build_script = vim.fs.joinpath(editors_dir, "tree-sitter-word-dsl", "build.sh")
  if vim.fn.filereadable(build_script) ~= 1 then
    vim.notify("word-dsl: parser build script not found at " .. build_script, vim.log.levels.ERROR)
    return
  end
  local out_dir = vim.fs.joinpath(vim.fn.stdpath("data"), "site", "parser")
  vim.system({ "bash", build_script, out_dir }, { text = true }, vim.schedule_wrap(function(res)
    if res.code ~= 0 then
      vim.notify("word-dsl: parser build failed:\n" .. (res.stderr or res.stdout or ""), vim.log.levels.ERROR)
      return
    end
    vim.notify("word-dsl: " .. vim.trim(res.stdout or "Tree-sitter parser installed"), vim.log.levels.INFO)
    for _, b in ipairs(vim.api.nvim_list_bufs()) do
      if vim.api.nvim_buf_is_loaded(b) then
        M.maybe_start_treesitter(b)
      end
    end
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

  vim.api.nvim_buf_create_user_command(bufnr, "WordDslPdf", function(cmd_opts)
    M.build_pdf(cmd_opts.fargs)
  end, {
    nargs = "*",
    complete = "file",
    desc = "Build current Word DSL file into DOCX and convert to PDF",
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

  vim.api.nvim_buf_create_user_command(bufnr, "WordDslInstallParser", function()
    M.install_parser()
  end, {
    desc = "Compile and install the Word DSL Tree-sitter parser",
  })
end

return M
