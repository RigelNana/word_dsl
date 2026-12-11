use super::*;

impl HirLower {
    pub(super) fn lower_list(
        list: hir::ListBlock,
        context: &mut FlowLowerContext<'_>,
        parent_list: Option<ActiveMirList>,
        blocks: &mut Vec<Block>,
    ) {
        let has_nested = list.has_nested_list();
        let (config, id, entries, _list_origin, list_syntax) = list.into_parts();
        if entries.is_empty() && id.is_none() {
            return;
        }
        let level = parent_list.map_or(0, |parent| parent.level + 1);
        let active = match config {
            hir::ListConfig::ContinueFrom { target } => {
                let target_active = *context
                    .story_lists
                    .get(&target)
                    .expect("HIR validated continue_from target exists in the same story");
                ActiveMirList {
                    instance: target_active.instance,
                    definition: target_active.definition,
                    kind: target_active.kind,
                    level: 0,
                }
            }
            hir::ListConfig::Inherit { start } => {
                let parent =
                    parent_list.expect("Core and HIR validated inherited list has a parent");
                if let Some(start) = start {
                    let instance = context.numbering.register_instance(
                        parent.definition,
                        vec![NumberingLevelOverride::new(level, start.value())],
                    );
                    ActiveMirList {
                        instance,
                        definition: parent.definition,
                        kind: parent.kind,
                        level,
                    }
                } else {
                    ActiveMirList {
                        instance: parent.instance,
                        definition: parent.definition,
                        kind: parent.kind,
                        level,
                    }
                }
            }
            hir::ListConfig::Named { definition, start } => {
                if let Some(parent) = parent_list
                    && parent.kind == ListKindKey::Named(definition)
                    && start.is_none()
                {
                    ActiveMirList {
                        instance: parent.instance,
                        definition: parent.definition,
                        kind: parent.kind,
                        level,
                    }
                } else {
                    let spec = context
                        .hir_numberings
                        .get(definition)
                        .expect("HIR validated named numbering exists");
                    let (multilevel, levels) = Self::lower_named_numbering_levels(spec, false);
                    let abstract_id = context.numbering.register_definition(multilevel, levels);
                    let overrides = start
                        .map(|start| vec![NumberingLevelOverride::new(level, start.value())])
                        .unwrap_or_default();
                    let instance = context.numbering.register_instance(abstract_id, overrides);
                    ActiveMirList {
                        instance,
                        definition: abstract_id,
                        kind: ListKindKey::Named(definition),
                        level,
                    }
                }
            }
            hir::ListConfig::Builtin {
                kind,
                format,
                text,
                start,
            } => {
                let unordered = format.map_or(
                    kind == hir::ListKind::Unordered,
                    hir::NumberingFormat::is_unordered,
                );
                if format.is_none() && text.is_none() {
                    let kind_key = if unordered {
                        ListKindKey::BuiltinUnordered
                    } else {
                        ListKindKey::BuiltinOrdered
                    };
                    if let Some(parent) = parent_list
                        && parent.kind == kind_key
                        && start.value() == 1
                    {
                        ActiveMirList {
                            instance: parent.instance,
                            definition: parent.definition,
                            kind: parent.kind,
                            level,
                        }
                    } else {
                        let multilevel = level > 0 || has_nested || id.is_some();
                        let levels = NumberingCatalog::builtin_levels(unordered, multilevel);
                        let abstract_id = context.numbering.register_definition(multilevel, levels);
                        let overrides = (!unordered && start.value() != 1)
                            .then(|| NumberingLevelOverride::new(level, start.value()))
                            .into_iter()
                            .collect();
                        let instance = context.numbering.register_instance(abstract_id, overrides);
                        ActiveMirList {
                            instance,
                            definition: abstract_id,
                            kind: kind_key,
                            level,
                        }
                    }
                } else {
                    let multilevel = level > 0 || has_nested || id.is_some();
                    let mut levels = NumberingCatalog::builtin_levels(unordered, multilevel);
                    let target_index = usize::from(level);
                    let base_format = levels[target_index].format();
                    let resolved_format = format
                        .map(Self::lower_numbering_format)
                        .unwrap_or(base_format);
                    let resolved_text = text.unwrap_or_else(|| resolved_format.default_text(level));
                    levels[target_index] = WordNumberingLevel::new(WordNumberingLevelParts {
                        level,
                        start: 1,
                        format: resolved_format,
                        restart: None,
                        paragraph_style: None,
                        suffix: None,
                        text: resolved_text,
                        alignment: WordNumberingAlignment::Left,
                        indentation: Some(WordNumberingIndentation::default_for_level(level)),
                    });
                    let abstract_id = context.numbering.register_definition(multilevel, levels);
                    let overrides = (!unordered && start.value() != 1)
                        .then(|| NumberingLevelOverride::new(level, start.value()))
                        .into_iter()
                        .collect();
                    let instance = context.numbering.register_instance(abstract_id, overrides);
                    ActiveMirList {
                        instance,
                        definition: abstract_id,
                        kind: ListKindKey::Custom,
                        level,
                    }
                }
            }
        };

        if let Some(list_id) = id {
            context.story_lists.insert(list_id, active);
        }

        let reference = NumberingReference::new(active.instance, NumberingLevel::new(active.level));
        let item_indent = context
            .numbering
            .level_indent(active.definition, active.level);

        for entry in entries {
            match entry {
                hir::ListEntry::Item(item) => {
                    let (body, item_origin) = item.into_parts();
                    match body {
                        hir::ListItemBody::Inline(content) => {
                            blocks.push(Block::Paragraph(Self::lower_paragraph(
                                content,
                                ParagraphProperties::numbered(reference),
                                item_origin,
                                ParagraphSyntaxOrigin::ListItem(list_syntax),
                                context,
                            )));
                        }
                        hir::ListItemBody::Blocks(item_blocks) => {
                            let mut attached = false;
                            for item_block in item_blocks {
                                let is_nested_list = matches!(item_block, hir::Block::List(_));
                                let lowered =
                                    Self::lower_flow(vec![item_block], context, Some(active));
                                for mut mir_block in lowered {
                                    if !is_nested_list
                                        && let Block::Paragraph(ref mut paragraph) = mir_block
                                    {
                                        if !attached {
                                            paragraph.set_numbering(reference);
                                            attached = true;
                                        } else if let Some(indent) = item_indent {
                                            paragraph.set_default_start_indent(indent);
                                        }
                                    } else if !attached {
                                        blocks.push(Block::Paragraph(Paragraph::new(
                                            Vec::new(),
                                            Vec::new(),
                                            ParagraphProperties::numbered(reference),
                                            item_origin,
                                            ParagraphSyntaxOrigin::ListItem(list_syntax),
                                        )));
                                        attached = true;
                                    }
                                    blocks.push(mir_block);
                                }
                            }
                        }
                    }
                }
                hir::ListEntry::SubList(sublist) => {
                    Self::lower_list(sublist, context, Some(active), blocks);
                }
            }
        }
    }

    pub(super) fn lower_named_numbering_levels(
        definition: &hir::NumberingDefinition,
        for_headings: bool,
    ) -> (bool, Vec<WordNumberingLevel>) {
        let source_levels = definition.levels();
        let multilevel = source_levels.len() > 1;
        let levels = source_levels
            .iter()
            .enumerate()
            .map(|(index, spec)| {
                let level = index as u8;
                let hir::NumberingLevelParts {
                    format,
                    text,
                    start,
                    alignment,
                    suffix,
                    indent,
                    hanging,
                    restart,
                } = spec.clone().into_parts();
                let indentation = if for_headings {
                    if indent.is_none() && hanging.is_none() {
                        None
                    } else {
                        let left =
                            indent.map_or(Twips::from_rounded(0), Self::lower_nonnegative_twips);
                        let hanging =
                            hanging.map_or(Twips::from_rounded(0), Self::lower_nonnegative_twips);
                        Some(WordNumberingIndentation::new(left, hanging))
                    }
                } else {
                    let default_left = (u32::from(level) + 1) * 720;
                    let (left, hanging) = match (indent, hanging) {
                        (Some(indent), Some(hanging)) => (
                            Self::lower_nonnegative_twips(indent),
                            Self::lower_nonnegative_twips(hanging),
                        ),
                        (Some(indent), None) => {
                            let left = Self::lower_nonnegative_twips(indent);
                            let hanging = Twips::from_rounded(360.min(left.value()));
                            (left, hanging)
                        }
                        (None, Some(hanging)) => {
                            let hanging = Self::lower_nonnegative_twips(hanging);
                            let left = Twips::from_rounded(default_left.max(hanging.value()));
                            (left, hanging)
                        }
                        (None, None) => {
                            WordNumberingIndentation::default_for_level(level).into_parts()
                        }
                    };
                    Some(WordNumberingIndentation::new(left, hanging))
                };
                WordNumberingLevel::new(WordNumberingLevelParts {
                    level,
                    start: start.value(),
                    format: Self::lower_numbering_format(format),
                    restart: restart.map(|restart| match restart {
                        hir::NumberingRestart::Never => WordNumberingRestart::Never,
                        hir::NumberingRestart::AfterLevel(target) => {
                            WordNumberingRestart::AfterLevel(target)
                        }
                    }),
                    paragraph_style: for_headings.then_some(level + 1),
                    suffix: suffix.map(|suffix| match suffix {
                        hir::NumberingSuffix::Tab => WordNumberingSuffix::Tab,
                        hir::NumberingSuffix::Space => WordNumberingSuffix::Space,
                        hir::NumberingSuffix::Nothing => WordNumberingSuffix::Nothing,
                    }),
                    text,
                    alignment: match alignment {
                        hir::NumberingAlignment::Left => WordNumberingAlignment::Left,
                        hir::NumberingAlignment::Center => WordNumberingAlignment::Center,
                        hir::NumberingAlignment::Right => WordNumberingAlignment::Right,
                    },
                    indentation,
                })
            })
            .collect();
        (multilevel, levels)
    }

    const fn lower_numbering_format(format: hir::NumberingFormat) -> WordNumberingFormat {
        match format {
            hir::NumberingFormat::Bullet => WordNumberingFormat::Bullet,
            hir::NumberingFormat::Decimal => WordNumberingFormat::Decimal,
            hir::NumberingFormat::DecimalZero => WordNumberingFormat::DecimalZero,
            hir::NumberingFormat::LowerRoman => WordNumberingFormat::LowerRoman,
            hir::NumberingFormat::UpperRoman => WordNumberingFormat::UpperRoman,
            hir::NumberingFormat::LowerLetter => WordNumberingFormat::LowerLetter,
            hir::NumberingFormat::UpperLetter => WordNumberingFormat::UpperLetter,
            hir::NumberingFormat::ChineseCounting => WordNumberingFormat::ChineseCounting,
            hir::NumberingFormat::ChineseCountingThousand => {
                WordNumberingFormat::ChineseCountingThousand
            }
            hir::NumberingFormat::ChineseLegalSimplified => {
                WordNumberingFormat::ChineseLegalSimplified
            }
            hir::NumberingFormat::IdeographTraditional => WordNumberingFormat::IdeographTraditional,
            hir::NumberingFormat::IdeographEnclosedCircle => {
                WordNumberingFormat::IdeographEnclosedCircle
            }
            hir::NumberingFormat::None => WordNumberingFormat::None,
        }
    }
}
