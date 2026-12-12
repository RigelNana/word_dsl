/// <reference types="tree-sitter-cli/dsl" />
// @ts-check

module.exports = grammar({
  name: "word_dsl",

  extras: ($) => [/[ \t\r\n]+/, $.comment],

  conflicts: ($) => [
    [$.nested_brackets, $.lone_bracket],
    [$.nested_braces, $.lone_brace],
  ],

  externals: ($) => [
    $._preamble_open,
    $._preamble_close,
    $._raw_brace_body,
    $._display_math_body,
    $._inline_math_open,
    $._inline_math_content,
    $._raw_bracket_body,
    $.comment,
  ],

  rules: {
    source_file: ($) =>
      seq(optional($.preamble), repeat($._markup_item)),

    // =========================================================================
    // Preamble (Code Mode: --- ... ---)
    // =========================================================================
    preamble: ($) =>
      seq(
        alias($._preamble_open, $.preamble_fence),
        repeat($._declaration),
        alias($._preamble_close, $.preamble_fence),
      ),

    _declaration: ($) =>
      choice(
        $.import_declaration,
        $.bibliography_declaration,
        $.metadata_declaration,
        $.settings_declaration,
        $.theme_declaration,
        $.style_declaration,
        $.preset_declaration,
        $.numbering_declaration,
        $.data_store_declaration,
        $.params_declaration,
        $.enum_declaration,
        $.let_declaration,
        $.fn_declaration,
        $.component_declaration,
      ),

    import_declaration: ($) =>
      seq(
        "import",
        field("path", $.string),
        "as",
        field("alias", $.identifier),
      ),

    bibliography_declaration: ($) =>
      seq(
        "bibliography",
        choice(
          field("path", $.string),
          $.record_block,
        ),
      ),

    metadata_declaration: ($) => seq("metadata", $.record_block),
    settings_declaration: ($) => seq("settings", $.record_block),
    theme_declaration: ($) => seq("theme", $.record_block),

    style_declaration: ($) =>
      seq(
        "style",
        field("name", $.qualified_identifier),
        ":",
        field("kind", $.identifier),
        $.record_block,
      ),

    preset_declaration: ($) =>
      seq(
        "preset",
        field("name", $.identifier),
        ":",
        field("kind", $.identifier),
        $.record_block,
      ),

    numbering_declaration: ($) =>
      seq("numbering", field("name", $.identifier), $.record_block),

    data_store_declaration: ($) =>
      seq("data_store", field("name", $.identifier), $.record_block),

    params_declaration: ($) =>
      seq("params", "{", repeat(seq($.param_field, optional(","))), "}"),

    param_field: ($) =>
      seq(
        field("name", $.identifier),
        ":",
        field("type", $.type_expression),
        optional(seq("=", field("default", $.expression))),
      ),

    enum_declaration: ($) =>
      seq(
        "enum",
        field("name", $.identifier),
        "{",
        repeat(seq(field("variant", $.identifier), optional(","))),
        "}",
      ),

    let_declaration: ($) =>
      seq("let", field("name", $.identifier), "=", field("value", $.expression)),

    fn_declaration: ($) =>
      seq(
        "fn",
        field("name", $.identifier),
        $.parameter_list,
        "->",
        field("return_type", $.type_expression),
        "=",
        field("body", $.expression),
      ),

    component_declaration: ($) =>
      seq(
        "component",
        field("name", $.identifier),
        $.parameter_list,
        "->",
        choice(
          seq("blocks", $.block_body),
          seq("inline", $.inline_bracket),
        ),
      ),

    parameter_list: ($) =>
      seq("(", repeat(seq($.param_field, optional(","))), ")"),

    type_expression: ($) =>
      choice(
        $.record_type,
        seq(
          field("name", $.identifier),
          optional(seq("<", $.type_expression, repeat(seq(",", $.type_expression)), ">")),
        ),
      ),

    record_type: ($) =>
      seq(
        "{",
        repeat(
          seq(
            field("name", $.identifier),
            ":",
            field("type", $.type_expression),
            optional(","),
          ),
        ),
        "}",
      ),

    record_block: ($) =>
      seq("{", repeat(seq($.property, optional(","))), "}"),

    property: ($) =>
      seq(field("name", $.identifier), ":", field("value", $.expression)),

    // =========================================================================
    // Expressions
    // =========================================================================
    expression: ($) =>
      choice(
        $.if_expression,
        $.match_expression,
        $.binary_expression,
        $.unary_expression,
        $.range_expression,
        $.call_expression,
        $.record_expression,
        $.list_comprehension,
        $.list_expression,
        $.dot_variant,
        $.qualified_identifier,
        $.boolean,
        $.none_literal,
        $.color,
        $.length,
        $.number,
        $.string,
        seq("(", $.expression, ")"),
      ),

    if_expression: ($) =>
      prec.right(
        seq(
          "if",
          $.expression,
          "{",
          $.expression,
          "}",
          "else",
          choice($.if_expression, seq("{", $.expression, "}")),
        ),
      ),

    match_expression: ($) =>
      seq(
        "match",
        $.expression,
        "{",
        repeat(seq($.match_arm_expr, optional(","))),
        "}",
      ),

    match_arm_expr: ($) =>
      seq(
        field("pattern", $.match_pattern),
        "=>",
        choice(seq("{", $.expression, "}"), $.expression),
      ),

    match_pattern: ($) =>
      choice("_", $.none_literal, $.dot_variant, $.qualified_identifier),

    unary_expression: ($) =>
      prec(7, seq(choice("!", "-"), $.expression)),

    binary_expression: ($) =>
      choice(
        prec.left(1, seq($.expression, "??", $.expression)),
        prec.left(2, seq($.expression, "||", $.expression)),
        prec.left(3, seq($.expression, "&&", $.expression)),
        prec.left(4, seq($.expression, choice("==", "!=", "<", "<=", ">", ">="), $.expression)),
        prec.left(5, seq($.expression, choice("+", "-"), $.expression)),
        prec.left(6, seq($.expression, "*", $.expression)),
      ),

    range_expression: ($) => prec.left(4, seq($.expression, "..=", $.expression)),

    call_expression: ($) =>
      prec(8, seq(field("function", $.qualified_identifier), $.argument_list)),

    argument_list: ($) =>
      seq("(", optional(seq($._argument, repeat(seq(",", $._argument)), optional(","))), ")"),

    _argument: ($) => choice($.named_argument, $.expression),

    named_argument: ($) =>
      prec(1, seq(field("name", $.identifier), ":", field("value", $.expression))),

    record_expression: ($) =>
      seq("{", repeat(seq($.property, optional(","))), "}"),

    list_comprehension: ($) =>
      seq(
        "[",
        $.expression,
        "for",
        field("binding", $.identifier),
        "in",
        $.expression,
        optional(seq("if", $.expression)),
        "]",
      ),

    list_expression: ($) =>
      seq("[", repeat(seq($.expression, optional(","))), "]"),

    dot_variant: ($) => prec(-1, seq(".", $.variant_identifier)),

    qualified_identifier: ($) =>
      prec.left(2, seq($.identifier, repeat(seq(choice(".", "?."), $.identifier)))),

    boolean: (_) => choice("true", "false"),
    none_literal: (_) => "none",
    color: (_) => token(/#[0-9a-fA-F]{6}/),
    length: (_) => token(/-?[0-9]+(\.[0-9]+)?(pt|mm|cm|in|%)/),
    number: (_) => token(/[0-9]+(\.[0-9]+)?/),
    string: ($) =>
      seq(
        '"',
        repeat(choice($.escape_sequence, /[^"\\]+/)),
        '"',
      ),
    escape_sequence: (_) => token.immediate(/\\(u\{[0-9a-fA-F]+\}|.)/),

    identifier: (_) => /[a-zA-Z_][a-zA-Z0-9_]*/,
    variant_identifier: (_) => /[\p{L}_][\p{L}\p{N}_]*/u,

    // =========================================================================
    // Markup Mode
    // =========================================================================
    _markup_item: ($) =>
      choice(
        $.heading,
        $.display_math,
        $.math_block,
        $.code_block,
        $.include_directive,
        $.control_directive,
        $._inline_item,
      ),

    heading: ($) =>
      seq(
        field("marker", $.heading_marker),
        optional(field("title", alias(token.immediate(/[^\n]+/), $.heading_text))),
      ),

    heading_marker: (_) => token(prec(2, /#{1,6}[ \t]+/)),

    display_math: ($) =>
      seq(
        alias("$$", $.math_delimiter),
        alias($._display_math_body, $.math_content),
        alias("$$", $.math_delimiter),
      ),

    math_block: ($) =>
      prec.right(
        4,
        seq(
          "@",
          field("name", alias("math", $.directive_name)),
          optional($.argument_list),
          choice(
            seq("{", optional(alias($._raw_brace_body, $.math_content)), "}"),
            seq("[", optional(alias($._raw_bracket_body, $.math_content)), "]"),
          ),
        ),
      ),

    code_block: ($) =>
      prec(
        4,
        seq(
          "@",
          field("name", alias("code", $.directive_name)),
          optional($.argument_list),
          "{",
          optional(alias($._raw_brace_body, $.code_content)),
          "}",
        ),
      ),

    include_directive: ($) =>
      prec(
        4,
        seq(
          "@",
          field("name", alias("include", $.directive_name)),
          choice(
            seq("(", field("path", $.string), ")"),
            field("path", $.string),
          ),
        ),
      ),

    control_directive: ($) =>
      prec.right(
        4,
        choice(
          seq(
            "@",
            alias("if", $.keyword),
            $.expression,
            $.block_body,
            optional(seq("@", alias("else", $.keyword), choice($.block_body, $.control_directive))),
          ),
          seq(
            "@",
            alias("for", $.keyword),
            field("binding", $.identifier),
            "in",
            $.expression,
            $.block_body,
          ),
          seq(
            "@",
            alias("match", $.keyword),
            $.expression,
            "{",
            repeat($.match_block_arm),
            "}",
          ),
        ),
      ),

    match_block_arm: ($) =>
      seq(field("pattern", $.match_pattern), "=>", $.block_body),

    directive: ($) =>
      prec.right(
        2,
        seq(
          "@",
          field("name", $.directive_name),
          optional($.argument_list),
          optional($.inline_bracket),
          optional($.block_body),
        ),
      ),

    directive_name: (_) =>
      token.immediate(/[a-zA-Z_][a-zA-Z0-9_]*(\.[a-zA-Z_][a-zA-Z0-9_]*)*/),

    block_body: ($) => seq("{", repeat($._markup_item), "}"),

    inline_bracket: ($) => seq("[", repeat($._inline_item), "]"),

    _inline_item: ($) =>
      choice(
        $.inline_math,
        $.email,
        $.directive,
        $.interpolation,
        $.inline_escape,
        $.strong,
        $.emphasis,
        $.strikethrough,
        $.superscript,
        $.subscript,
        $.nested_brackets,
        $.nested_braces,
        $.prose_text,
        $.lone_bracket,
        $.lone_brace,
        $.lone_marker,
      ),

    inline_math: ($) =>
      seq(
        alias($._inline_math_open, $.math_delimiter),
        alias($._inline_math_content, $.math_content),
        alias("$", $.math_delimiter),
      ),

    interpolation: ($) => prec(3, seq("@{", $.expression, "}")),

    inline_escape: (_) => token(/\\[^\n]/),

    strong: ($) =>
      prec.left(seq("**", repeat1($._inline_no_star), "**")),

    emphasis: ($) =>
      prec.left(seq("*", repeat1($._inline_no_star), "*")),

    strikethrough: ($) =>
      prec.left(seq("~~", repeat1($._inline_no_tilde), "~~")),

    superscript: ($) =>
      prec.left(seq("^", repeat1($._inline_no_caret), "^")),

    subscript: ($) =>
      prec.left(seq("~", repeat1($._inline_no_tilde), "~")),

    _inline_no_star: ($) =>
      choice(
        $.inline_math,
        $.directive,
        $.interpolation,
        $.inline_escape,
        $.nested_brackets,
        $.nested_braces,
        /[^*\[\]{}@$\\^\n]+/,
      ),

    _inline_no_tilde: ($) =>
      choice(
        $.inline_math,
        $.directive,
        $.interpolation,
        $.inline_escape,
        $.nested_brackets,
        $.nested_braces,
        /[^~\[\]{}@$\\\n]+/,
      ),

    _inline_no_caret: ($) =>
      choice(
        $.inline_math,
        $.directive,
        $.interpolation,
        $.inline_escape,
        $.nested_brackets,
        $.nested_braces,
        /[^\^\[\]{}@$\\\n]+/,
      ),

    nested_brackets: ($) => prec.dynamic(2, seq("[", repeat($._inline_item), "]")),
    nested_braces: ($) => prec(-1, prec.dynamic(2, seq("{", repeat($._inline_item), "}"))),

    email: (_) => token(prec(3, /[a-zA-Z0-9._%+-]+@[a-zA-Z0-9.-]+\.[a-zA-Z][a-zA-Z]+/)),

    prose_text: (_) => token(prec(-2, /[^ \t\r\n@\[\]{}$\\*^~#]+/)),

    lone_bracket: (_) => "[",
    lone_brace: (_) => prec(-1, "{"),

    lone_marker: (_) => token(prec(-3, /[@$\\*^~#]/)),
  },
});
