; LaTeX math injection inside `$...$`, `$$...$$`, `@math[...]`, and `@math { ... }`
((math_content) @injection.content
  (#set! injection.language "latex"))

; Dynamic language injection inside `@code(lang: "rust") { ... }`
(code_block
  (argument_list
    (named_argument
      name: (identifier) @_arg_name
      value: (expression (string) @injection.language)))
  (code_content) @injection.content
  (#eq? @_arg_name "lang")
  (#offset! @injection.language 0 1 0 -1))

; Dynamic language injection inside positional `@code("rust") { ... }`
(code_block
  (argument_list
    (expression (string) @injection.language))
  (code_content) @injection.content
  (#offset! @injection.language 0 1 0 -1))
