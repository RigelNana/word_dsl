#include "tree_sitter/parser.h"

#include <stdbool.h>
#include <stdint.h>

enum TokenType {
  PREAMBLE_OPEN,
  PREAMBLE_CLOSE,
  RAW_BRACE_BODY,
  DISPLAY_MATH_BODY,
  INLINE_MATH_OPEN,
  INLINE_MATH_CONTENT,
  RAW_BRACKET_BODY,
  COMMENT,
};

void *tree_sitter_word_dsl_external_scanner_create(void) { return NULL; }
void tree_sitter_word_dsl_external_scanner_destroy(void *payload) { (void)payload; }
unsigned tree_sitter_word_dsl_external_scanner_serialize(void *payload, char *buffer) {
  (void)payload;
  (void)buffer;
  return 0;
}
void tree_sitter_word_dsl_external_scanner_deserialize(void *payload, const char *buffer, unsigned length) {
  (void)payload;
  (void)buffer;
  (void)length;
}

static void advance(TSLexer *lexer) { lexer->advance(lexer, false); }
static void skip(TSLexer *lexer) { lexer->advance(lexer, true); }

static bool is_horiz_ws(int32_t c) { return c == ' ' || c == '\t' || c == '\r'; }

static bool scan_fence_at_dash(TSLexer *lexer, enum TokenType tok) {
  if (lexer->get_column(lexer) != 0) {
    return false;
  }
  if (lexer->lookahead != '-') return false;
  advance(lexer);
  if (lexer->lookahead != '-') return false;
  advance(lexer);
  if (lexer->lookahead != '-') return false;
  advance(lexer);
  while (is_horiz_ws(lexer->lookahead)) {
    advance(lexer);
  }
  if (lexer->lookahead != '\n' && lexer->lookahead != 0) {
    return false;
  }
  lexer->result_symbol = tok;
  lexer->mark_end(lexer);
  return true;
}

static bool scan_comment_at_slash(TSLexer *lexer) {
  if (lexer->lookahead != '/') return false;
  advance(lexer);
  if (lexer->lookahead != '/') return false;
  while (lexer->lookahead != 0 && lexer->lookahead != '\n') {
    advance(lexer);
  }
  lexer->result_symbol = COMMENT;
  lexer->mark_end(lexer);
  return true;
}

static bool scan_raw_brace_body(TSLexer *lexer) {
  int depth = 1;
  bool has_content = false;
  bool in_string = false;
  while (lexer->lookahead != 0) {
    int32_t c = lexer->lookahead;
    if (in_string) {
      if (c == '\\') {
        advance(lexer);
        if (lexer->lookahead != 0) advance(lexer);
        has_content = true;
        continue;
      }
      if (c == '"') {
        in_string = false;
      }
      advance(lexer);
      has_content = true;
      continue;
    }
    if (c == '"') {
      in_string = true;
      advance(lexer);
      has_content = true;
      continue;
    }
    if (c == '\\') {
      advance(lexer);
      if (lexer->lookahead != 0) advance(lexer);
      has_content = true;
      continue;
    }
    if (c == '{') {
      depth++;
      advance(lexer);
      has_content = true;
      continue;
    }
    if (c == '}') {
      depth--;
      if (depth == 0) {
        if (!has_content) return false;
        lexer->result_symbol = RAW_BRACE_BODY;
        lexer->mark_end(lexer);
        return true;
      }
      advance(lexer);
      has_content = true;
      continue;
    }
    advance(lexer);
    has_content = true;
  }
  return false;
}

static bool scan_raw_bracket_body(TSLexer *lexer) {
  int depth = 1;
  bool has_content = false;
  while (lexer->lookahead != 0) {
    int32_t c = lexer->lookahead;
    if (c == '\\') {
      advance(lexer);
      if (lexer->lookahead != 0) advance(lexer);
      has_content = true;
      continue;
    }
    if (c == '[') {
      depth++;
      advance(lexer);
      has_content = true;
      continue;
    }
    if (c == ']') {
      depth--;
      if (depth == 0) {
        if (!has_content) return false;
        lexer->result_symbol = RAW_BRACKET_BODY;
        lexer->mark_end(lexer);
        return true;
      }
      advance(lexer);
      has_content = true;
      continue;
    }
    advance(lexer);
    has_content = true;
  }
  return false;
}

static bool scan_display_math_body(TSLexer *lexer) {
  bool has_content = false;
  while (lexer->lookahead != 0) {
    if (lexer->lookahead == '\\') {
      advance(lexer);
      if (lexer->lookahead != 0) advance(lexer);
      has_content = true;
      continue;
    }
    if (lexer->lookahead == '$') {
      lexer->mark_end(lexer);
      advance(lexer);
      if (lexer->lookahead == '$') {
        if (!has_content) return false;
        lexer->result_symbol = DISPLAY_MATH_BODY;
        return true;
      }
      has_content = true;
      continue;
    }
    advance(lexer);
    has_content = true;
  }
  return false;
}

static bool scan_inline_math_open_at_dollar(TSLexer *lexer) {
  if (lexer->lookahead != '$') return false;
  advance(lexer);
  // Reject `$$`, `$ `, or EOL.
  if (lexer->lookahead == 0 || lexer->lookahead == '$' ||
      lexer->lookahead == ' ' || lexer->lookahead == '\t' ||
      lexer->lookahead == '\n' || lexer->lookahead == '\r') {
    return false;
  }
  // Mark token end right after the opening `$`, then look ahead for a valid closing `$`.
  lexer->mark_end(lexer);

  bool has_content = false;
  int32_t prev = 0;
  while (lexer->lookahead != 0 && lexer->lookahead != '\n' && lexer->lookahead != '\r') {
    int32_t c = lexer->lookahead;
    if (c == '\\') {
      advance(lexer);
      if (lexer->lookahead != 0 && lexer->lookahead != '\n' && lexer->lookahead != '\r') {
        prev = lexer->lookahead;
        advance(lexer);
      }
      has_content = true;
      continue;
    }
    if (c == '$') {
      if (!has_content || prev == ' ' || prev == '\t') {
        return false;
      }
      advance(lexer);
      if (lexer->lookahead >= '0' && lexer->lookahead <= '9') {
        return false;
      }
      lexer->result_symbol = INLINE_MATH_OPEN;
      return true;
    }
    prev = c;
    advance(lexer);
    has_content = true;
  }
  return false;
}

static bool scan_inline_math_content(TSLexer *lexer) {
  bool has_content = false;
  while (lexer->lookahead != 0 && lexer->lookahead != '\n' && lexer->lookahead != '\r') {
    int32_t c = lexer->lookahead;
    if (c == '\\') {
      advance(lexer);
      if (lexer->lookahead != 0 && lexer->lookahead != '\n' && lexer->lookahead != '\r') {
        advance(lexer);
      }
      has_content = true;
      continue;
    }
    if (c == '$') {
      if (!has_content) return false;
      lexer->result_symbol = INLINE_MATH_CONTENT;
      lexer->mark_end(lexer);
      return true;
    }
    advance(lexer);
    has_content = true;
  }
  return false;
}

bool tree_sitter_word_dsl_external_scanner_scan(
    void *payload,
    TSLexer *lexer,
    const bool *valid_symbols
) {
  (void)payload;

  // Bail out during error recovery (Tree-sitter sets all valid_symbols true).
  if (valid_symbols[RAW_BRACE_BODY] && valid_symbols[RAW_BRACKET_BODY] &&
      valid_symbols[DISPLAY_MATH_BODY] && valid_symbols[INLINE_MATH_CONTENT]) {
    return false;
  }

  if (valid_symbols[RAW_BRACE_BODY]) {
    if (scan_raw_brace_body(lexer)) return true;
  }
  if (valid_symbols[RAW_BRACKET_BODY]) {
    if (scan_raw_bracket_body(lexer)) return true;
  }
  if (valid_symbols[DISPLAY_MATH_BODY]) {
    if (scan_display_math_body(lexer)) return true;
  }
  if (valid_symbols[INLINE_MATH_CONTENT]) {
    if (scan_inline_math_content(lexer)) return true;
  }

  if (valid_symbols[PREAMBLE_OPEN] || valid_symbols[PREAMBLE_CLOSE] ||
      valid_symbols[COMMENT] || valid_symbols[INLINE_MATH_OPEN]) {
    bool at_line_start = (lexer->get_column(lexer) == 0);
    while (lexer->lookahead == ' ' || lexer->lookahead == '\t' ||
           lexer->lookahead == '\r' || lexer->lookahead == '\n') {
      if (lexer->lookahead == '\n') {
        at_line_start = true;
      }
      skip(lexer);
    }

    if (valid_symbols[PREAMBLE_OPEN] && lexer->lookahead == '-') {
      if (scan_fence_at_dash(lexer, PREAMBLE_OPEN)) return true;
    }
    if (valid_symbols[PREAMBLE_CLOSE] && lexer->lookahead == '-') {
      if (scan_fence_at_dash(lexer, PREAMBLE_CLOSE)) return true;
    }
    if (valid_symbols[COMMENT] && lexer->lookahead == '/' &&
        (!valid_symbols[INLINE_MATH_OPEN] || at_line_start)) {
      if (scan_comment_at_slash(lexer)) return true;
    }
    if (valid_symbols[INLINE_MATH_OPEN] && lexer->lookahead == '$') {
      if (scan_inline_math_open_at_dollar(lexer)) return true;
    }
  }
  return false;
}
