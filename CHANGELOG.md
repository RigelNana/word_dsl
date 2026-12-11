# Changelog

## Unreleased

### Changed

- Redesigned the Word DSL surface syntax with a direct cutover while preserving Core/HIR/MIR/LIR semantics, deterministic DOCX bytes, no-write diagnostics, and OOXML schema validity:
  - Split documents cleanly into an optional leading `--- ... ---` Code preamble (`params`, `enum`, `metadata`, `theme`, `style`, `data_store`, `let`, `fn`, `component`) and an `@`-triggered Markup body, eliminating keyword collisions in prose, enabling all inline `@` constructs everywhere in prose/headings/lists/cells, supporting balanced `[...]` inside inline brackets, and keeping email addresses (`alice@example.com`) and inline escapes (`\@`, `\[`, `\]`, etc.) unambiguous.
  - Standardized all built-in enum options on `.variant` dot-shorthand (`.a4`, `.center`, `.fixed`, `.single`, `.auto`, `.小四`, etc.) and enabled contextual `.variant` shorthand alongside qualified `Enum.variant` for user-defined enums across defaults, expressions, `==`/`!=`, `??`, calls, `if`, and `match`/`@match`.
  - Unified all records on `{ key: value }` syntax (`(...)` is strictly grouping and argument lists).
  - Simplified directive ergonomics: `@p`, `@heading(3)[...]`, `@list(.ordered)`, `@header { ... }` / `@footer { ... }` (defaulting to `.default`), `@footnote` / `@endnote`, `@ins` / `@del`, `@comment(...) [...] { ... }`, `@bookmark("...")[...]`, `@word.page()` / `@word.pages()` / `@word.ref("...")` / `@word.page_ref("...")`, `@sdt.<kind>`, flat font properties on character styles and `@span`, and unified `@table(...) { @thead { ... } @row { @cell[...] } }` body syntax with `sdt: { ... }` on rows/cells.
  - Unified `\u{...}` Unicode string literal escapes across both the Pure Frontend evaluator and Core desugaring, and enabled typed equality (`==`/`!=`) on user-defined enums.

### Added

- Completed the v0.30 East Asian typography, document grid & textbox visual primitives vertical slice:
  - Added top-level `settings { ... }` preamble declaration (`punctuation_compression: .none|.compress|.compress_and_kana`, `punctuation_kerning: bool`, `east_asia_layout: bool`, `default_tab_stop: <length>`, `latin_language: "<BCP-47>"`, `east_asia_language: "<BCP-47>"`) emitting ECMA-376 ordered `word/settings.xml` (`w:defaultTabStop`, `w:evenAndOddHeaders`, `w:noPunctuationKerning`, `w:characterSpacingControl`, `w:updateFields`, `w:compat` with `w:balanceSingleByteDoubleByteWidth`/`w:adjustLineHeightInTable`/`w:useFELayout`/`compatibilityMode=15`, `w:themeFontLang`) and `w:docDefaults` language defaults in `word/styles.xml`, with zero XML emitted when omitted.
  - Added section-level `doc_grid: { type: .default|.lines|.lines_and_chars|.snap_to_chars, line_pitch: <length>, char_space: <int> }` emitting `<w:docGrid>` in `CT_SectPr` after `<w:titlePg/>`.
  - Added line-unit paragraph spacing `spacing: { before_lines:, after_lines: }` (non-negative hundredths of a line `0..=316.80`) on paragraph styles and direct `@p(...)`, emitting `w:beforeLines` and `w:afterLines` in `CT_Spacing` attribute order alongside or independent of `w:before`/`w:after`, and enabled ECMA-376 signed `indentation.{start, end}` (`-31680..=31680` twips, `ST_SignedTwipsMeasure`).
  - Added `fit_width: <length>` on `@span(...)` and `font: { ... }` emitting `<w:fitText w:val="..." [w:id="..."]/>` in `CT_RPr` with deterministic run-group IDs per span so adjacent spans never merge while nested runs share a group ID, plus inline `@symbol(font:, char:)` emitting `<w:sym w:font="..." w:char="..."/>` for font-specific symbol glyphs (e.g. Wingdings/Symbol).
  - Expanded `@textbox` with `text_direction: .horizontal|.vertical_rotated|.vertical|.bottom_to_top` (`wps:bodyPr@vert`), `vertical_alignment: .top|.center|.bottom` (`wps:bodyPr@anchor`), `fill: .none|#RRGGBB` (`a:solidFill` / `a:noFill`), and `border: .none|{ color: #RRGGBB, width: <length> }` (`a:ln`), preserving byte-for-byte legacy output when omitted.
  - Updated the lossless CST formatter, LSP (`settings` completion/hover and dot-variant completions for `punctuation_compression`, `doc_grid.type`, `text_direction`, `vertical_alignment`, `fill`, and `border`), documentation, and full `ooxmlsdk` schema validation, determinism, and no-write diagnostic tests.

- Completed the v0.29 academic & formal document layout vertical slice:
  - Fixed consecutive `@` interpolation lexing (`@params.a@params.b`, `@a@b`) so adjacent interpolations are no longer suppressed as email addresses while genuine prose emails (`alice@example.com`) remain literal text.
  - Allowed non-negative `0pt`/`0mm`/`0cm`/`0in` overrides on paragraph `spacing.{before,after}` and `indentation.{start,end,first_line,hanging}` across styles and direct paragraphs to explicitly reset inherited values while keeping `spacing.line.*` and `tabs.position` strictly positive.
  - Added `@section` `break_type` (`.next_page`, `.continuous`, `.even_page`, `.odd_page`, emitted on that section's `<w:sectPr>` including the final section while preserving legacy omission behavior), `page_numbering: { format:, start: }` (`<w:pgNumType>` in strict `CT_SectPr` order), and explicit empty `@header {}` / `@footer {}` clearing (emitting `<w:p></w:p>` to break `linkToPrevious` inheritance).
  - Added built-in Word style customization via `style word.styles.normal: paragraph { ... }` and `style word.styles.heading1`..`word.styles.heading9: paragraph { ... }`, merging cleanly with `outlineLvl`, default `keepNext`/`keepLines`, and `numbering { apply_to_headings: true }`.
  - Added `@word.style_ref(style, number: bool)` emitting locale-independent `STYLEREF 1`..`9` for built-in headings, `STYLEREF "Normal"` for Normal, and `STYLEREF "<name>"` for custom paragraph styles (with `\n` when `number: true`), marking fields dirty and enabling `w:updateFields`.
  - Upgraded `@image` with proportional single-side sizing (`size: { width: L }` or `{ height: L }` computed via checked PNG `IHDR` / JPEG `SOF*` pixel aspect ratios), block `alignment` (`.left`/`.center`/`.right`) and `keep_with_next`, and inline `@image(...)` inside prose, `@p[...]`, `@cell[...]`, `@link[...]`, headers/footers, and notes with part-local drawing relationships and namespaces.
  - Updated the lossless CST formatter, LSP (`documentSymbol`, completion for `word.style_ref`, `word.styles.*`, and `break_type: .`, hover, and go-to-definition for built-in styles), documentation, and end-to-end deterministic + `ooxmlsdk` schema validation test coverage.

- Completed the v0.28 developer tooling & DX vertical slice (JSON diagnostics, lossless CST formatter, validation subcommand, and stdio LSP server):
  - Added UTF-16 position conversion (`Utf16Position`, `SourceFile::utf16_position`, `SourceFile::byte_offset_from_utf16`) handling LF/CRLF, CJK, and surrogate-pair emoji accurately.
  - Added versioned machine-readable JSON diagnostics (`DIAGNOSTIC_JSON_SCHEMA_VERSION`, `DiagnosticReport`) reporting byte ranges, 1-based line/column coordinates, and 0-based UTF-16 ranges, plus `Compiler::check*` and `Compiler::check_for_editor` (which synthesizes deterministic type-matched placeholders for missing required `params` without changing strict `build`/`check` behavior).
  - Added the deterministic, idempotent, lossless CST formatter (`Formatter`) preserving comments, prose lines, escaped prose, inline brackets, string/XML literals, and malformed syntax nodes verbatim while guaranteeing byte-for-byte identical compiled DOCX output.
  - Added the stdio LSP server (`LspServer`, built on `lsp-server` and `lsp-types`) reusing the real compiler pipeline and CST formatter with live diagnostics, whole-document formatting, context-aware completion (`styles.`, `numbering.`, `params.`, `word.`, `sdt.`, `theme.`, `<Enum>.`, dot variants, `@` directives, bookmark/list-id strings, preamble properties), document symbols, hover docs, and go-to-definition.
  - Expanded the CLI while preserving backwards-compatible `word-dsl <INPUT>` invocation: added `build`, `check`, `fmt` (`--check`, `--stdout`, `--stdin`, atomic in-place write), `lsp`, and `--format human|json`.
  - Added official zero-dependency Neovim plugin under `editors/nvim/` (`ftdetect`, dual-mode `syntax/word_dsl.vim`, `ftplugin`, native Neovim 0.11+ `lsp/word_dsl.lua`, `lua/word_dsl/init.lua`, and `:WordDslBuild` / `:WordDslCheck` / `:WordDslFormat` commands).
  - Added unit, CLI, formatter (idempotence + byte-for-byte DOCX equivalence + error resilience), and in-memory/stdio LSP integration tests.

- Completed the breaks, tabs, and hyperlinks vertical slice:
  - Added lossless block and inline `@page_break` / `@column_break`, inline `@br` (with optional `clear: .none|.left|.right|.all`), inline `@tab`, and external/internal `@link("url" | url: "..." | bookmark: "...", tooltip: "...")[...]` across Surface, Core, HIR, MIR, LIR, and OOXML emission.
  - Added strict URL scheme allowlist validation (`http://`, `https://`, `mailto:`, `tel:`), forward-resolved internal bookmark anchors (`w:anchor`), part-local deduplicated external hyperlink relationships (`TargetMode="External"` across main, header, footer, footnote, endnote, and comment stories), and schema-valid `<w:br>`, `<w:tab>`, and `<w:hyperlink>` serialization.
  - Added end-to-end deterministic, no-write diagnostic, control-flow expansion, and `ooxmlsdk` schema validation tests.

- Completed the v0.27 multilevel lists and numbering vertical slice:
  - Added preamble `numbering <name> { apply_to_headings: ..., levels: [...] }` declarations supporting 1–9 levels, 13 OOXML numbering formats (including Chinese counting/legal and circled ideographs), level text templates (`%1`..`%k` validated against level depth), start values, alignment, suffix (`.tab`/`.space`/`.nothing`), physical indent/hanging, and `restart: false | <parent level>`.
  - Added indented Markdown multilevel lists, explicit nested `@list` with parameter inheritance, multi-block `@item { ... }` bodies with automatic continuation indentation and table-leading anchors, `@if`/`@for`/`@match` control flow inside `@list`, inline `@list(format:, text:, start:)` shorthand, story-scoped `id:`/`continue_from:` list continuation, and on-demand `apply_to_headings: true` heading auto-numbering binding `Heading1..HeadingN` in `word/styles.xml` and `word/numbering.xml`.
  - Preserved byte-for-byte single-level list output and added deterministic, no-write diagnostic, and `ooxmlsdk` schema validation coverage across all numbering features.

- Expanded `span` from required named-character-style references to optional `style` plus direct `font`/`color` run formatting, with field-wise nested overrides and schema-ordered `w:rStyle`/direct `w:rPr` emission.
- Added the full non-art geometric `ST_Border` line set, including triple, asymmetric thin/thick gap families, double wave, dash-dot, 3D, outset, and inset values across paragraph, table, and cell borders.
- Added deterministic DOCX, nesting/override, table/cell reuse, no-write diagnostic, and OOXML schema-validation coverage for direct spans and compound borders.

- Completed the v0.14 bookmark/reference vertical slice.
- Added lossless `[[bookmark(name: "...") [inline content]]` ranges in main, header, and footer stories, with note-story declarations rejected before emission.
- Added document-wide logical bookmark resolution with forward references, duplicate-name diagnostics, and typed IDs across Core, HIR, MIR, and LIR.
- Added `word.ref(name:)` and `word.page_ref(name:)` as typed, clickable, dirty simple fields without fabricated cached results.
- Added deterministic OOXML bookmark IDs and generated lexical names, paired `w:bookmarkStart`/`w:bookmarkEnd` markers at run boundaries, and schema-valid `REF`/`PAGEREF` instructions.
- Added end-to-end coverage for marker ordering, multiple IDs, cross-story references, invalid arguments, duplicate and undefined symbols, note-story rejection, deterministic output, package closure, and OOXML validation.

- Completed the v0.15 legacy comment vertical slice.
- Added lossless `[[comment(author:, initials:) [anchor] { body }]]` syntax with typed author metadata, non-empty same-paragraph anchors, and independent block-body stories.
- Added typed comment IDs and catalogs across Core, HIR, MIR, and LIR; shared run-boundary range events; deterministic `w:id` allocation; paired anchor markers; and immediate `w:commentReference` runs.
- Added on-demand `word/comments.xml`, content type, main-document relationship, field-update aggregation, and comment-body-local image relationships.
- Added stable diagnostics for invalid arguments, empty anchors/bodies, nested comments, and unsupported header/footer/note stories without partial output.
- Added end-to-end coverage for rich anchors and bodies, multiple IDs, marker ordering, deterministic bytes, local image relationships, package closure, CLI generation, and OOXML schema validation.

- Completed the v0.16 insertion/deletion revision vertical slice.
- Added lossless `[[revision(kind: insert|delete, author:, date:) [inline content]]` syntax with required typed kind/author metadata, optional strict RFC 3339 dates, non-empty same-paragraph ranges, and no ambient-clock defaults.
- Added independent typed revision IDs and catalogs across Core, HIR, MIR, and LIR; shared run-boundary events; stable source-order `w:id` allocation; and revision-aware run-merge barriers.
- Added schema-valid `w:ins`/`w:del` wrappers, preserving rich run properties and `xml:space`, with deletion text emitted as `w:delText` and insertion text retained as `w:t`.
- Added stable diagnostics for invalid metadata, empty/nested ranges, unsupported inline constructs, and unsupported stories without partial output.
- Added deterministic, schema-valid library and CLI coverage while keeping `w:trackRevisions` as a separate, not-yet-enabled document policy.

- Completed the v0.17 formatting and floating-textbox vertical slice.
- Added paragraph and character style catalogs, typed `span(style:)` ranges, four-script literal/theme font families, the complete Chinese size mapping, horizontal scale, character spacing, baseline position, kerning, underline color, highlight, and standard Word font effects.
- Expanded direct paragraphs and paragraph styles with distributed alignment, independent bidirectional reading order and all six standard horizontal/vertical text-flow directions, outline levels, physical and hundredth-character indentation, all three line-spacing rules, pagination, tabs, borders, shading, grid/line-number suppression, hyphenation, CJK spacing/punctuation controls, and section-level line numbering.
- Added typed floating textboxes with signed positioning, page/margin/column/character and page/margin/paragraph/line anchors, all wrap families, body/wrap margins, z-order, overlap, visibility and lock controls, independent textbox stories, nested rich blocks/images, and part-local drawing-ID allocation.
- Added stable wrong-style-kind, span, formatting, line-numbering, border/shading, and textbox diagnostics with zero-output failures, deterministic bytes, canonical `CT_RPr`/`CT_PPr` order, and OOXML SDK schema validation.

- Completed the v0.18 structured-document-tag and Custom XML vertical slice.
- Added top-level `data_store` declarations with canonical GUIDs, well-formed XML validation, optional schema references, typed store handles, deterministic `customXml/itemN.xml` and `itemPropsN.xml` parts, relationships, and content types.
- Added typed inline, block, table-row, and table-cell content controls across Surface/Core/HIR/MIR/LIR, covering rich/plain text, combo box, drop-down list, date, picture, checkbox, group, building block, equation, citation, bibliography, repeating section, and repeating-section item kinds.
- Added deterministic conflict-free SDT IDs, typed locks/appearance/color/placeholders/data binding, all supported stories including textboxes, conditional `w14`/`w15` MCE declarations, stable invalid-scope/property/binding diagnostics, zero-output failures, deterministic bytes, CLI generation, and OOXML SDK schema validation.

- Completed the v0.19 parameterized-document pure-front-end vertical slice.
- Added typed immutable host inputs through library `InputValues` and CLI `--params` JSON objects, with exact string/bool/i64/decimal validation, defaults, duplicate-key preservation, and stable input diagnostics.
- Added lossless `params`/top-level `let`, a bounded pure exact evaluator, inline value interpolation, nested block `if/else` specialization, and selected dynamic content-control bool constructor arguments.
- Kept params, bindings, expressions, interpolation, and conditional nodes out of typed Core/HIR/MIR/LIR; invalid source or inputs leave output untouched, while identical source/input pairs remain byte deterministic.
- Added end-to-end coverage for defaults and overrides, every v0.19 operator, branch specialization across nested block containers, stable diagnostic codes/spans, CLI parameter files, deterministic DOCX bytes, and OOXML SDK validation.

- Completed the v0.20 finite collection-expansion vertical slice.
- Added recursive `list<T>` and structural-record parameter schemas, exact recursive JSON object/array decoding with nested duplicate preservation, schema-order normalization, list/record literals, record member access, and lexical loop locals.
- Added lossless single-binding block `for`, nested `if`/`for` specialization with per-iteration `ExpansionId` isolation, source-order and empty-list semantics, all block-story coverage, and deterministic collection/output budgets.
- Split the pure frontend into input, evaluator, expansion-planner, and orchestration/schema modules while keeping params, host values, expressions, conditions, loops, and expansion identities out of typed Core/HIR/MIR/LIR.
- Added stable nested-schema, non-iterable, collection-budget, and expansion-budget diagnostics; deterministic DOCX and OOXML SDK coverage includes main, header/footer, note, comment, textbox, and content-control stories.

- Completed the v0.21 static callable and document-component vertical slice.
- Added lossless typed `fn`, `blocks`/`inline` `component`, call expressions, positional/named/default arguments, conditional expressions, and checked `*` for int/decimal evaluation.
- Added a static callable catalog with duplicate/name/kind/argument/return-type diagnostics, lexical default validation, non-recursive call-DAG enforcement, deterministic declaration/parameter/edge/call/depth budgets, and runtime type rechecks.
- Added per-call `ExpansionId` isolation for nested block and typed inline component expansion across existing stories; callable syntax and evaluator state disappear before Core/HIR/MIR/LIR.
- Added deterministic end-to-end coverage for nested functions/components, exact defaults, loop-local record arguments, wrong contexts and types, missing/unknown/duplicate arguments, recursion rejection, no-write failures, DOCX content, and lossless CST typing.

- Completed the v0.22 typed-expression-plan and finite-list-comprehension vertical slice.
- Added lossless single-binding list comprehensions with optional bool filters, lexical shadowing, empty/source-order semantics, inclusive integer ranges, and top-level binding calls to declared data functions.
- Replaced the duplicate static/runtime token evaluators with one typed expression lowering for literals, names/members, collections, conditionals, operators, calls, ranges, and comprehensions; runtime plans are cached by source span.
- Unified generated-collection, comprehension/block-loop iteration, callable invocation, and depth limits in the Pure Frontend; stable type/non-iterable/filter/budget diagnostics still prevent Core construction and output writes.
- Added deterministic, schema-valid coverage for comprehension filtering/mapping, range evaluation, empty results, function/component/loop-local interaction, shadow restoration, budget failures, lossless CST typing, and CLI DOCX generation.

- Completed the v0.23 nominal-enum, option, and exhaustive-match vertical slice.
- Added lossless payload-free `enum`, recursive nominal type references, single-layer `option<T>`, `none`, expression/block `match`, `??`, and `?.`, with enum/option types available across params, records, functions, components, bindings, and comprehensions.
- Added shared private `TypeCatalog` and `ResolvedMatchPlan` seams for enum/host normalization, pattern resolution, exhaustiveness/unreachability checks, arm-local binding types, and deterministic selected-arm evaluation/expansion without Core/HIR/MIR/LIR leakage.
- Added stable duplicate/unknown enum and variant, invalid enum/null/nested-option, invalid/non-exhaustive/unreachable match diagnostics; invalid builds preserve no-write behavior while valid output remains byte-deterministic and schema-valid.

- Completed the v0.24 dynamic table row/cell vertical slice.
- Added lossless `table { header/row { cell } }` grammar with inline and rich-block cells, mutually exclusive legacy arguments, explicit header placement, and table/row-context `if`/`match`/`for` expansion.
- Reused the Pure Frontend typed evaluator, lexical locals, match plans, `ExpansionId`, constructor bool values, and finite expansion budgets for nested table structures without adding control-flow state to Core/HIR/MIR/LIR.
- Unified body and legacy tables in the existing typed span/width/occupancy pipeline, extended Core through LIR table cells to rich block vectors, preserved row/cell content controls, and capped occupancy allocation at 1,000,000 slots.
- Added deterministic, schema-valid coverage for JSON-driven rows, nested table/row control flow, inline components, lists and multiple paragraphs in cells, row/column spans, content controls, header-only empty input, header/mixing failures, expansion and occupancy budgets, wide grids, CLI generation, and no-write failures.

- Completed the v0.25 table/row/cell direct-formatting vertical slice.
- Added typed table alignment/indent/direction/cell spacing/default margins/borders/shading, row exact/at-least height and split control, and cell margins/borders/shading/vertical alignment/text direction/wrap/fit-text across independent Core, HIR, MIR, and LIR models.
- Reused the validated paragraph border/shading/text-direction value domains, normalized table measurements to Word twips, preserved source-cell formatting across vertical continuations, and kept named table styles/conditional banding out of this direct-format slice.
- Added schema-ordered `tblPr`/`trPr`/`tcPr` emission with repeat-header ownership, inverse `cantSplit`/`noWrap` semantics, explicit false preservation, deterministic DOCX output, schema validation, CLI generation, and no-write diagnostics for malformed formats.

- Completed the v0.26 page/section standard-layout vertical slice.
- Expanded `page` with A3/A4/A5/Letter/Legal/Tabloid and custom sizes, portrait/landscape orientation, uniform or four-side margins, header/footer distance, gutter, and mirror margins; expanded `columns` with a typed count/spacing/separator record while retaining the scalar shorthand.
- Added independent Core/HIR/MIR/LIR `SectionFormat` and page/column value models, Word-twips normalization, canonical preset dimensions, landscape swapping, explicit-false preservation, and the Word column-count limit of 45.
- Added schema-ordered `pgSz`/`pgMar`/`mirrorMargins`/`lnNumType`/`cols` emission, legacy XML regression coverage, preset/custom layout tests, stable invalid no-write diagnostics, deterministic library and CLI DOCX bytes, and OOXML SDK schema validation.

### Documentation

- Updated the DSL language design, DSL/IR architecture, and IR model with the v0.18 SDT/Custom XML executable syntax, typed catalogs and stories, schema mappings, package plan, MCE boundary, and current capability limits; the existing OOXML research notes remain the normative vocabulary/source map.
- Updated the DSL language design, DSL/IR architecture, and IR model with the v0.19 pure-front-end seam, executable parameter/evaluator subset, expansion boundary, deterministic host-input contract, and current dynamic-constructor limit.
- Updated the DSL language design, DSL/IR architecture, and IR model with the v0.20 recursive host-value contract, finite `for` semantics, lexical scoping, expansion-instance plan, all-story erasure boundary, and exact security budgets.
- Updated the DSL language design, DSL/IR architecture, and IR model with the v0.21 callable grammar, static catalog/DAG/type boundary, function evaluator, block/inline component instance plan, current limits, and Core-erasure invariant.
- Updated the DSL language design, DSL/IR architecture, and IR model with the v0.22 `TypedExprPlan` seam, comprehension/range grammar and lexical scope, two-stage callable catalog, shared evaluation budgets, plan erasure boundary, and current finite-subset limits.
- Updated the DSL language design, DSL/IR architecture, and IR model with the v0.23 enum/option host contract, expression and block match grammar, shared nominal-type/match-plan seams, selected-arm semantics, option sugar, diagnostics, and Core-erasure invariant.
- Updated the DSL language design, DSL/IR architecture, and IR model with the v0.24 table/header/row/cell grammar, context-aware finite expansion model, rich-cell block propagation, legacy cutover rules, occupancy allocation cap, zero-row semantics, and Core-erasure invariant.
- Updated the DSL language design, DSL/IR architecture, and IR model with the v0.25 table/row/cell format grammar, typed per-layer format propagation, MIR twips/continuation normalization, schema-ordered OOXML mappings, direct-format limits, and next page/section slice.
- Updated the DSL language design, DSL/IR architecture, and IR model with the v0.26 page/section grammar, per-layer `SectionFormat` seam, page/column value domains, MIR twips/orientation normalization, schema-ordered OOXML mappings, equal-column limit, compatibility defaults, and next numbering slice.
- Reworked the root README around an audience-first overview, capability map, verified quick starts, progressive DSL guide, compact constructor/style reference, Rust API, compiler guarantees, explicit limitations, and architecture navigation.
- Updated `README.md`, `CHANGELOG.md`, and `docs/dsl-language-design.md` with the v0.28 CLI subcommands (`build`, `check`, `fmt`, `lsp`), JSON diagnostic schema v1, lossless CST formatter, and stdio LSP server documentation.
