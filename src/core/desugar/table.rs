use std::num::NonZeroUsize;

use super::*;

impl SurfaceDesugar<'_> {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn lower_table(
        table: syntax::Table,
        style_names: StyleNames<'_>,
        content_controls: &mut ContentControlContext<'_>,
        notes: &mut NoteCatalog,
        bookmarks: &mut BookmarkCatalog,
        comments: &mut CommentCatalog,
        revisions: &mut RevisionCatalog,
        story: ContentStory,
    ) -> Result<Table, Vec<Diagnostic>> {
        let origin = table.origin();
        let mut style = None;
        let mut layout = None;
        let mut width = None;
        let mut columns = None;
        let mut alignment = None;
        let mut indent = None;
        let mut direction = None;
        let mut cell_spacing = None;
        let mut cell_margins = None;
        let mut borders = None;
        let mut shading = None;
        let mut diagnostics = Vec::new();

        for argument in table.arguments() {
            let argument_origin = argument.origin();
            let Some(name_token) = argument.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed table argument has no name",
                    argument_origin,
                ));
                continue;
            };
            let name = name_token.text();
            let Some(value) = argument.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed table argument has no value",
                    argument_origin,
                ));
                continue;
            };
            let slot = match name {
                "style" => &mut style,
                "layout" => &mut layout,
                "width" => &mut width,
                "columns" => &mut columns,
                "alignment" => &mut alignment,
                "indent" => &mut indent,
                "direction" => &mut direction,
                "cell_spacing" => &mut cell_spacing,
                "cell_margins" => &mut cell_margins,
                "borders" => &mut borders,
                "shading" => &mut shading,
                unsupported => {
                    diagnostics.push(Diagnostic::unsupported_table_argument(
                        unsupported,
                        SourceSpan::from_range(name_token.text_range()),
                    ));
                    continue;
                }
            };
            if slot.is_some() {
                diagnostics.push(Diagnostic::duplicate_table_argument(
                    name,
                    SourceSpan::from_range(name_token.text_range()),
                ));
            } else {
                *slot = Some(value);
            }
        }

        let table_style = style.and_then(|value| {
            let value_origin = value.origin();
            let Some(reference) = Self::qualified_name(&value) else {
                diagnostics.push(Diagnostic::invalid_table_argument(
                    "style",
                    "a declared table style reference `styles.<name>` or `<alias>.styles.<name>`",
                    value_origin,
                ));
                return None;
            };
            match style_names.resolve_table_style(&reference, value_origin, &mut diagnostics) {
                Ok(definition) => definition,
                Err(()) => {
                    diagnostics.push(Diagnostic::invalid_table_argument(
                        "style",
                        "a declared table style reference `styles.<name>` or `<alias>.styles.<name>`",
                        value_origin,
                    ));
                    None
                }
            }
        });

        let parsed_layout = match layout {
            Some(value) => match Self::lower_table_layout(value) {
                Ok(layout) => Some(layout),
                Err(error) => {
                    diagnostics.push(error);
                    None
                }
            },
            None => None,
        }
        .or_else(|| table_style.and_then(TableStyleDefinition::layout));
        let parsed_width = match width {
            Some(value) => match Self::lower_table_width(value, "width") {
                Ok(width) => Some(width),
                Err(error) => {
                    diagnostics.push(error);
                    None
                }
            },
            None => None,
        }
        .or_else(|| table_style.and_then(TableStyleDefinition::width));
        let parsed_columns = match columns {
            Some(value) => match Self::lower_table_columns(value) {
                Ok(columns) => Some(columns),
                Err(mut errors) => {
                    diagnostics.append(&mut errors);
                    None
                }
            },
            None => {
                diagnostics.push(Diagnostic::missing_table_argument("columns", origin));
                None
            }
        };
        let parsed_alignment = alignment
            .and_then(|value| Self::lower_table_alignment(value, &mut diagnostics))
            .or_else(|| table_style.and_then(TableStyleDefinition::alignment));
        let parsed_indent = indent
            .and_then(|value| {
                Self::lower_nonnegative_absolute_length(
                    value,
                    "indent",
                    DiagnosticReporter::Table,
                    &mut diagnostics,
                )
            })
            .or_else(|| table_style.and_then(TableStyleDefinition::indent));
        let parsed_direction = direction
            .and_then(|value| Self::lower_table_direction(value, &mut diagnostics))
            .or_else(|| table_style.and_then(TableStyleDefinition::direction));
        let parsed_cell_spacing = cell_spacing
            .and_then(|value| {
                Self::lower_nonnegative_absolute_length(
                    value,
                    "cell_spacing",
                    DiagnosticReporter::Table,
                    &mut diagnostics,
                )
            })
            .or_else(|| table_style.and_then(TableStyleDefinition::cell_spacing));
        let explicit_cell_margins = cell_margins.and_then(|value| {
            Self::lower_table_cell_margins(value, "cell_margins", &mut diagnostics)
        });
        let parsed_cell_margins = match (
            explicit_cell_margins,
            table_style.and_then(TableStyleDefinition::cell_margins),
        ) {
            (Some(explicit), Some(fallback)) => Some(explicit.merge_over(fallback)),
            (Some(margins), None) | (None, Some(margins)) => Some(margins),
            (None, None) => None,
        };
        let explicit_borders = borders
            .map(|value| Self::lower_table_borders(value, "borders", &mut diagnostics))
            .unwrap_or_default();
        let parsed_borders = match table_style {
            Some(style) => explicit_borders.merge_over(style.borders()),
            None => explicit_borders,
        };
        let parsed_shading = shading
            .and_then(|value| {
                Self::lower_paragraph_shading(value, DiagnosticReporter::Table, &mut diagnostics)
            })
            .or_else(|| table_style.and_then(TableStyleDefinition::shading));
        let parsed_format = TableFormat::new(
            parsed_alignment,
            parsed_indent,
            parsed_direction,
            parsed_cell_spacing,
            parsed_cell_margins,
            parsed_borders,
            parsed_shading,
        );
        let (parsed_header, parsed_rows) = Self::lower_table_body(
            table.items(),
            table_style,
            style_names,
            content_controls,
            notes,
            bookmarks,
            comments,
            revisions,
            story,
            &mut diagnostics,
        );

        if matches!(parsed_layout, Some(TableLayout::Fixed))
            && parsed_columns.as_ref().is_some_and(|columns| {
                columns
                    .iter()
                    .any(|column| matches!(column, TableWidth::Auto))
            })
        {
            diagnostics.push(Diagnostic::invalid_table_width_combination(
                "`layout: .fixed` cannot contain `.auto` columns",
                origin,
            ));
        }

        match (parsed_columns, parsed_rows, diagnostics.is_empty()) {
            (Some(columns), Some(rows), true) => Ok(Table::new(
                parsed_layout,
                parsed_width,
                columns,
                parsed_format,
                parsed_header,
                rows,
                origin,
            )),
            _ => Err(diagnostics),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn lower_table_body(
        items: impl IntoIterator<Item = syntax::TableItem>,
        table_style: Option<&TableStyleDefinition>,
        style_names: StyleNames<'_>,
        content_controls: &mut ContentControlContext<'_>,
        notes: &mut NoteCatalog,
        bookmarks: &mut BookmarkCatalog,
        comments: &mut CommentCatalog,
        revisions: &mut RevisionCatalog,
        story: ContentStory,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> (Option<TableRow>, Option<Vec<TableRow>>) {
        let mut header = None;
        let mut rows = Vec::new();
        Self::lower_table_items_into(
            items,
            table_style,
            &mut header,
            &mut rows,
            style_names,
            content_controls,
            notes,
            bookmarks,
            comments,
            revisions,
            story,
            diagnostics,
        );
        (header, Some(rows))
    }

    #[allow(clippy::too_many_arguments)]
    fn lower_table_items_into(
        items: impl IntoIterator<Item = syntax::TableItem>,
        table_style: Option<&TableStyleDefinition>,
        header: &mut Option<TableRow>,
        rows: &mut Vec<TableRow>,
        style_names: StyleNames<'_>,
        content_controls: &mut ContentControlContext<'_>,
        notes: &mut NoteCatalog,
        bookmarks: &mut BookmarkCatalog,
        comments: &mut CommentCatalog,
        revisions: &mut RevisionCatalog,
        story: ContentStory,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        for item in items {
            match item {
                syntax::TableItem::Header(row) => {
                    let origin = row.origin();
                    if header.is_some() || !rows.is_empty() {
                        diagnostics.push(Diagnostic::invalid_table_argument(
                            "thead",
                            "exactly once and before every emitted `@row`",
                            origin,
                        ));
                        continue;
                    }
                    match Self::lower_table_row_body(
                        row.arguments(),
                        row.items(),
                        origin,
                        "thead",
                        table_style.map(TableStyleDefinition::header),
                        None,
                        style_names,
                        content_controls,
                        notes,
                        bookmarks,
                        comments,
                        revisions,
                        story,
                    ) {
                        Ok(row) => *header = Some(row),
                        Err(mut errors) => diagnostics.append(&mut errors),
                    }
                }
                syntax::TableItem::Row(row) => {
                    let origin = row.origin();
                    let zebra_shading = table_style
                        .and_then(TableStyleDefinition::zebra)
                        .and_then(|zebra| zebra.shading_for_row(rows.len()));
                    match Self::lower_table_row_body(
                        row.arguments(),
                        row.items(),
                        origin,
                        "row",
                        table_style.map(TableStyleDefinition::row),
                        zebra_shading,
                        style_names,
                        content_controls,
                        notes,
                        bookmarks,
                        comments,
                        revisions,
                        story,
                    ) {
                        Ok(row) => rows.push(row),
                        Err(mut errors) => diagnostics.append(&mut errors),
                    }
                }
                syntax::TableItem::If(block) => {
                    let expanded = content_controls
                        .expanded_table_items(block.origin())
                        .expect("front-end records every validated table if expansion");
                    for expanded_item in expanded {
                        let (expanded_item, instance) = expanded_item.into_parts();
                        let previous = content_controls.replace_instance(instance);
                        Self::lower_table_items_into(
                            [expanded_item],
                            table_style,
                            header,
                            rows,
                            style_names.with_instance(instance),
                            content_controls,
                            notes,
                            bookmarks,
                            comments,
                            revisions,
                            story,
                            diagnostics,
                        );
                        content_controls.replace_instance(previous);
                    }
                }
                syntax::TableItem::For(block) => {
                    let expanded = content_controls
                        .expanded_table_items(block.origin())
                        .expect("front-end records every validated table for expansion");
                    for expanded_item in expanded {
                        let (expanded_item, instance) = expanded_item.into_parts();
                        let previous = content_controls.replace_instance(instance);
                        Self::lower_table_items_into(
                            [expanded_item],
                            table_style,
                            header,
                            rows,
                            style_names.with_instance(instance),
                            content_controls,
                            notes,
                            bookmarks,
                            comments,
                            revisions,
                            story,
                            diagnostics,
                        );
                        content_controls.replace_instance(previous);
                    }
                }
                syntax::TableItem::Match(block) => {
                    let expanded = content_controls
                        .expanded_table_items(block.origin())
                        .expect("front-end records every validated table match expansion");
                    for expanded_item in expanded {
                        let (expanded_item, instance) = expanded_item.into_parts();
                        let previous = content_controls.replace_instance(instance);
                        Self::lower_table_items_into(
                            [expanded_item],
                            table_style,
                            header,
                            rows,
                            style_names.with_instance(instance),
                            content_controls,
                            notes,
                            bookmarks,
                            comments,
                            revisions,
                            story,
                            diagnostics,
                        );
                        content_controls.replace_instance(previous);
                    }
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn lower_table_row_body(
        arguments: impl IntoIterator<Item = syntax::NamedArgument>,
        items: impl IntoIterator<Item = syntax::TableRowItem>,
        origin: SourceSpan,
        row_kind: &str,
        section_style: Option<&TableSectionStyle>,
        zebra_shading: Option<ParagraphShading>,
        style_names: StyleNames<'_>,
        content_controls: &mut ContentControlContext<'_>,
        notes: &mut NoteCatalog,
        bookmarks: &mut BookmarkCatalog,
        comments: &mut CommentCatalog,
        revisions: &mut RevisionCatalog,
        story: ContentStory,
    ) -> Result<TableRow, Vec<Diagnostic>> {
        let mut control = None;
        let mut height = None;
        let mut allow_split = None;
        let mut seen = IndexMap::<String, ()>::new();
        let mut diagnostics = Vec::new();
        for argument in arguments {
            let argument_origin = argument.origin();
            let Some(name) = argument.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed table-row argument has no name",
                    argument_origin,
                ));
                continue;
            };
            let Some(value) = argument.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed table-row argument has no value",
                    argument_origin,
                ));
                continue;
            };
            let name_text = name.text();
            let qualified = format!("{row_kind}.{name_text}");
            if seen.insert(name_text.to_owned(), ()).is_some() {
                diagnostics.push(Diagnostic::duplicate_table_cell_field(
                    &qualified,
                    argument_origin,
                ));
                continue;
            }
            match name_text {
                "sdt" => {
                    control =
                        Self::lower_table_row_control(value, content_controls, &mut diagnostics);
                }
                "height" => {
                    height = Self::lower_table_row_height(value, &qualified, &mut diagnostics);
                }
                "allow_split" => {
                    allow_split = Self::lower_paragraph_boolean(
                        value,
                        &qualified,
                        DiagnosticReporter::Table,
                        &mut diagnostics,
                    );
                }
                _ => diagnostics.push(Diagnostic::invalid_table_argument(
                    &qualified,
                    "`sdt`, `height`, or `allow_split`",
                    argument_origin,
                )),
            }
        }
        let effective_height = height.or_else(|| section_style.and_then(TableSectionStyle::height));
        let effective_allow_split =
            allow_split.or_else(|| section_style.and_then(TableSectionStyle::allow_split));
        let mut cells = Vec::new();
        Self::lower_table_row_items_into(
            items,
            &mut cells,
            row_kind,
            section_style,
            zebra_shading,
            style_names,
            content_controls,
            notes,
            bookmarks,
            comments,
            revisions,
            story,
            &mut diagnostics,
        );
        if diagnostics.is_empty() {
            Ok(TableRow::new(
                cells,
                TableRowFormat::new(effective_height, effective_allow_split),
                control,
                origin,
            ))
        } else {
            Err(diagnostics)
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn lower_table_row_items_into(
        items: impl IntoIterator<Item = syntax::TableRowItem>,
        cells: &mut Vec<TableCell>,
        row_kind: &str,
        section_style: Option<&TableSectionStyle>,
        zebra_shading: Option<ParagraphShading>,
        style_names: StyleNames<'_>,
        content_controls: &mut ContentControlContext<'_>,
        notes: &mut NoteCatalog,
        bookmarks: &mut BookmarkCatalog,
        comments: &mut CommentCatalog,
        revisions: &mut RevisionCatalog,
        story: ContentStory,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        for item in items {
            match item {
                syntax::TableRowItem::Cell(cell) => match Self::lower_table_cell_body(
                    cell,
                    row_kind,
                    section_style,
                    zebra_shading,
                    style_names,
                    content_controls,
                    notes,
                    bookmarks,
                    comments,
                    revisions,
                    story,
                ) {
                    Ok(cell) => cells.push(cell),
                    Err(mut errors) => diagnostics.append(&mut errors),
                },
                syntax::TableRowItem::If(block) => {
                    let expanded = content_controls
                        .expanded_table_row_items(block.origin())
                        .expect("front-end records every validated table-row if expansion");
                    for expanded_item in expanded {
                        let (expanded_item, instance) = expanded_item.into_parts();
                        let previous = content_controls.replace_instance(instance);
                        Self::lower_table_row_items_into(
                            [expanded_item],
                            cells,
                            row_kind,
                            section_style,
                            zebra_shading,
                            style_names.with_instance(instance),
                            content_controls,
                            notes,
                            bookmarks,
                            comments,
                            revisions,
                            story,
                            diagnostics,
                        );
                        content_controls.replace_instance(previous);
                    }
                }
                syntax::TableRowItem::For(block) => {
                    let expanded = content_controls
                        .expanded_table_row_items(block.origin())
                        .expect("front-end records every validated table-row for expansion");
                    for expanded_item in expanded {
                        let (expanded_item, instance) = expanded_item.into_parts();
                        let previous = content_controls.replace_instance(instance);
                        Self::lower_table_row_items_into(
                            [expanded_item],
                            cells,
                            row_kind,
                            section_style,
                            zebra_shading,
                            style_names.with_instance(instance),
                            content_controls,
                            notes,
                            bookmarks,
                            comments,
                            revisions,
                            story,
                            diagnostics,
                        );
                        content_controls.replace_instance(previous);
                    }
                }
                syntax::TableRowItem::Match(block) => {
                    let expanded = content_controls
                        .expanded_table_row_items(block.origin())
                        .expect("front-end records every validated table-row match expansion");
                    for expanded_item in expanded {
                        let (expanded_item, instance) = expanded_item.into_parts();
                        let previous = content_controls.replace_instance(instance);
                        Self::lower_table_row_items_into(
                            [expanded_item],
                            cells,
                            row_kind,
                            section_style,
                            zebra_shading,
                            style_names.with_instance(instance),
                            content_controls,
                            notes,
                            bookmarks,
                            comments,
                            revisions,
                            story,
                            diagnostics,
                        );
                        content_controls.replace_instance(previous);
                    }
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn lower_table_cell_body(
        cell: syntax::TableCell,
        row_kind: &str,
        section_style: Option<&TableSectionStyle>,
        zebra_shading: Option<ParagraphShading>,
        style_names: StyleNames<'_>,
        content_controls: &mut ContentControlContext<'_>,
        notes: &mut NoteCatalog,
        bookmarks: &mut BookmarkCatalog,
        comments: &mut CommentCatalog,
        revisions: &mut RevisionCatalog,
        story: ContentStory,
    ) -> Result<TableCell, Vec<Diagnostic>> {
        let origin = cell.origin();
        let mut row_span = NonZeroUsize::MIN;
        let mut column_span = NonZeroUsize::MIN;
        let mut control = None;
        let mut margins = None;
        let mut borders = TableCellBorders::default();
        let mut shading = None;
        let mut vertical_alignment = None;
        let mut text_direction = None;
        let mut wrap = None;
        let mut fit_text = None;
        let mut seen = IndexMap::<String, ()>::new();
        let mut diagnostics = Vec::new();
        for argument in cell.arguments() {
            let argument_origin = argument.origin();
            let Some(name_token) = argument.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed table-cell argument has no name",
                    argument_origin,
                ));
                continue;
            };
            let name = name_token.text();
            if seen.insert(name.to_owned(), ()).is_some() {
                diagnostics.push(Diagnostic::duplicate_table_cell_field(
                    &format!("{row_kind}.{name}"),
                    argument_origin,
                ));
                continue;
            }
            let Some(value) = argument.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed table-cell argument has no value",
                    argument_origin,
                ));
                continue;
            };
            let qualified = format!("{row_kind}.{name}");
            match name {
                "row_span" => match Self::lower_table_span(value, &qualified) {
                    Ok(value) => row_span = value,
                    Err(error) => diagnostics.push(error),
                },
                "column_span" => match Self::lower_table_span(value, &qualified) {
                    Ok(value) => column_span = value,
                    Err(error) => diagnostics.push(error),
                },
                "sdt" => {
                    let Some(record) = value.record() else {
                        diagnostics.push(Diagnostic::invalid_table_argument(
                            &qualified,
                            "a `{ kind: .<kind>, ... }` property record",
                            value.origin(),
                        ));
                        continue;
                    };
                    control = Self::lower_content_control_properties(
                        None,
                        record.arguments(),
                        content_controls,
                        value.origin(),
                        &mut diagnostics,
                    );
                    if let Some(properties) = &control {
                        Self::reject_repeating_kind_in_scope(
                            properties,
                            "a table cell",
                            value.origin(),
                            &mut diagnostics,
                        );
                    }
                }
                "margins" => {
                    margins = Self::lower_table_cell_margins(value, &qualified, &mut diagnostics);
                }
                "borders" => {
                    borders = Self::lower_table_cell_borders(value, &qualified, &mut diagnostics);
                }
                "shading" => {
                    shading = Self::lower_paragraph_shading(
                        value,
                        DiagnosticReporter::Table,
                        &mut diagnostics,
                    );
                }
                "vertical_alignment" => {
                    vertical_alignment =
                        Self::lower_table_cell_vertical_alignment(value, &qualified, &mut diagnostics);
                }
                "text_direction" => {
                    text_direction = Self::lower_paragraph_text_direction(
                        value,
                        DiagnosticReporter::Table,
                        &mut diagnostics,
                    );
                }
                "wrap" => {
                    wrap = Self::lower_paragraph_boolean(
                        value,
                        &qualified,
                        DiagnosticReporter::Table,
                        &mut diagnostics,
                    );
                }
                "fit_text" => {
                    fit_text = Self::lower_paragraph_boolean(
                        value,
                        &qualified,
                        DiagnosticReporter::Table,
                        &mut diagnostics,
                    );
                }
                _ => diagnostics.push(Diagnostic::invalid_table_argument(
                    &qualified,
                    "`row_span`, `column_span`, `sdt`, `margins`, `borders`, `shading`, `vertical_alignment`, `text_direction`, `wrap`, or `fit_text`",
                    argument_origin,
                )),
            }
        }

        let cell_paragraph_style = section_style.and_then(TableSectionStyle::paragraph_style);
        let blocks = if let Some(content) = cell.content() {
            match Self::lower_inline_sequence(
                content,
                style_names,
                content_controls,
                notes,
                bookmarks,
                comments,
                revisions,
                story,
            ) {
                Ok(content) => {
                    Self::table_cell_inline_blocks(content, cell_paragraph_style, origin)
                }
                Err(mut errors) => {
                    diagnostics.append(&mut errors);
                    Vec::new()
                }
            }
        } else {
            let source_blocks = cell.blocks().collect::<Vec<_>>();
            if source_blocks.is_empty() {
                Self::table_cell_inline_blocks(InlineSequence::new(), cell_paragraph_style, origin)
            } else {
                let previous_nesting = content_controls.replace_list_nesting(None);
                let previous_prose = content_controls.replace_prose_style(cell_paragraph_style);
                let blocks = Self::lower_blocks(
                    source_blocks,
                    style_names,
                    content_controls,
                    InlineCatalogs::new(notes, bookmarks, comments, revisions),
                    story,
                    &mut diagnostics,
                );
                content_controls.replace_prose_style(previous_prose);
                content_controls.replace_list_nesting(previous_nesting);
                blocks
            }
        };
        let effective_margins = match (margins, section_style.and_then(TableSectionStyle::margins))
        {
            (Some(explicit), Some(fallback)) => Some(explicit.merge_over(fallback)),
            (Some(m), None) | (None, Some(m)) => Some(m),
            (None, None) => None,
        };
        let effective_borders = match section_style {
            Some(style) => borders.merge_over(style.borders()),
            None => borders,
        };
        let effective_shading = shading
            .or(zebra_shading)
            .or_else(|| section_style.and_then(TableSectionStyle::shading));
        let effective_vertical_alignment = vertical_alignment
            .or_else(|| section_style.and_then(TableSectionStyle::vertical_alignment));
        let effective_text_direction =
            text_direction.or_else(|| section_style.and_then(TableSectionStyle::text_direction));
        let effective_wrap = wrap.or_else(|| section_style.and_then(TableSectionStyle::wrap));
        let effective_fit_text =
            fit_text.or_else(|| section_style.and_then(TableSectionStyle::fit_text));
        if diagnostics.is_empty() {
            Ok(TableCell::new(
                blocks,
                row_span,
                column_span,
                TableCellFormat::new(
                    effective_margins,
                    effective_borders,
                    effective_shading,
                    effective_vertical_alignment,
                    effective_text_direction,
                    effective_wrap,
                    effective_fit_text,
                ),
                control,
                origin,
            ))
        } else {
            Err(diagnostics)
        }
    }

    fn table_cell_inline_blocks(
        content: InlineSequence,
        style: Option<ParagraphStyleId>,
        origin: SourceSpan,
    ) -> Vec<Block> {
        vec![Block::Paragraph(Paragraph::new(
            content,
            style,
            ParagraphFormat::default(),
            origin,
            ParagraphSyntaxOrigin::TableCell,
        ))]
    }

    fn lower_table_alignment(
        expression: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<TableAlignment> {
        Self::lower_table_alignment_with_reporter(
            expression,
            DiagnosticReporter::Table,
            diagnostics,
        )
    }

    pub(super) fn lower_table_alignment_with_reporter(
        expression: syntax::Expression,
        reporter: DiagnosticReporter,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<TableAlignment> {
        let value = Self::dot_variant_text(&expression);
        let alignment = value.as_deref().and_then(|value| match value {
            "start" => Some(TableAlignment::Start),
            "center" => Some(TableAlignment::Center),
            "end" => Some(TableAlignment::End),
            _ => None,
        });
        if alignment.is_none() {
            diagnostics.push(reporter.invalid(
                "alignment",
                "`.start`, `.center`, or `.end`",
                expression.origin(),
            ));
        }
        alignment
    }

    fn lower_table_direction(
        expression: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<TableDirection> {
        Self::lower_table_direction_with_reporter(
            expression,
            DiagnosticReporter::Table,
            diagnostics,
        )
    }

    pub(super) fn lower_table_direction_with_reporter(
        expression: syntax::Expression,
        reporter: DiagnosticReporter,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<TableDirection> {
        let value = Self::dot_variant_text(&expression);
        let direction = value.as_deref().and_then(|value| match value {
            "ltr" => Some(TableDirection::Ltr),
            "rtl" => Some(TableDirection::Rtl),
            _ => None,
        });
        if direction.is_none() {
            diagnostics.push(reporter.invalid(
                "direction",
                "`.ltr` or `.rtl`",
                expression.origin(),
            ));
        }
        direction
    }

    fn lower_table_cell_vertical_alignment(
        expression: syntax::Expression,
        name: &str,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<TableCellVerticalAlignment> {
        Self::lower_table_cell_vertical_alignment_with_reporter(
            expression,
            name,
            DiagnosticReporter::Table,
            diagnostics,
        )
    }

    pub(super) fn lower_table_cell_vertical_alignment_with_reporter(
        expression: syntax::Expression,
        name: &str,
        reporter: DiagnosticReporter,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<TableCellVerticalAlignment> {
        let value = Self::dot_variant_text(&expression);
        let alignment = value.as_deref().and_then(|value| match value {
            "top" => Some(TableCellVerticalAlignment::Top),
            "center" => Some(TableCellVerticalAlignment::Center),
            "bottom" => Some(TableCellVerticalAlignment::Bottom),
            _ => None,
        });
        if alignment.is_none() {
            diagnostics.push(reporter.invalid(
                name,
                "`.top`, `.center`, or `.bottom`",
                expression.origin(),
            ));
        }
        alignment
    }

    fn lower_table_row_height(
        expression: syntax::Expression,
        name: &str,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<TableRowHeight> {
        Self::lower_table_row_height_with_reporter(
            expression,
            name,
            DiagnosticReporter::Table,
            diagnostics,
        )
    }

    pub(super) fn lower_table_row_height_with_reporter(
        expression: syntax::Expression,
        name: &str,
        reporter: DiagnosticReporter,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<TableRowHeight> {
        let Some(record) = expression.record() else {
            return Self::lower_nonnegative_absolute_length(
                expression,
                name,
                reporter,
                diagnostics,
            )
            .map(TableRowHeight::AtLeast);
        };
        let mut value = None;
        let mut rule = None;
        let mut seen = IndexMap::<String, ()>::new();
        for field in record.arguments() {
            let field_origin = field.origin();
            let Some(name_token) = field.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed table row height field has no name",
                    field_origin,
                ));
                continue;
            };
            let field_name = name_token.text();
            let qualified = format!("{name}.{field_name}");
            if seen.insert(field_name.to_owned(), ()).is_some() {
                diagnostics.push(reporter.duplicate(&qualified, field_origin));
                continue;
            }
            let Some(field_value) = field.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed table row height field has no value",
                    field_origin,
                ));
                continue;
            };
            match field_name {
                "value" => {
                    value = Self::lower_nonnegative_absolute_length(
                        field_value,
                        &qualified,
                        reporter,
                        diagnostics,
                    );
                }
                "rule" => {
                    let variant = Self::dot_variant_text(&field_value);
                    rule = variant.as_deref().and_then(|value| match value {
                        "at_least" => Some(false),
                        "exact" => Some(true),
                        _ => None,
                    });
                    if rule.is_none() {
                        diagnostics.push(reporter.invalid(
                            &qualified,
                            "`.at_least` or `.exact`",
                            field_value.origin(),
                        ));
                    }
                }
                _ => diagnostics.push(reporter.unsupported(&qualified, field_origin)),
            }
        }
        let Some(value) = value else {
            diagnostics.push(reporter.invalid(
                &format!("{name}.value"),
                "a required nonnegative absolute length",
                expression.origin(),
            ));
            return None;
        };
        Some(if rule.unwrap_or(false) {
            TableRowHeight::Exact(value)
        } else {
            TableRowHeight::AtLeast(value)
        })
    }

    fn lower_table_cell_margins(
        expression: syntax::Expression,
        name: &str,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<TableCellMargins> {
        Self::lower_table_cell_margins_with_reporter(
            expression,
            name,
            DiagnosticReporter::Table,
            diagnostics,
        )
    }

    pub(super) fn lower_table_cell_margins_with_reporter(
        expression: syntax::Expression,
        name: &str,
        reporter: DiagnosticReporter,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<TableCellMargins> {
        let origin = expression.origin();
        let Some(record) = expression.record() else {
            diagnostics.push(reporter.invalid(
                name,
                "a record with sides `top`, `left`, `bottom`, or `right`",
                origin,
            ));
            return None;
        };
        let mut top = None;
        let mut left = None;
        let mut bottom = None;
        let mut right = None;
        let mut seen = IndexMap::<String, ()>::new();
        let diagnostics_before = diagnostics.len();
        for field in record.arguments() {
            let field_origin = field.origin();
            let Some(name_token) = field.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed table cell margin field has no name",
                    field_origin,
                ));
                continue;
            };
            let field_name = name_token.text();
            let qualified = format!("{name}.{field_name}");
            if seen.insert(field_name.to_owned(), ()).is_some() {
                diagnostics.push(reporter.duplicate(&qualified, field_origin));
                continue;
            }
            let Some(value) = field.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed table cell margin field has no value",
                    field_origin,
                ));
                continue;
            };
            let slot = match field_name {
                "top" => &mut top,
                "left" => &mut left,
                "bottom" => &mut bottom,
                "right" => &mut right,
                _ => {
                    diagnostics.push(reporter.unsupported(&qualified, field_origin));
                    continue;
                }
            };
            *slot =
                Self::lower_nonnegative_absolute_length(value, &qualified, reporter, diagnostics);
        }
        if diagnostics.len() == diagnostics_before
            && top.is_none()
            && left.is_none()
            && bottom.is_none()
            && right.is_none()
        {
            diagnostics.push(reporter.invalid(
                name,
                "a record with at least one of `top`, `left`, `bottom`, or `right`",
                origin,
            ));
            return None;
        }
        Some(TableCellMargins::new(top, right, bottom, left))
    }

    fn lower_table_borders(
        expression: syntax::Expression,
        name: &str,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> TableBorders {
        Self::lower_table_borders_with_reporter(
            expression,
            name,
            DiagnosticReporter::Table,
            diagnostics,
        )
    }

    pub(super) fn lower_table_borders_with_reporter(
        expression: syntax::Expression,
        name: &str,
        reporter: DiagnosticReporter,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> TableBorders {
        let origin = expression.origin();
        let Some(record) = expression.record() else {
            diagnostics.push(reporter.invalid(
                name,
                "a record with sides `top`, `left`, `bottom`, `right`, `inside_horizontal`, or `inside_vertical`",
                origin,
            ));
            return TableBorders::default();
        };
        let mut top = None;
        let mut left = None;
        let mut bottom = None;
        let mut right = None;
        let mut inside_horizontal = None;
        let mut inside_vertical = None;
        let mut seen = IndexMap::<String, ()>::new();
        let diagnostics_before = diagnostics.len();
        for field in record.arguments() {
            let field_origin = field.origin();
            let Some(name_token) = field.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed table borders field has no name",
                    field_origin,
                ));
                continue;
            };
            let field_name = name_token.text();
            let qualified = format!("{name}.{field_name}");
            if seen.insert(field_name.to_owned(), ()).is_some() {
                diagnostics.push(reporter.duplicate(&qualified, field_origin));
                continue;
            }
            let Some(value) = field.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed table borders field has no value",
                    field_origin,
                ));
                continue;
            };
            let slot = match field_name {
                "top" => &mut top,
                "left" => &mut left,
                "bottom" => &mut bottom,
                "right" => &mut right,
                "inside_horizontal" => &mut inside_horizontal,
                "inside_vertical" => &mut inside_vertical,
                _ => {
                    diagnostics.push(reporter.unsupported(&qualified, field_origin));
                    continue;
                }
            };
            *slot = Self::lower_paragraph_border(value, &qualified, reporter, diagnostics);
        }
        if diagnostics.len() == diagnostics_before
            && top.is_none()
            && left.is_none()
            && bottom.is_none()
            && right.is_none()
            && inside_horizontal.is_none()
            && inside_vertical.is_none()
        {
            diagnostics.push(reporter.invalid(
                name,
                "a record with at least one table border side",
                origin,
            ));
        }
        TableBorders::new(top, left, bottom, right, inside_horizontal, inside_vertical)
    }

    fn lower_table_cell_borders(
        expression: syntax::Expression,
        name: &str,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> TableCellBorders {
        Self::lower_table_cell_borders_with_reporter(
            expression,
            name,
            DiagnosticReporter::Table,
            diagnostics,
        )
    }

    pub(super) fn lower_table_cell_borders_with_reporter(
        expression: syntax::Expression,
        name: &str,
        reporter: DiagnosticReporter,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> TableCellBorders {
        let origin = expression.origin();
        let Some(record) = expression.record() else {
            diagnostics.push(reporter.invalid(
                name,
                "a record with sides `top`, `left`, `bottom`, `right`, `inside_horizontal`, `inside_vertical`, `diagonal_down`, or `diagonal_up`",
                origin,
            ));
            return TableCellBorders::default();
        };
        let mut top = None;
        let mut left = None;
        let mut bottom = None;
        let mut right = None;
        let mut inside_horizontal = None;
        let mut inside_vertical = None;
        let mut diagonal_down = None;
        let mut diagonal_up = None;
        let mut seen = IndexMap::<String, ()>::new();
        let diagnostics_before = diagnostics.len();
        for field in record.arguments() {
            let field_origin = field.origin();
            let Some(name_token) = field.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed table cell borders field has no name",
                    field_origin,
                ));
                continue;
            };
            let field_name = name_token.text();
            let qualified = format!("{name}.{field_name}");
            if seen.insert(field_name.to_owned(), ()).is_some() {
                diagnostics.push(reporter.duplicate(&qualified, field_origin));
                continue;
            }
            let Some(value) = field.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed table cell borders field has no value",
                    field_origin,
                ));
                continue;
            };
            let slot = match field_name {
                "top" => &mut top,
                "left" => &mut left,
                "bottom" => &mut bottom,
                "right" => &mut right,
                "inside_horizontal" => &mut inside_horizontal,
                "inside_vertical" => &mut inside_vertical,
                "diagonal_down" => &mut diagonal_down,
                "diagonal_up" => &mut diagonal_up,
                _ => {
                    diagnostics.push(reporter.unsupported(&qualified, field_origin));
                    continue;
                }
            };
            *slot = Self::lower_paragraph_border(value, &qualified, reporter, diagnostics);
        }
        if diagnostics.len() == diagnostics_before
            && top.is_none()
            && left.is_none()
            && bottom.is_none()
            && right.is_none()
            && inside_horizontal.is_none()
            && inside_vertical.is_none()
            && diagonal_down.is_none()
            && diagonal_up.is_none()
        {
            diagnostics.push(reporter.invalid(
                name,
                "a record with at least one table-cell border side",
                origin,
            ));
        }
        TableCellBorders::new(
            top,
            left,
            bottom,
            right,
            inside_horizontal,
            inside_vertical,
            diagonal_down,
            diagonal_up,
        )
    }

    fn lower_table_layout(expression: syntax::Expression) -> Result<TableLayout, Diagnostic> {
        Self::lower_table_layout_with_reporter(expression, DiagnosticReporter::Table)
    }

    pub(super) fn lower_table_layout_with_reporter(
        expression: syntax::Expression,
        reporter: DiagnosticReporter,
    ) -> Result<TableLayout, Diagnostic> {
        let origin = expression.origin();
        match Self::dot_variant_text(&expression).as_deref() {
            Some("fixed") => Ok(TableLayout::Fixed),
            Some("autofit") => Ok(TableLayout::Autofit),
            _ => Err(reporter.invalid("layout", "`.fixed` or `.autofit`", origin)),
        }
    }

    fn lower_table_width(
        expression: syntax::Expression,
        name: &str,
    ) -> Result<TableWidth, Diagnostic> {
        Self::lower_table_width_with_reporter(expression, name, DiagnosticReporter::Table)
    }

    pub(super) fn lower_table_width_with_reporter(
        expression: syntax::Expression,
        name: &str,
        reporter: DiagnosticReporter,
    ) -> Result<TableWidth, Diagnostic> {
        let width_error = |found: &str, origin: SourceSpan| -> Diagnostic {
            match reporter {
                DiagnosticReporter::Table => {
                    Diagnostic::invalid_table_width_value(name, found, origin)
                }
                _ => reporter.invalid(
                    name,
                    "`.auto`, a positive absolute `pt`, `mm`, `cm`, or `in` length, or a percentage from 0% through 100%",
                    origin,
                ),
            }
        };
        let origin = expression.origin();
        if let Some(variant) = expression.dot_variant() {
            if variant.text() == "auto" {
                return Ok(TableWidth::Auto);
            }
            return Err(width_error(&format!(".{}", variant.text()), origin));
        }
        let Some(token) = expression.scalar_token() else {
            return Err(width_error("<non-scalar>", origin));
        };
        let raw = token.text();
        let found = if expression.is_negative() {
            format!("-{raw}")
        } else {
            raw.to_owned()
        };
        if expression.is_negative() || token.kind() != syntax::SyntaxKind::LengthLiteral {
            return Err(width_error(&found, origin));
        }
        if let Some(number) = raw.strip_suffix('%') {
            let Some((numerator, denominator)) = Self::parse_positive_decimal(number) else {
                return Err(width_error(raw, origin));
            };
            let representable = denominator
                .checked_mul(100)
                .is_some_and(|maximum| numerator <= maximum)
                && Self::round_scaled(numerator, denominator, 50, 1)
                    .is_some_and(|value| (1..=5_000).contains(&value));
            if !representable {
                return Err(width_error(raw, origin));
            }
            return Ok(TableWidth::Percent {
                numerator,
                denominator,
            });
        }
        let Some((number, unit)) = Self::split_absolute_length(raw) else {
            return Err(width_error(raw, origin));
        };
        let Some((numerator, denominator)) = Self::parse_positive_decimal(number) else {
            return Err(width_error(raw, origin));
        };
        if Self::length_to_twips(numerator, denominator, unit).is_none() {
            return Err(width_error(raw, origin));
        }
        Ok(TableWidth::Absolute(Length::new(
            numerator,
            denominator,
            unit,
        )))
    }

    pub(super) fn lower_table_columns(
        expression: syntax::Expression,
    ) -> Result<Vec<TableWidth>, Vec<Diagnostic>> {
        let origin = expression.origin();
        let Some(list) = expression.list() else {
            return Err(vec![Diagnostic::invalid_table_argument(
                "columns",
                "a list of `.auto`, percentage, or absolute widths",
                origin,
            )]);
        };
        let list_origin = list.origin();
        let mut columns = Vec::new();
        let mut diagnostics = Vec::new();
        for (index, item) in list.items().enumerate() {
            match Self::lower_table_width(item, &format!("columns[{index}]")) {
                Ok(width) => columns.push(width),
                Err(diagnostic) => diagnostics.push(diagnostic),
            }
        }
        if columns.is_empty() && diagnostics.is_empty() {
            diagnostics.push(Diagnostic::empty_table_columns(list_origin));
        }
        if diagnostics.is_empty() {
            Ok(columns)
        } else {
            Err(diagnostics)
        }
    }

    fn lower_table_row_control(
        expression: syntax::Expression,
        content_controls: &mut ContentControlContext<'_>,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<ContentControlProperties> {
        let origin = expression.origin();
        let Some(record) = expression.record() else {
            diagnostics.push(Diagnostic::invalid_table_argument(
                "row.sdt",
                "a `{ kind: .<kind>, ... }` property record",
                origin,
            ));
            return None;
        };
        Self::lower_content_control_properties(
            None,
            record.arguments(),
            content_controls,
            origin,
            diagnostics,
        )
    }

    fn lower_table_span(
        expression: syntax::Expression,
        name: &str,
    ) -> Result<NonZeroUsize, Diagnostic> {
        let origin = expression.origin();
        let Some(token) = expression.scalar_token() else {
            return Err(Diagnostic::invalid_table_argument(
                name,
                "a positive integer",
                origin,
            ));
        };
        let value = (!expression.is_negative()
            && token.kind() == syntax::SyntaxKind::IntegerLiteral)
            .then(|| token.text().parse::<usize>().ok())
            .flatten()
            .and_then(NonZeroUsize::new);
        value.ok_or_else(|| Diagnostic::invalid_table_argument(name, "a positive integer", origin))
    }
}
