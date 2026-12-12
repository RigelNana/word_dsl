" Vim syntax file
" Language: Word DSL (.wdsl)

if exists("b:current_syntax")
  finish
endif

" Top-of-file Code preamble (`--- ... ---`)
syntax region wordDslPreamble start=/\%^---$/ end=/^---$/ contains=wordDslFence,wordDslComment,wordDslKeyword,wordDslType,wordDslBoolean,wordDslNone,wordDslString,wordDslColor,wordDslLength,wordDslNumber,wordDslVariant,wordDslOperator,wordDslNamespace fold keepend
syntax match wordDslFence /^---$/ contained

" Shared code elements (inside preamble, argument lists, and @{...} interpolations)
syntax match wordDslComment /\/\/.*$/
syntax keyword wordDslKeyword contained import as preset bibliography settings params enum let fn component metadata theme style numbering data_store if else for in match blocks inline
syntax keyword wordDslType contained string bool int decimal option list paragraph character table page doc_grid
syntax keyword wordDslBoolean contained true false
syntax keyword wordDslNone contained none
syntax keyword wordDslNamespace contained styles presets numbering data_stores params theme word sdt
syntax region wordDslString contained start=/"/ skip=/\\./ end=/"/
syntax region wordDslString contained start=/'/ skip=/\\./ end=/'/
syntax match wordDslColor contained /#\x\{6}\>/
syntax match wordDslLength contained /\<\d\+\%(\.\d\+\)\=\%(pt\|mm\|cm\|in\|%\)/
syntax match wordDslNumber contained /\<-\=\d\+\%(\.\d\+\)\=\>/
syntax match wordDslVariant contained /\.[A-Za-z_][A-Za-z0-9_]*/
syntax match wordDslOperator contained /->\|=>\|\.\.=\|??\|?\. \|==\|!=\|<=\|>=\|&&\|||\|[+\-*!<>]/

" Markup mode
syntax match wordDslMarkupComment /^\s*\/\/.*$/
syntax match wordDslHeading /^\s*#\{1,6}\s\+.*$/ contains=wordDslDirective,wordDslInlineInterp,wordDslInlineStrong,wordDslInlineEmph,wordDslEscape
syntax match wordDslListMarker /^\s*\%(-\|\d\+\.\)\s\+/
syntax match wordDslEscape /^\s*\\/
syntax match wordDslEscape /\\[@\[\]*_^~\\]/

" Directives (`@section`, `@table`, `@word.page`, `@sdt.rich_text`, `@if`, etc.)
syntax match wordDslControlDirective /@\%(if\|else\|for\|match\)\>/
syntax match wordDslDirective /@\%(document\|section\|header\|footer\|p\|prose\|heading\|list\|item\|table\|thead\|row\|cell\|image\|textbox\|math\|code\|caption\|cite\|bibliography\|include\|children\|page_break\|column_break\|br\|tab\|symbol\|link\|span\|bookmark\|comment\|ins\|del\|footnote\|endnote\)\>/
syntax match wordDslBuiltinDirective /@\%(word\|sdt\)\.[A-Za-z_][A-Za-z0-9_]*/

" Value / component interpolations (avoid matching email addresses like a@b.com)
syntax match wordDslInlineInterp /\%([A-Za-z0-9]\)\@<!@[A-Za-z_][A-Za-z0-9_]*\%(\.[A-Za-z_][A-Za-z0-9_]*\)*/
syntax region wordDslExprInterp start=/@{/ end=/}/ contains=wordDslKeyword,wordDslBoolean,wordDslNone,wordDslNamespace,wordDslString,wordDslColor,wordDslLength,wordDslNumber,wordDslVariant,wordDslOperator

" Argument lists on directives (`@p(...)`, `@list(...)`, `@table(...)`)
syntax region wordDslArgs start=/(/ end=/)/ contains=wordDslArgs,wordDslRecord,wordDslListExpr,wordDslComment,wordDslKeyword,wordDslType,wordDslBoolean,wordDslNone,wordDslNamespace,wordDslString,wordDslColor,wordDslLength,wordDslNumber,wordDslVariant,wordDslOperator,wordDslNamedArg
syntax region wordDslRecord contained start=/{/ end=/}/ contains=wordDslRecord,wordDslListExpr,wordDslComment,wordDslBoolean,wordDslNone,wordDslNamespace,wordDslString,wordDslColor,wordDslLength,wordDslNumber,wordDslVariant,wordDslOperator,wordDslNamedArg
syntax region wordDslListExpr contained start=/\[/ end=/\]/ contains=wordDslRecord,wordDslListExpr,wordDslComment,wordDslKeyword,wordDslBoolean,wordDslNone,wordDslNamespace,wordDslString,wordDslColor,wordDslLength,wordDslNumber,wordDslVariant,wordDslOperator
syntax match wordDslNamedArg contained /\<[A-Za-z_][A-Za-z0-9_]*\ze\s*:/

" Inline emphasis sugar in prose
syntax region wordDslInlineStrong start=/\*\*\S\@=/ end=/\S\@<=\*\*/ oneline contains=wordDslDirective,wordDslBuiltinDirective,wordDslInlineInterp,wordDslExprInterp,wordDslEscape
syntax region wordDslInlineEmph start=/\*\@<!\*\S\@=/ end=/\S\@<=\*\*\@!/ oneline contains=wordDslDirective,wordDslBuiltinDirective,wordDslInlineInterp,wordDslExprInterp,wordDslEscape
syntax region wordDslInlineUnderline start=/__\S\@=/ end=/\S\@<=__/ oneline contains=wordDslDirective,wordDslBuiltinDirective,wordDslInlineInterp,wordDslExprInterp,wordDslEscape
syntax region wordDslInlineStrike start=/\~\~\S\@=/ end=/\S\@<=\~\~/ oneline contains=wordDslDirective,wordDslBuiltinDirective,wordDslInlineInterp,wordDslExprInterp,wordDslEscape

highlight default link wordDslFence PreProc
highlight default link wordDslComment Comment
highlight default link wordDslMarkupComment Comment
highlight default link wordDslKeyword Keyword
highlight default link wordDslType Type
highlight default link wordDslBoolean Boolean
highlight default link wordDslNone Constant
highlight default link wordDslNamespace Identifier
highlight default link wordDslString String
highlight default link wordDslColor Constant
highlight default link wordDslLength Number
highlight default link wordDslNumber Number
highlight default link wordDslVariant Constant
highlight default link wordDslOperator Operator
highlight default link wordDslNamedArg Identifier
highlight default link wordDslHeading Title
highlight default link wordDslListMarker Special
highlight default link wordDslEscape SpecialChar
highlight default link wordDslControlDirective Conditional
highlight default link wordDslDirective Function
highlight default link wordDslBuiltinDirective Special
highlight default link wordDslInlineInterp Identifier
highlight default link wordDslExprInterp Special
highlight default link wordDslInlineStrong Bold
highlight default link wordDslInlineEmph Italic
highlight default link wordDslInlineUnderline Underlined
highlight default link wordDslInlineStrike Comment

let b:current_syntax = "word_dsl"
