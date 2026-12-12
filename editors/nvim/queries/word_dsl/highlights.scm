; Comments
(comment) @comment

; Preamble fences & keywords
(preamble_fence) @punctuation.special
[
  "import"
  "as"
  "bibliography"
  "metadata"
  "settings"
  "theme"
  "style"
  "preset"
  "numbering"
  "data_store"
  "params"
  "enum"
  "let"
  "fn"
  "component"
  "blocks"
  "inline"
  "if"
  "else"
  "for"
  "in"
  "match"
] @keyword

(keyword) @keyword

; Declarations
(import_declaration path: (string) @string.special.path alias: (identifier) @module)
(bibliography_declaration path: (string) @string.special.path)
(include_directive path: (string) @string.special.path)
(style_declaration name: (qualified_identifier) @type kind: (identifier) @type.builtin)
(preset_declaration name: (identifier) @type kind: (identifier) @type.builtin)
(numbering_declaration name: (identifier) @type)
(data_store_declaration name: (identifier) @type)
(enum_declaration name: (identifier) @type variant: (identifier) @constant)
(let_declaration name: (identifier) @variable)
(fn_declaration name: (identifier) @function)
(component_declaration name: (identifier) @function)
(param_field name: (identifier) @variable.parameter)
(type_expression name: (identifier) @type.builtin)
(control_directive binding: (identifier) @variable)
(list_comprehension binding: (identifier) @variable)

; Properties & named arguments
(property name: (identifier) @property)
(named_argument name: (identifier) @variable.parameter)

; Directives & calls
(directive_name) @function.macro
(call_expression function: (qualified_identifier) @function.call)
(interpolation "@{" @punctuation.special "}" @punctuation.special)
(interpolation (expression (qualified_identifier) @variable))
(email) @string.special.url

; Variants & literals
(dot_variant) @constant.builtin
(color) @constant
(length) @number
(number) @number
(boolean) @boolean
(none_literal) @constant.builtin
(string) @string
(escape_sequence) @string.escape
(inline_escape) @string.escape

; Markup headings & emphasis
(heading_marker) @markup.heading
(heading (heading_text) @markup.heading)
(strong) @markup.strong
(emphasis) @markup.italic
(strikethrough) @markup.strikethrough
(superscript) @markup.raw
(subscript) @markup.raw

; Math & code containers (inner content highlighted via injections.scm)
(math_delimiter) @markup.math
(math_content) @markup.math
(code_content) @markup.raw.block

; Operators & punctuation
[
  "=="
  "!="
  "<"
  "<="
  ">"
  ">="
  "&&"
  "||"
  "!"
  "+"
  "-"
  "*"
  "??"
  "..="
  "="
  "->"
  "=>"
] @operator

[
  "("
  ")"
  "{"
  "}"
  "["
  "]"
] @punctuation.bracket

[
  ":"
  ","
  "."
  "?."
  "@"
] @punctuation.delimiter
