use std::num::NonZeroUsize;

use super::*;

impl SurfaceDesugar {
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
        let mut header = None;
        let mut rows = None;
        let mut diagnostics = Vec::new();
        let has_body = table.has_body();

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
                "header" => &mut header,
                "rows" => &mut rows,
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

        let parsed_layout = match layout {
            Some(value) => match Self::lower_table_layout(value) {
                Ok(layout) => Some(layout),
                Err(error) => {
                    diagnostics.push(error);
                    None
                }
            },
            None => None,
        };
        let parsed_width = match width {
            Some(value) => match Self::lower_table_width(value, "width") {
                Ok(width) => Some(width),
                Err(error) => {
                    diagnostics.push(error);
                    None
                }
            },
            None => None,
        };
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
        let parsed_format = TableFormat::new(
            alignment.and_then(|value| Self::lower_table_alignment(value, &mut diagnostics)),
            indent.and_then(|value| {
                Self::lower_nonnegative_absolute_length(
                    value,
                    "indent",
                    DiagnosticReporter::Table,
                    &mut diagnostics,
                )
            }),
            direction.and_then(|value| Self::lower_table_direction(value, &mut diagnostics)),
            cell_spacing.and_then(|value| {
                Self::lower_nonnegative_absolute_length(
                    value,
                    "cell_spacing",
                    DiagnosticReporter::Table,
                    &mut diagnostics,
                )
            }),
            cell_margins.and_then(|value| {
                Self::lower_table_cell_margins(value, "cell_margins", &mut diagnostics)
            }),
            borders
                .map(|value| Self::lower_table_borders(value, "borders", &mut diagnostics))
                .unwrap_or_default(),
            shading.and_then(|value| {
                Self::lower_paragraph_shading(value, DiagnosticReporter::Table, &mut diagnostics)
            }),
        );
        let (parsed_header, parsed_rows) = if has_body {
            if header.is_some() {
                diagnostics.push(Diagnostic::invalid_table_argument(
                    "header",
                    "omitted when using a `table { ... }` body",
                    origin,
                ));
            }
            if rows.is_some() {
                diagnostics.push(Diagnostic::invalid_table_argument(
                    "rows",
                    "omitted when using a `table { ... }` body",
                    origin,
                ));
            }
            Self::lower_table_body(
                table.items(),
                style_names,
                content_controls,
                notes,
                bookmarks,
                comments,
                revisions,
                story,
                &mut diagnostics,
            )
        } else {
            let parsed_header = match header {
                Some(value) => match Self::lower_table_row(value, "header", content_controls) {
                    Ok(row) => Some(row),
                    Err(mut errors) => {
                        diagnostics.append(&mut errors);
                        None
                    }
                },
                None => None,
            };
            let parsed_rows = match rows {
                Some(value) => match Self::lower_table_rows(value, content_controls) {
                    Ok(rows) => Some(rows),
                    Err(mut errors) => {
                        diagnostics.append(&mut errors);
                        None
                    }
                },
                None => {
                    diagnostics.push(Diagnostic::missing_table_argument("rows", origin));
                    None
                }
            };
            (parsed_header, parsed_rows)
        };

        if matches!(parsed_layout, Some(TableLayout::Fixed))
            && parsed_columns.as_ref().is_some_and(|columns| {
                columns
                    .iter()
                    .any(|column| matches!(column, TableWidth::Auto))
            })
        {
            diagnostics.push(Diagnostic::invalid_table_width_combination(
                "`layout: fixed` cannot contain `auto` columns",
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
                            "header",
                            "exactly once and before every emitted `row`",
                            origin,
                        ));
                        continue;
                    }
                    match Self::lower_table_row_body(
                        row.arguments(),
                        row.items(),
                        origin,
                        "header",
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
                    match Self::lower_table_row_body(
                        row.arguments(),
                        row.items(),
                        origin,
                        "row",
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
                            header,
                            rows,
                            style_names,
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
                            header,
                            rows,
                            style_names,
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
                            header,
                            rows,
                            style_names,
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
                "content_control" => {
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
                    "`content_control`, `height`, or `allow_split`",
                    argument_origin,
                )),
            }
        }
        let mut cells = Vec::new();
        Self::lower_table_row_items_into(
            items,
            &mut cells,
            row_kind,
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
                TableRowFormat::new(height, allow_split),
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
                            style_names,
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
                            style_names,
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
                            style_names,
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
                "content_control" => {
                    let Some(record) = value.record() else {
                        diagnostics.push(Diagnostic::invalid_table_argument(
                            &qualified,
                            "a `(kind: <kind>, ...)` property record",
                            value.origin(),
                        ));
                        continue;
                    };
                    control = Self::lower_content_control_properties(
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
                    "`row_span`, `column_span`, `content_control`, `margins`, `borders`, `shading`, `vertical_alignment`, `text_direction`, `wrap`, or `fit_text`",
                    argument_origin,
                )),
            }
        }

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
                Ok(content) => Self::table_cell_inline_blocks(content, origin),
                Err(mut errors) => {
                    diagnostics.append(&mut errors);
                    Vec::new()
                }
            }
        } else {
            let source_blocks = cell.blocks().collect::<Vec<_>>();
            if source_blocks.is_empty() {
                Self::table_cell_inline_blocks(InlineSequence::new(), origin)
            } else {
                Self::lower_blocks(
                    source_blocks,
                    style_names,
                    content_controls,
                    InlineCatalogs::new(notes, bookmarks, comments, revisions),
                    story,
                    &mut diagnostics,
                )
            }
        };
        if diagnostics.is_empty() {
            Ok(TableCell::new(
                blocks,
                row_span,
                column_span,
                TableCellFormat::new(
                    margins,
                    borders,
                    shading,
                    vertical_alignment,
                    text_direction,
                    wrap,
                    fit_text,
                ),
                control,
                origin,
            ))
        } else {
            Err(diagnostics)
        }
    }

    fn table_cell_inline_blocks(content: InlineSequence, origin: SourceSpan) -> Vec<Block> {
        vec![Block::Paragraph(Paragraph::new(
            content,
            None,
            ParagraphFormat::default(),
            origin,
            ParagraphSyntaxOrigin::TableCell,
        ))]
    }

    fn lower_table_alignment(
        expression: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<TableAlignment> {
        let value = Self::paragraph_identifier(&expression);
        let alignment = value.as_deref().and_then(|value| match value {
            "start" => Some(TableAlignment::Start),
            "center" => Some(TableAlignment::Center),
            "end" => Some(TableAlignment::End),
            _ => None,
        });
        if alignment.is_none() {
            diagnostics.push(Diagnostic::invalid_table_argument(
                "alignment",
                "`start`, `center`, or `end`",
                expression.origin(),
            ));
        }
        alignment
    }

    fn lower_table_direction(
        expression: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<TableDirection> {
        let value = Self::paragraph_identifier(&expression);
        let direction = value.as_deref().and_then(|value| match value {
            "ltr" => Some(TableDirection::Ltr),
            "rtl" => Some(TableDirection::Rtl),
            _ => None,
        });
        if direction.is_none() {
            diagnostics.push(Diagnostic::invalid_table_argument(
                "direction",
                "`ltr` or `rtl`",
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
        let value = Self::paragraph_identifier(&expression);
        let alignment = value.as_deref().and_then(|value| match value {
            "top" => Some(TableCellVerticalAlignment::Top),
            "center" => Some(TableCellVerticalAlignment::Center),
            "bottom" => Some(TableCellVerticalAlignment::Bottom),
            _ => None,
        });
        if alignment.is_none() {
            diagnostics.push(Diagnostic::invalid_table_argument(
                name,
                "`top`, `center`, or `bottom`",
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
        let Some(record) = expression.record() else {
            return Self::lower_nonnegative_absolute_length(
                expression,
                name,
                DiagnosticReporter::Table,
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
                diagnostics.push(Diagnostic::duplicate_table_argument(
                    &qualified,
                    field_origin,
                ));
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
                        DiagnosticReporter::Table,
                        diagnostics,
                    );
                }
                "rule" => {
                    let identifier = Self::paragraph_identifier(&field_value);
                    rule = identifier.as_deref().and_then(|value| match value {
                        "at_least" => Some(false),
                        "exact" => Some(true),
                        _ => None,
                    });
                    if rule.is_none() {
                        diagnostics.push(Diagnostic::invalid_table_argument(
                            &qualified,
                            "`at_least` or `exact`",
                            field_value.origin(),
                        ));
                    }
                }
                _ => diagnostics.push(Diagnostic::unsupported_table_argument(
                    &qualified,
                    field_origin,
                )),
            }
        }
        let Some(value) = value else {
            diagnostics.push(Diagnostic::invalid_table_argument(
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
        let origin = expression.origin();
        let Some(record) = expression.record() else {
            diagnostics.push(Diagnostic::invalid_table_argument(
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
                diagnostics.push(Diagnostic::duplicate_table_argument(
                    &qualified,
                    field_origin,
                ));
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
                    diagnostics.push(Diagnostic::unsupported_table_argument(
                        &qualified,
                        field_origin,
                    ));
                    continue;
                }
            };
            *slot = Self::lower_nonnegative_absolute_length(
                value,
                &qualified,
                DiagnosticReporter::Table,
                diagnostics,
            );
        }
        if diagnostics.len() == diagnostics_before
            && top.is_none()
            && left.is_none()
            && bottom.is_none()
            && right.is_none()
        {
            diagnostics.push(Diagnostic::invalid_table_argument(
                name,
                "a record with at least one of `top`, `left`, `bottom`, or `right`",
                origin,
            ));
            return None;
        }
        Some(TableCellMargins::new(top, right, bottom, left))
    }

    fn lower_table_border(
        expression: syntax::Expression,
        name: &str,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<ParagraphBorder> {
        Self::lower_paragraph_border(expression, name, DiagnosticReporter::Table, diagnostics)
    }

    fn lower_table_borders(
        expression: syntax::Expression,
        name: &str,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> TableBorders {
        let origin = expression.origin();
        let Some(record) = expression.record() else {
            diagnostics.push(Diagnostic::invalid_table_argument(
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
                diagnostics.push(Diagnostic::duplicate_table_argument(
                    &qualified,
                    field_origin,
                ));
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
                    diagnostics.push(Diagnostic::unsupported_table_argument(
                        &qualified,
                        field_origin,
                    ));
                    continue;
                }
            };
            *slot = Self::lower_table_border(value, &qualified, diagnostics);
        }
        if diagnostics.len() == diagnostics_before
            && top.is_none()
            && left.is_none()
            && bottom.is_none()
            && right.is_none()
            && inside_horizontal.is_none()
            && inside_vertical.is_none()
        {
            diagnostics.push(Diagnostic::invalid_table_argument(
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
        let origin = expression.origin();
        let Some(record) = expression.record() else {
            diagnostics.push(Diagnostic::invalid_table_argument(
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
                diagnostics.push(Diagnostic::duplicate_table_argument(
                    &qualified,
                    field_origin,
                ));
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
                    diagnostics.push(Diagnostic::unsupported_table_argument(
                        &qualified,
                        field_origin,
                    ));
                    continue;
                }
            };
            *slot = Self::lower_table_border(value, &qualified, diagnostics);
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
            diagnostics.push(Diagnostic::invalid_table_argument(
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
        let origin = expression.origin();
        let value = expression
            .scalar_token()
            .filter(|token| {
                !expression.is_negative() && token.kind() == syntax::SyntaxKind::Identifier
            })
            .map(|token| token.text().to_owned());
        match value.as_deref() {
            Some("fixed") => Ok(TableLayout::Fixed),
            Some("autofit") => Ok(TableLayout::Autofit),
            _ => Err(Diagnostic::invalid_table_argument(
                "layout",
                "`fixed` or `autofit`",
                origin,
            )),
        }
    }

    fn lower_table_width(
        expression: syntax::Expression,
        name: &str,
    ) -> Result<TableWidth, Diagnostic> {
        let origin = expression.origin();
        let Some(token) = expression.scalar_token() else {
            return Err(Diagnostic::invalid_table_width_value(
                name,
                "<non-scalar>",
                origin,
            ));
        };
        let raw = token.text();
        let found = if expression.is_negative() {
            format!("-{raw}")
        } else {
            raw.to_owned()
        };
        if expression.is_negative() {
            return Err(Diagnostic::invalid_table_width_value(name, &found, origin));
        }
        if token.kind() == syntax::SyntaxKind::Identifier && raw == "auto" {
            return Ok(TableWidth::Auto);
        }
        if token.kind() != syntax::SyntaxKind::LengthLiteral {
            return Err(Diagnostic::invalid_table_width_value(name, &found, origin));
        }
        if let Some(number) = raw.strip_suffix('%') {
            let Some((numerator, denominator)) = Self::parse_positive_decimal(number) else {
                return Err(Diagnostic::invalid_table_width_value(name, raw, origin));
            };
            let representable = denominator
                .checked_mul(100)
                .is_some_and(|maximum| numerator <= maximum)
                && Self::round_scaled(numerator, denominator, 50, 1)
                    .is_some_and(|value| (1..=5_000).contains(&value));
            if !representable {
                return Err(Diagnostic::invalid_table_width_value(name, raw, origin));
            }
            return Ok(TableWidth::Percent {
                numerator,
                denominator,
            });
        }
        let Some((number, unit)) = Self::split_absolute_length(raw) else {
            return Err(Diagnostic::invalid_table_width_value(name, raw, origin));
        };
        let Some((numerator, denominator)) = Self::parse_positive_decimal(number) else {
            return Err(Diagnostic::invalid_table_width_value(name, raw, origin));
        };
        if Self::length_to_twips(numerator, denominator, unit).is_none() {
            return Err(Diagnostic::invalid_table_width_value(name, raw, origin));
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
                "a list of `auto`, percentage, or absolute widths",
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
    pub(super) fn lower_table_rows(
        expression: syntax::Expression,
        content_controls: &mut ContentControlContext<'_>,
    ) -> Result<Vec<TableRow>, Vec<Diagnostic>> {
        let origin = expression.origin();
        let Some(list) = expression.list() else {
            return Err(vec![Diagnostic::invalid_table_argument(
                "rows",
                "a list of table-cell lists or `(content_control: <properties>, cells: [...])` records",
                origin,
            )]);
        };
        let mut rows = Vec::new();
        let mut diagnostics = Vec::new();
        for row in list.items() {
            match Self::lower_table_row(row, "row", content_controls) {
                Ok(row) => rows.push(row),
                Err(mut errors) => diagnostics.append(&mut errors),
            }
        }
        if diagnostics.is_empty() {
            Ok(rows)
        } else {
            Err(diagnostics)
        }
    }

    pub(super) fn lower_table_row(
        expression: syntax::Expression,
        row_kind: &str,
        content_controls: &mut ContentControlContext<'_>,
    ) -> Result<TableRow, Vec<Diagnostic>> {
        let origin = expression.origin();
        let Some(record) = expression.record() else {
            let cells = Self::lower_table_row_cells(expression, row_kind, content_controls)?;
            return Ok(TableRow::new(
                cells,
                TableRowFormat::default(),
                None,
                origin,
            ));
        };
        let mut cells = None;
        let mut control = None;
        let mut seen = IndexMap::<String, ()>::new();
        let mut diagnostics = Vec::new();
        for field in record.arguments() {
            let field_origin = field.origin();
            let Some(name_token) = field.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed table-row field has no name",
                    field_origin,
                ));
                continue;
            };
            let name = name_token.text();
            let qualified = format!("{row_kind}.{name}");
            if seen.insert(name.to_owned(), ()).is_some() {
                diagnostics.push(Diagnostic::duplicate_table_cell_field(
                    &qualified,
                    field_origin,
                ));
                continue;
            }
            let Some(value) = field.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed table-row field has no value",
                    field_origin,
                ));
                continue;
            };
            match name {
                "cells" => match Self::lower_table_row_cells(value, &qualified, content_controls) {
                    Ok(value) => cells = Some(value),
                    Err(mut errors) => diagnostics.append(&mut errors),
                },
                "content_control" => {
                    if let Some(value) =
                        Self::lower_table_row_control(value, content_controls, &mut diagnostics)
                    {
                        control = Some(value);
                    }
                }
                _ => diagnostics.push(Diagnostic::invalid_table_argument(
                    &qualified,
                    "`content_control` or `cells`",
                    field_origin,
                )),
            }
        }
        if cells.is_none() && !seen.contains_key("cells") {
            diagnostics.push(Diagnostic::invalid_table_argument(
                &format!("{row_kind}.cells"),
                "a required list of table-cell values",
                origin,
            ));
        }
        match (cells, diagnostics.is_empty()) {
            (Some(cells), true) => Ok(TableRow::new(
                cells,
                TableRowFormat::default(),
                control,
                origin,
            )),
            _ => Err(diagnostics),
        }
    }

    fn lower_table_row_cells(
        expression: syntax::Expression,
        row_kind: &str,
        content_controls: &mut ContentControlContext<'_>,
    ) -> Result<Vec<TableCell>, Vec<Diagnostic>> {
        let origin = expression.origin();
        let Some(list) = expression.list() else {
            return Err(vec![Diagnostic::invalid_table_argument(
                row_kind,
                "a list of strings or table-cell records",
                origin,
            )]);
        };
        let mut cells = Vec::new();
        let mut diagnostics = Vec::new();
        for cell in list.items() {
            match Self::lower_table_cell(cell, row_kind, content_controls) {
                Ok(cell) => cells.push(cell),
                Err(mut errors) => diagnostics.append(&mut errors),
            }
        }
        if diagnostics.is_empty() {
            Ok(cells)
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
                "row.content_control",
                "a `(kind: <kind>, ...)` property record",
                origin,
            ));
            return None;
        };
        Self::lower_content_control_properties(
            record.arguments(),
            content_controls,
            origin,
            diagnostics,
        )
    }

    pub(super) fn lower_table_cell(
        expression: syntax::Expression,
        row_kind: &str,
        content_controls: &mut ContentControlContext<'_>,
    ) -> Result<TableCell, Vec<Diagnostic>> {
        let origin = expression.origin();
        let Some(record) = expression.record() else {
            let content = Self::lower_table_cell_content(expression, row_kind)?;
            return Ok(TableCell::new(
                Self::table_cell_inline_blocks(content, origin),
                NonZeroUsize::MIN,
                NonZeroUsize::MIN,
                TableCellFormat::default(),
                None,
                origin,
            ));
        };
        let has_control = record.arguments().any(|field| {
            field
                .name()
                .is_some_and(|token| token.text() == "content_control")
        });
        if has_control {
            Self::lower_table_cell_control_form(record, row_kind, content_controls)
        } else {
            Self::lower_table_cell_span_form(record, row_kind)
        }
    }

    fn lower_table_cell_control_form(
        record: syntax::RecordExpression,
        row_kind: &str,
        content_controls: &mut ContentControlContext<'_>,
    ) -> Result<TableCell, Vec<Diagnostic>> {
        let origin = record.origin();
        let mut content = None;
        let mut control = None;
        let mut seen = IndexMap::<String, ()>::new();
        let mut diagnostics = Vec::new();
        for field in record.arguments() {
            let field_origin = field.origin();
            let Some(name_token) = field.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed table-cell field has no name",
                    field_origin,
                ));
                continue;
            };
            let name = name_token.text();
            if seen.insert(name.to_owned(), ()).is_some() {
                diagnostics.push(Diagnostic::duplicate_table_cell_field(name, field_origin));
                continue;
            }
            let Some(value) = field.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed table-cell field has no value",
                    field_origin,
                ));
                continue;
            };
            let qualified = format!("{row_kind}.{name}");
            match name {
                "content_control" => {
                    let Some(property_record) = value.record() else {
                        diagnostics.push(Diagnostic::invalid_table_argument(
                            &qualified,
                            "a `(kind: <kind>, ...)` property record",
                            value.origin(),
                        ));
                        continue;
                    };
                    control = Self::lower_content_control_properties(
                        property_record.arguments(),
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
                "text" => match Self::lower_table_cell_content(value, &qualified) {
                    Ok(value) => content = Some(value),
                    Err(mut errors) => diagnostics.append(&mut errors),
                },
                _ => diagnostics.push(Diagnostic::invalid_table_argument(
                    &qualified,
                    "`content_control` or `text`",
                    field_origin,
                )),
            }
        }
        if content.is_none() && !seen.contains_key("text") {
            diagnostics.push(Diagnostic::invalid_table_argument(
                &format!("{row_kind}.text"),
                "a required string",
                origin,
            ));
        }
        match (content, diagnostics.is_empty()) {
            (Some(content), true) => Ok(TableCell::new(
                Self::table_cell_inline_blocks(content, origin),
                NonZeroUsize::MIN,
                NonZeroUsize::MIN,
                TableCellFormat::default(),
                control,
                origin,
            )),
            _ => Err(diagnostics),
        }
    }

    fn lower_table_cell_span_form(
        record: syntax::RecordExpression,
        row_kind: &str,
    ) -> Result<TableCell, Vec<Diagnostic>> {
        let origin = record.origin();
        let mut content = None;
        let mut row_span = NonZeroUsize::MIN;
        let mut column_span = NonZeroUsize::MIN;
        let mut seen = IndexMap::<String, ()>::new();
        let mut diagnostics = Vec::new();
        for field in record.arguments() {
            let field_origin = field.origin();
            let Some(name_token) = field.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed table-cell field has no name",
                    field_origin,
                ));
                continue;
            };
            let name = name_token.text();
            if seen.insert(name.to_owned(), ()).is_some() {
                diagnostics.push(Diagnostic::duplicate_table_cell_field(name, field_origin));
                continue;
            }
            let Some(value) = field.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed table-cell field has no value",
                    field_origin,
                ));
                continue;
            };
            let qualified = format!("{row_kind}.{name}");
            match name {
                "content" => match Self::lower_table_cell_content(value, &qualified) {
                    Ok(value) => content = Some(value),
                    Err(mut errors) => diagnostics.append(&mut errors),
                },
                "row_span" => match Self::lower_table_span(value, &qualified) {
                    Ok(value) => row_span = value,
                    Err(error) => diagnostics.push(error),
                },
                "column_span" => match Self::lower_table_span(value, &qualified) {
                    Ok(value) => column_span = value,
                    Err(error) => diagnostics.push(error),
                },
                _ => diagnostics.push(Diagnostic::invalid_table_argument(
                    &qualified,
                    "`content`, `row_span`, or `column_span`",
                    field_origin,
                )),
            }
        }
        if content.is_none() && !seen.contains_key("content") {
            diagnostics.push(Diagnostic::invalid_table_argument(
                &format!("{row_kind}.content"),
                "a required string",
                origin,
            ));
        }
        match (content, diagnostics.is_empty()) {
            (Some(content), true) => Ok(TableCell::new(
                Self::table_cell_inline_blocks(content, origin),
                row_span,
                column_span,
                TableCellFormat::default(),
                None,
                origin,
            )),
            _ => Err(diagnostics),
        }
    }

    fn lower_table_cell_content(
        expression: syntax::Expression,
        name: &str,
    ) -> Result<InlineSequence, Vec<Diagnostic>> {
        let origin = expression.origin();
        if expression.is_negative() || expression.list().is_some() || expression.record().is_some()
        {
            return Err(vec![Diagnostic::invalid_table_argument(
                name, "a string", origin,
            )]);
        }
        let Some(token) = expression.scalar_token() else {
            return Err(vec![Diagnostic::invalid_table_argument(
                name, "a string", origin,
            )]);
        };
        if token.kind() != syntax::SyntaxKind::StringLiteral {
            return Err(vec![Diagnostic::invalid_table_argument(
                name, "a string", origin,
            )]);
        }
        let token_origin = SourceSpan::from_range(token.text_range());
        let (text, provenance) =
            Self::decode_string_literal(token.text(), token_origin).map_err(|error| vec![error])?;
        let mut content = InlineSequence::new();
        content.push(Inline::Text(TextFragment::from_source(
            text,
            provenance,
            token_origin,
        )));
        Ok(content)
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
