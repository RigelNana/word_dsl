use super::*;

impl SurfaceDesugar<'_> {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn lower_heading(
        heading: syntax::Heading,
        style_names: StyleNames<'_>,
        content_controls: &mut ContentControlContext<'_>,
        notes: &mut NoteCatalog,
        bookmarks: &mut BookmarkCatalog,
        comments: &mut CommentCatalog,
        revisions: &mut RevisionCatalog,
        story: ContentStory,
    ) -> Result<Heading, Vec<Diagnostic>> {
        let origin = heading.origin();
        let syntax = if heading.is_markdown() {
            HeadingSyntaxOrigin::Markdown
        } else {
            HeadingSyntaxOrigin::Explicit
        };
        let level = if syntax == HeadingSyntaxOrigin::Markdown {
            let Some(level_token) = heading.level_token() else {
                return Err(vec![Diagnostic::internal_invariant(
                    "parsed heading has no level token",
                    origin,
                )]);
            };
            let raw_level = level_token.text();
            let Some(level) = u8::try_from(raw_level.len())
                .ok()
                .and_then(OutlineLevel::new)
            else {
                return Err(vec![Diagnostic::invalid_heading_level(
                    raw_level,
                    SourceSpan::from_range(level_token.text_range()),
                )]);
            };
            level
        } else {
            let mut found_level = None;
            let mut seen = false;
            for argument in heading.call_arguments() {
                if let Some(name_token) = argument.name()
                    && name_token.text() != "level"
                {
                    return Err(vec![Diagnostic::invalid_heading_level(
                        name_token.text(),
                        SourceSpan::from_range(name_token.text_range()),
                    )]);
                }
                if seen {
                    return Err(vec![Diagnostic::invalid_heading_level(
                        "duplicate level",
                        argument.origin(),
                    )]);
                }
                seen = true;
                let Some(value) = argument.value() else {
                    return Err(vec![Diagnostic::invalid_heading_level(
                        "<missing>",
                        argument.origin(),
                    )]);
                };
                let token = (!value.is_negative())
                    .then(|| value.scalar_token())
                    .flatten();
                let parsed = token
                    .as_ref()
                    .filter(|token| token.kind() == syntax::SyntaxKind::IntegerLiteral)
                    .and_then(|token| token.text().parse::<u8>().ok())
                    .and_then(OutlineLevel::new);
                let Some(level) = parsed else {
                    let raw = if value.is_negative() {
                        format!(
                            "-{}",
                            value
                                .scalar_token()
                                .map_or("<invalid>".to_owned(), |t| t.text().to_owned())
                        )
                    } else {
                        token.map_or("<non-scalar>".to_owned(), |t| t.text().to_owned())
                    };
                    return Err(vec![Diagnostic::invalid_heading_level(
                        &raw,
                        value.origin(),
                    )]);
                };
                found_level = Some(level);
            }
            let Some(level) = found_level else {
                return Err(vec![Diagnostic::invalid_heading_level("<missing>", origin)]);
            };
            level
        };
        let content = match heading.content() {
            Some(content) => Self::lower_inline_sequence(
                content,
                style_names,
                content_controls,
                notes,
                bookmarks,
                comments,
                revisions,
                story,
            )?,
            None => InlineSequence::new(),
        };
        Ok(Heading::new(level, content, origin, syntax))
    }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn lower_list(
        list: syntax::ListBlock,
        style_names: StyleNames<'_>,
        content_controls: &mut ContentControlContext<'_>,
        notes: &mut NoteCatalog,
        bookmarks: &mut BookmarkCatalog,
        comments: &mut CommentCatalog,
        revisions: &mut RevisionCatalog,
        story: ContentStory,
    ) -> Result<ListBlock, Vec<Diagnostic>> {
        let origin = list.origin();
        let syntax = if list.is_markdown() {
            ListSyntaxOrigin::Markdown
        } else {
            ListSyntaxOrigin::Explicit
        };
        let parent_nesting = content_controls.list_nesting();
        let depth = parent_nesting.map_or(0, |nesting| nesting.depth + 1);
        let mut diagnostics = Vec::new();

        let (config, id, child_nesting) = if syntax == ListSyntaxOrigin::Markdown {
            Self::lower_markdown_list_config(&list, depth, origin, &mut diagnostics)
        } else {
            Self::lower_explicit_list_config(
                &list,
                depth,
                parent_nesting,
                content_controls,
                origin,
                &mut diagnostics,
            )
        };

        let previous_nesting = content_controls.replace_list_nesting(Some(child_nesting));
        let mut entries = Vec::new();
        Self::lower_list_entries(
            list.entries(),
            style_names,
            content_controls,
            notes,
            bookmarks,
            comments,
            revisions,
            story,
            &mut entries,
            &mut diagnostics,
        );
        content_controls.replace_list_nesting(previous_nesting);

        if diagnostics.is_empty() {
            Ok(ListBlock::new(
                config.expect("validated list has a configuration"),
                id,
                entries,
                origin,
                syntax,
            ))
        } else {
            Err(diagnostics)
        }
    }

    fn lower_markdown_list_config(
        list: &syntax::ListBlock,
        depth: usize,
        origin: SourceSpan,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> (
        Option<ListConfig>,
        Option<(String, SourceSpan)>,
        ListNesting,
    ) {
        if depth >= numbering::MAX_LIST_DEPTH {
            diagnostics.push(Diagnostic::list_depth_exceeded(
                depth + 1,
                numbering::MAX_LIST_DEPTH,
                origin,
            ));
        }
        let Some(kind_token) = list.kind_token() else {
            diagnostics.push(Diagnostic::internal_invariant(
                "parsed list has no kind token",
                origin,
            ));
            return (
                None,
                None,
                ListNesting {
                    depth,
                    active_numbering: None,
                    parent_is_unordered: false,
                },
            );
        };
        let kind_span = SourceSpan::from_range(kind_token.text_range());
        let kind = match kind_token.text() {
            "-" => ListKind::Unordered,
            raw if raw.bytes().all(|byte| byte.is_ascii_digit()) => ListKind::Ordered,
            raw => {
                diagnostics.push(Diagnostic::invalid_list_kind(raw, kind_span));
                return (
                    None,
                    None,
                    ListNesting {
                        depth,
                        active_numbering: None,
                        parent_is_unordered: false,
                    },
                );
            }
        };
        let start = match (kind, list.start_token()) {
            (ListKind::Unordered, Some(token)) => {
                diagnostics.push(Diagnostic::invalid_unordered_list_start(
                    token.text(),
                    SourceSpan::from_range(token.text_range()),
                ));
                ListStart::ONE
            }
            (ListKind::Unordered, None) | (ListKind::Ordered, None) => ListStart::ONE,
            (ListKind::Ordered, Some(token)) => {
                let raw = token.text();
                match raw.parse::<u32>().ok().and_then(ListStart::new) {
                    Some(value) => value,
                    None => {
                        diagnostics.push(Diagnostic::invalid_list_start(
                            raw,
                            SourceSpan::from_range(token.text_range()),
                        ));
                        ListStart::ONE
                    }
                }
            }
        };
        (
            Some(ListConfig::Builtin {
                kind,
                format: None,
                text: None,
                start,
            }),
            None,
            ListNesting {
                depth,
                active_numbering: None,
                parent_is_unordered: kind == ListKind::Unordered,
            },
        )
    }

    fn lower_explicit_list_config(
        list: &syntax::ListBlock,
        depth: usize,
        parent_nesting: Option<ListNesting>,
        content_controls: &ContentControlContext<'_>,
        origin: SourceSpan,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> (
        Option<ListConfig>,
        Option<(String, SourceSpan)>,
        ListNesting,
    ) {
        let mut positional_seen = false;
        let mut kind: Option<(ListKind, SourceSpan)> = None;
        let mut numbering_ref: Option<(NumberingId, SourceSpan)> = None;
        let mut numbering_seen = false;
        let mut format: Option<(NumberingFormat, SourceSpan)> = None;
        let mut format_seen = false;
        let mut text: Option<(String, SourceSpan)> = None;
        let mut text_seen = false;
        let mut start: Option<(ListStart, SourceSpan, String)> = None;
        let mut start_seen = false;
        let mut id: Option<(String, SourceSpan)> = None;
        let mut id_seen = false;
        let mut continue_from: Option<(String, SourceSpan)> = None;
        let mut continue_from_seen = false;

        let max_placeholder_level = (depth + 1).min(numbering::MAX_LIST_DEPTH);

        for argument in list.call_arguments() {
            let argument_origin = argument.origin();
            let Some(value) = argument.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed list argument has no value",
                    argument_origin,
                ));
                continue;
            };
            match argument.name() {
                None => {
                    if positional_seen {
                        diagnostics.push(Diagnostic::invalid_list_argument(
                            "positional",
                            "at most one positional list kind or numbering reference",
                            argument_origin,
                        ));
                        continue;
                    }
                    positional_seen = true;
                    if let Some(reference) = Self::qualified_name(&value) {
                        if numbering_seen {
                            diagnostics.push(Diagnostic::duplicate_list_argument(
                                "numbering",
                                argument_origin,
                            ));
                            continue;
                        }
                        numbering_seen = true;
                        match content_controls.resolve_numbering_ref(
                            &reference,
                            value.origin(),
                            diagnostics,
                        ) {
                            Ok(Some(def_id)) => numbering_ref = Some((def_id, value.origin())),
                            Ok(None) => {}
                            Err(()) => diagnostics.push(Diagnostic::invalid_list_argument(
                                "numbering",
                                "a declared numbering reference `numbering.<name>` or list kind `.unordered`/`.ordered`",
                                value.origin(),
                            )),
                        }
                    } else {
                        if kind.is_some() {
                            diagnostics
                                .push(Diagnostic::duplicate_list_argument("kind", argument_origin));
                            continue;
                        }
                        if let Some(parsed) = Self::parse_list_kind_expression(&value, diagnostics)
                        {
                            kind = Some((parsed, value.origin()));
                        }
                    }
                }
                Some(name_token) => {
                    let name = name_token.text();
                    let name_span = SourceSpan::from_range(name_token.text_range());
                    match name {
                        "kind" => {
                            if kind.is_some() {
                                diagnostics
                                    .push(Diagnostic::duplicate_list_argument(name, name_span));
                                continue;
                            }
                            if let Some(parsed) =
                                Self::parse_list_kind_expression(&value, diagnostics)
                            {
                                kind = Some((parsed, value.origin()));
                            }
                        }
                        "numbering" => {
                            if numbering_seen {
                                diagnostics
                                    .push(Diagnostic::duplicate_list_argument(name, name_span));
                                continue;
                            }
                            numbering_seen = true;
                            if let Some(reference) = Self::qualified_name(&value) {
                                match content_controls.resolve_numbering_ref(
                                    &reference,
                                    value.origin(),
                                    diagnostics,
                                ) {
                                    Ok(Some(def_id)) => {
                                        numbering_ref = Some((def_id, value.origin()));
                                    }
                                    Ok(None) => {}
                                    Err(()) => diagnostics.push(Diagnostic::invalid_list_argument(
                                        "numbering",
                                        "a declared numbering reference `numbering.<name>`",
                                        value.origin(),
                                    )),
                                }
                            } else {
                                diagnostics.push(Diagnostic::invalid_list_argument(
                                    "numbering",
                                    "a declared numbering reference `numbering.<name>`",
                                    value.origin(),
                                ));
                            }
                        }
                        "format" => {
                            if format_seen {
                                diagnostics
                                    .push(Diagnostic::duplicate_list_argument(name, name_span));
                                continue;
                            }
                            format_seen = true;
                            match Self::lower_numbering_format_value(&value) {
                                Some(parsed) => format = Some((parsed, value.origin())),
                                None => diagnostics.push(Diagnostic::invalid_list_argument(
                                    "format",
                                    Self::NUMBERING_FORMAT_EXPECTED,
                                    value.origin(),
                                )),
                            }
                        }
                        "text" => {
                            if text_seen {
                                diagnostics
                                    .push(Diagnostic::duplicate_list_argument(name, name_span));
                                continue;
                            }
                            text_seen = true;
                            if let Some(decoded) =
                                Self::parse_list_string_argument(&value, "text", diagnostics)
                            {
                                if NumberingLevelSpec::is_valid_text(
                                    &decoded,
                                    max_placeholder_level,
                                ) {
                                    text = Some((decoded, value.origin()));
                                } else {
                                    diagnostics.push(Diagnostic::invalid_list_argument(
                                        "text",
                                        &format!(
                                            "a level template whose `%k` placeholders reference only levels `1..={max_placeholder_level}`"
                                        ),
                                        value.origin(),
                                    ));
                                }
                            }
                        }
                        "start" => {
                            if start_seen {
                                diagnostics
                                    .push(Diagnostic::duplicate_list_argument(name, name_span));
                                continue;
                            }
                            start_seen = true;
                            if let Some((parsed, raw)) =
                                Self::parse_list_start_expression(&value, diagnostics)
                            {
                                start = Some((parsed, value.origin(), raw));
                            }
                        }
                        "id" => {
                            if id_seen {
                                diagnostics
                                    .push(Diagnostic::duplicate_list_argument(name, name_span));
                                continue;
                            }
                            id_seen = true;
                            if depth > 0 {
                                diagnostics.push(Diagnostic::invalid_list_argument(
                                    "id",
                                    "only supported on top-level lists",
                                    name_span,
                                ));
                                continue;
                            }
                            if let Some(decoded) =
                                Self::parse_list_string_argument(&value, "id", diagnostics)
                            {
                                if decoded.trim().is_empty() {
                                    diagnostics.push(Diagnostic::invalid_list_argument(
                                        "id",
                                        "a non-empty list identifier string",
                                        value.origin(),
                                    ));
                                } else {
                                    id = Some((decoded, value.origin()));
                                }
                            }
                        }
                        "continue_from" => {
                            if continue_from_seen {
                                diagnostics
                                    .push(Diagnostic::duplicate_list_argument(name, name_span));
                                continue;
                            }
                            continue_from_seen = true;
                            if depth > 0 {
                                diagnostics.push(Diagnostic::invalid_list_argument(
                                    "continue_from",
                                    "only supported on top-level lists",
                                    name_span,
                                ));
                                continue;
                            }
                            if let Some(decoded) = Self::parse_list_string_argument(
                                &value,
                                "continue_from",
                                diagnostics,
                            ) {
                                if decoded.trim().is_empty() {
                                    diagnostics.push(Diagnostic::invalid_list_argument(
                                        "continue_from",
                                        "a non-empty list identifier string",
                                        value.origin(),
                                    ));
                                } else {
                                    continue_from = Some((decoded, value.origin()));
                                }
                            }
                        }
                        unsupported => diagnostics.push(Diagnostic::unsupported_list_argument(
                            unsupported,
                            name_span,
                        )),
                    }
                }
            }
        }

        let fallback_nesting = ListNesting {
            depth,
            active_numbering: parent_nesting.and_then(|parent| parent.active_numbering),
            parent_is_unordered: parent_nesting.is_some_and(|parent| parent.parent_is_unordered),
        };

        if continue_from_seen {
            if kind.is_some() || numbering_seen || format_seen || text_seen || start_seen {
                diagnostics.push(Diagnostic::invalid_list_argument(
                    "continue_from",
                    "not combined with `kind`, `numbering`, `format`, `text`, or `start`",
                    continue_from.as_ref().map_or(origin, |(_, span)| *span),
                ));
            }
            let config = continue_from.map(|(target, target_origin)| ListConfig::ContinueFrom {
                target,
                target_origin,
            });
            return (
                config,
                id,
                ListNesting {
                    depth,
                    active_numbering: None,
                    parent_is_unordered: false,
                },
            );
        }

        if numbering_seen {
            if kind.is_some() || format_seen || text_seen {
                diagnostics.push(Diagnostic::invalid_list_argument(
                    "numbering",
                    "not combined with `kind`, `format`, or `text`",
                    numbering_ref.map_or(origin, |(_, span)| span),
                ));
            }
            let Some((def_id, _)) = numbering_ref else {
                return (None, id, fallback_nesting);
            };
            let Some(definition) = content_controls.numbering_definition(def_id) else {
                return (None, id, fallback_nesting);
            };
            if depth >= definition.levels().len() {
                diagnostics.push(Diagnostic::list_depth_exceeded(
                    depth + 1,
                    definition.levels().len(),
                    origin,
                ));
                return (
                    None,
                    id,
                    ListNesting {
                        depth,
                        active_numbering: Some(def_id),
                        parent_is_unordered: false,
                    },
                );
            }
            let level_unordered = definition.levels()[depth].format().is_unordered();
            if level_unordered && let Some((_, start_span, start_raw)) = &start {
                diagnostics.push(Diagnostic::invalid_unordered_list_start(
                    start_raw,
                    *start_span,
                ));
            }
            return (
                Some(ListConfig::Named {
                    definition: def_id,
                    start: start.map(|(value, _, _)| value),
                }),
                id,
                ListNesting {
                    depth,
                    active_numbering: Some(def_id),
                    parent_is_unordered: level_unordered,
                },
            );
        }

        if kind.is_some() || format_seen || text_seen {
            if depth >= numbering::MAX_LIST_DEPTH {
                diagnostics.push(Diagnostic::list_depth_exceeded(
                    depth + 1,
                    numbering::MAX_LIST_DEPTH,
                    origin,
                ));
            }
            if text_seen && kind.is_none() && !format_seen {
                diagnostics.push(Diagnostic::invalid_list_argument(
                    "text",
                    "accompanied by `kind` or `format`",
                    text.as_ref().map_or(origin, |(_, span)| *span),
                ));
                return (None, id, fallback_nesting);
            }
            if let (Some((resolved_kind, _)), Some((resolved_format, format_span))) = (kind, format)
            {
                if resolved_kind == ListKind::Ordered && resolved_format.is_unordered() {
                    diagnostics.push(Diagnostic::invalid_list_argument(
                        "format",
                        "an ordered numbering format when `kind` is `.ordered`",
                        format_span,
                    ));
                } else if resolved_kind == ListKind::Unordered && !resolved_format.is_unordered() {
                    diagnostics.push(Diagnostic::invalid_list_argument(
                        "format",
                        "`.bullet` or `.none` when `kind` is `.unordered`",
                        format_span,
                    ));
                }
            }
            let resolved_kind = match (kind, format) {
                (Some((resolved_kind, _)), _) => resolved_kind,
                (None, Some((resolved_format, _))) => {
                    if resolved_format.is_unordered() {
                        ListKind::Unordered
                    } else {
                        ListKind::Ordered
                    }
                }
                (None, None) => return (None, id, fallback_nesting),
            };
            if resolved_kind == ListKind::Unordered
                && let Some((_, start_span, start_raw)) = &start
            {
                diagnostics.push(Diagnostic::invalid_unordered_list_start(
                    start_raw,
                    *start_span,
                ));
            }
            return (
                Some(ListConfig::Builtin {
                    kind: resolved_kind,
                    format: format.map(|(value, _)| value),
                    text: text.map(|(value, _)| value),
                    start: start.map_or(ListStart::ONE, |(value, _, _)| value),
                }),
                id,
                ListNesting {
                    depth,
                    active_numbering: None,
                    parent_is_unordered: resolved_kind == ListKind::Unordered,
                },
            );
        }

        // No kind, numbering, format, text, or continue_from: inherit parent list when nested.
        let Some(parent) = parent_nesting else {
            diagnostics.push(Diagnostic::invalid_list_argument(
                "list",
                "a list kind, `format`, `numbering`, or `continue_from` on a top-level list",
                origin,
            ));
            return (None, id, fallback_nesting);
        };
        if let Some(def_id) = parent.active_numbering {
            let Some(definition) = content_controls.numbering_definition(def_id) else {
                return (None, id, fallback_nesting);
            };
            if depth >= definition.levels().len() {
                diagnostics.push(Diagnostic::list_depth_exceeded(
                    depth + 1,
                    definition.levels().len(),
                    origin,
                ));
                return (
                    None,
                    id,
                    ListNesting {
                        depth,
                        active_numbering: Some(def_id),
                        parent_is_unordered: false,
                    },
                );
            }
            let level_unordered = definition.levels()[depth].format().is_unordered();
            if level_unordered && let Some((_, start_span, start_raw)) = &start {
                diagnostics.push(Diagnostic::invalid_unordered_list_start(
                    start_raw,
                    *start_span,
                ));
            }
            return (
                Some(ListConfig::Inherit {
                    start: start.map(|(value, _, _)| value),
                }),
                id,
                ListNesting {
                    depth,
                    active_numbering: Some(def_id),
                    parent_is_unordered: level_unordered,
                },
            );
        }
        if depth >= numbering::MAX_LIST_DEPTH {
            diagnostics.push(Diagnostic::list_depth_exceeded(
                depth + 1,
                numbering::MAX_LIST_DEPTH,
                origin,
            ));
        }
        if parent.parent_is_unordered
            && let Some((_, start_span, start_raw)) = &start
        {
            diagnostics.push(Diagnostic::invalid_unordered_list_start(
                start_raw,
                *start_span,
            ));
        }
        (
            Some(ListConfig::Inherit {
                start: start.map(|(value, _, _)| value),
            }),
            id,
            ListNesting {
                depth,
                active_numbering: None,
                parent_is_unordered: parent.parent_is_unordered,
            },
        )
    }

    fn parse_list_kind_expression(
        value: &syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<ListKind> {
        let parsed = value.dot_variant().and_then(|token| match token.text() {
            "unordered" => Some(ListKind::Unordered),
            "ordered" => Some(ListKind::Ordered),
            _ => None,
        });
        if parsed.is_none() {
            let found = if let Some(variant) = value.dot_variant() {
                format!(".{}", variant.text())
            } else {
                value.scalar_token().map_or_else(
                    || "<non-scalar>".to_owned(),
                    |token| token.text().to_owned(),
                )
            };
            diagnostics.push(Diagnostic::invalid_list_kind(&found, value.origin()));
        }
        parsed
    }

    fn parse_list_start_expression(
        value: &syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<(ListStart, String)> {
        let token = (!value.is_negative())
            .then(|| value.scalar_token())
            .flatten();
        let parsed = token
            .as_ref()
            .filter(|token| token.kind() == syntax::SyntaxKind::IntegerLiteral)
            .and_then(|token| token.text().parse::<u32>().ok())
            .and_then(ListStart::new);
        match (parsed, token) {
            (Some(parsed), Some(token)) => Some((parsed, token.text().to_owned())),
            _ => {
                let found = if value.is_negative() {
                    format!(
                        "-{}",
                        value
                            .scalar_token()
                            .map_or("<invalid>".to_owned(), |t| t.text().to_owned())
                    )
                } else {
                    value
                        .scalar_token()
                        .map_or_else(|| "<non-scalar>".to_owned(), |t| t.text().to_owned())
                };
                diagnostics.push(Diagnostic::invalid_list_start(&found, value.origin()));
                None
            }
        }
    }

    fn parse_list_string_argument(
        value: &syntax::Expression,
        name: &str,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<String> {
        let origin = value.origin();
        let Some(token) = (!value.is_negative())
            .then(|| value.scalar_token())
            .flatten()
            .filter(|token| token.kind() == syntax::SyntaxKind::StringLiteral)
        else {
            diagnostics.push(Diagnostic::invalid_list_argument(
                name,
                "a string literal",
                origin,
            ));
            return None;
        };
        let token_origin = SourceSpan::from_range(token.text_range());
        match Self::decode_string_literal(token.text(), token_origin) {
            Ok((text, _)) => Some(text),
            Err(error) => {
                diagnostics.push(error);
                None
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn lower_list_entries(
        entries: impl IntoIterator<Item = syntax::ListEntry>,
        style_names: StyleNames<'_>,
        content_controls: &mut ContentControlContext<'_>,
        notes: &mut NoteCatalog,
        bookmarks: &mut BookmarkCatalog,
        comments: &mut CommentCatalog,
        revisions: &mut RevisionCatalog,
        story: ContentStory,
        lowered: &mut Vec<ListEntry>,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        for entry in entries {
            match entry {
                syntax::ListEntry::Item(item) => {
                    if let Some(item) = Self::lower_list_item(
                        item,
                        style_names,
                        content_controls,
                        notes,
                        bookmarks,
                        comments,
                        revisions,
                        story,
                        diagnostics,
                    ) {
                        lowered.push(ListEntry::Item(item));
                    }
                }
                syntax::ListEntry::SubList(sublist) => {
                    match Self::lower_list(
                        sublist,
                        style_names,
                        content_controls,
                        notes,
                        bookmarks,
                        comments,
                        revisions,
                        story,
                    ) {
                        Ok(sublist) => lowered.push(ListEntry::SubList(sublist)),
                        Err(mut errors) => diagnostics.append(&mut errors),
                    }
                }
                syntax::ListEntry::If(block) => {
                    let expanded = content_controls
                        .expanded_list_entries(block.origin())
                        .expect("front-end records every validated if expansion in list");
                    for expanded_entry in expanded {
                        let (entry, instance) = expanded_entry.into_parts();
                        let previous = content_controls.replace_instance(instance);
                        Self::lower_list_entries(
                            [entry],
                            style_names.with_instance(instance),
                            content_controls,
                            notes,
                            bookmarks,
                            comments,
                            revisions,
                            story,
                            lowered,
                            diagnostics,
                        );
                        content_controls.replace_instance(previous);
                    }
                }
                syntax::ListEntry::For(block) => {
                    let expanded = content_controls
                        .expanded_list_entries(block.origin())
                        .expect("front-end records every validated for expansion in list");
                    for expanded_entry in expanded {
                        let (entry, instance) = expanded_entry.into_parts();
                        let previous = content_controls.replace_instance(instance);
                        Self::lower_list_entries(
                            [entry],
                            style_names.with_instance(instance),
                            content_controls,
                            notes,
                            bookmarks,
                            comments,
                            revisions,
                            story,
                            lowered,
                            diagnostics,
                        );
                        content_controls.replace_instance(previous);
                    }
                }
                syntax::ListEntry::Match(block) => {
                    let expanded = content_controls
                        .expanded_list_entries(block.origin())
                        .expect("front-end records every validated match expansion in list");
                    for expanded_entry in expanded {
                        let (entry, instance) = expanded_entry.into_parts();
                        let previous = content_controls.replace_instance(instance);
                        Self::lower_list_entries(
                            [entry],
                            style_names.with_instance(instance),
                            content_controls,
                            notes,
                            bookmarks,
                            comments,
                            revisions,
                            story,
                            lowered,
                            diagnostics,
                        );
                        content_controls.replace_instance(previous);
                    }
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn lower_list_item(
        item: syntax::ListItem,
        style_names: StyleNames<'_>,
        content_controls: &mut ContentControlContext<'_>,
        notes: &mut NoteCatalog,
        bookmarks: &mut BookmarkCatalog,
        comments: &mut CommentCatalog,
        revisions: &mut RevisionCatalog,
        story: ContentStory,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<ListItem> {
        let origin = item.origin();
        if item.is_block_body() {
            let source_blocks = item.blocks().collect::<Vec<_>>();
            if source_blocks.is_empty() {
                diagnostics.push(Diagnostic::invalid_list_argument(
                    "item",
                    "at least one block inside `@item { ... }`",
                    origin,
                ));
                return None;
            }
            let previous_prose = content_controls.replace_prose_style(None);
            let blocks = Self::lower_blocks(
                source_blocks,
                style_names,
                content_controls,
                InlineCatalogs::new(notes, bookmarks, comments, revisions),
                story,
                diagnostics,
            );
            content_controls.replace_prose_style(previous_prose);
            Some(ListItem::blocks(blocks, origin))
        } else {
            let content = match item.content() {
                Some(content) => match Self::lower_inline_sequence(
                    content,
                    style_names,
                    content_controls,
                    notes,
                    bookmarks,
                    comments,
                    revisions,
                    story,
                ) {
                    Ok(content) => content,
                    Err(mut inline_diagnostics) => {
                        diagnostics.append(&mut inline_diagnostics);
                        return None;
                    }
                },
                None => InlineSequence::new(),
            };
            Some(ListItem::inline(content, origin))
        }
    }
    pub(super) fn lower_toc(
        toc: syntax::Toc,
        caption_settings: &CaptionSettings,
    ) -> Result<TableOfContentsIntent, Vec<Diagnostic>> {
        if let Some(directive) = toc.directive_name() {
            let name = directive.text();
            if matches!(name, "tof" | "tot" | "list_of") {
                return Self::lower_list_of_captions(toc, name, caption_settings);
            }
        }
        const CONSTRUCTOR: &str = "word.toc";

        let origin = toc.origin();
        let mut levels = None;
        let mut include_page_numbers = None;
        let mut hyperlinks = None;
        let mut levels_seen = false;
        let mut include_page_numbers_seen = false;
        let mut hyperlinks_seen = false;
        let mut diagnostics = Vec::new();

        for argument in toc.arguments() {
            let argument_origin = argument.origin();
            let Some(name_token) = argument.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed field argument has no name",
                    argument_origin,
                ));
                continue;
            };
            let name = name_token.text();
            let Some(value) = argument.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed field argument has no value",
                    argument_origin,
                ));
                continue;
            };
            match name {
                "levels" => {
                    if levels_seen {
                        diagnostics.push(Diagnostic::duplicate_field_argument(
                            CONSTRUCTOR,
                            name,
                            argument_origin,
                        ));
                        continue;
                    }
                    levels_seen = true;
                    match Self::lower_toc_levels(value) {
                        Ok(value) => levels = Some(value),
                        Err(diagnostic) => diagnostics.push(diagnostic),
                    }
                }
                "include_page_numbers" => {
                    if include_page_numbers_seen {
                        diagnostics.push(Diagnostic::duplicate_field_argument(
                            CONSTRUCTOR,
                            name,
                            argument_origin,
                        ));
                        continue;
                    }
                    include_page_numbers_seen = true;
                    match Self::lower_field_boolean(CONSTRUCTOR, name, value) {
                        Ok(value) => include_page_numbers = Some(value),
                        Err(diagnostic) => diagnostics.push(diagnostic),
                    }
                }
                "hyperlinks" => {
                    if hyperlinks_seen {
                        diagnostics.push(Diagnostic::duplicate_field_argument(
                            CONSTRUCTOR,
                            name,
                            argument_origin,
                        ));
                        continue;
                    }
                    hyperlinks_seen = true;
                    match Self::lower_field_boolean(CONSTRUCTOR, name, value) {
                        Ok(value) => hyperlinks = Some(value),
                        Err(diagnostic) => diagnostics.push(diagnostic),
                    }
                }
                _ => diagnostics.push(Diagnostic::unsupported_field_argument(
                    CONSTRUCTOR,
                    name,
                    argument_origin,
                )),
            }
        }

        if !levels_seen {
            diagnostics.push(Diagnostic::missing_field_argument(
                CONSTRUCTOR,
                "levels",
                origin,
            ));
        }
        if !include_page_numbers_seen {
            diagnostics.push(Diagnostic::missing_field_argument(
                CONSTRUCTOR,
                "include_page_numbers",
                origin,
            ));
        }
        if !hyperlinks_seen {
            diagnostics.push(Diagnostic::missing_field_argument(
                CONSTRUCTOR,
                "hyperlinks",
                origin,
            ));
        }

        if diagnostics.is_empty() {
            Ok(TableOfContentsIntent::new(
                TocTarget::Outline(levels.expect("validated field has levels")),
                include_page_numbers.expect("validated field has page-number option"),
                hyperlinks.expect("validated field has hyperlink option"),
                origin,
            ))
        } else {
            Err(diagnostics)
        }
    }
    pub(super) fn lower_toc_levels(
        expression: syntax::Expression,
    ) -> Result<TocLevelRange, Diagnostic> {
        const EXPECTED: &str = "an inclusive heading range from `1..=1` through `1..=9`";
        let origin = expression.origin();
        let Some(range) = expression.integer_range() else {
            return Err(Diagnostic::invalid_field_argument(
                "word.toc", "levels", EXPECTED, origin,
            ));
        };
        let Some((start, end)) = range.bounds() else {
            return Err(Diagnostic::internal_invariant(
                "parsed field range has no bounds",
                range.origin(),
            ));
        };
        let levels = start
            .text()
            .parse::<u8>()
            .ok()
            .zip(end.text().parse::<u8>().ok())
            .and_then(|(start, end)| TocLevelRange::new(start, end));
        levels.ok_or_else(|| {
            Diagnostic::invalid_field_argument("word.toc", "levels", EXPECTED, origin)
        })
    }
    pub(super) fn lower_field_boolean(
        constructor: &str,
        name: &str,
        expression: syntax::Expression,
    ) -> Result<bool, Diagnostic> {
        let origin = expression.origin();
        if expression.is_negative() {
            return Err(Diagnostic::invalid_field_argument(
                constructor,
                name,
                "`true` or `false`",
                origin,
            ));
        }
        match expression.scalar_token().as_ref().map(|token| token.text()) {
            Some("true") => Ok(true),
            Some("false") => Ok(false),
            _ => Err(Diagnostic::invalid_field_argument(
                constructor,
                name,
                "`true` or `false`",
                origin,
            )),
        }
    }
}
