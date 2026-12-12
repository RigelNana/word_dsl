use crate::diagnostic::Diagnostic;
use crate::lir::{
    AbstractNumberId, AbstractNumbering, BuiltinParagraphStyle, CoreProperties, DocumentBlock,
    DocumentGrid, DocumentGridType, Emu, EmuSize, FieldRepresentation, HeaderFooterHandle,
    HeaderFooterKind, HeaderFooterPart, HeaderFooterReference, HeadingNumberingBinding,
    ImageFormat, ImageHandle, InlineImage, LanguageTag as LirLanguageTag, LineNumberRestart,
    LineNumbering, NoteReference, NumberId, NumberingInstance, NumberingLevel,
    NumberingLevelOverride, NumberingReference, OmmlBarPosition, OmmlFractionType, OmmlMatrixAlign,
    OmmlNode, OmmlRun, OmmlScript, OmmlStyle, PackagePlan, PageMargins, PageNumberFormat,
    PageNumbering, PageOrientation, PageProperties, PageSize, Paragraph, ParagraphProperties,
    ParagraphStyleReference, PercentFiftieths, RangeMarker, RgbColor, Run,
    SectionBreakKind as LirSectionBreakKind, SectionColumns, SectionProperties, SourcePackageParts,
    Table, TableCell, TableGrid, TableRow, Text, Twips, WordBaselineOffset, WordBaselinePosition,
    WordBookmark, WordBorderSize, WordBorderSpace, WordBorderStyle, WordBreak, WordBreakClear,
    WordCharSpacing, WordCharacterStyle, WordCharacterStyleId, WordCharacterStyleProperties,
    WordChoiceItem, WordColorIntent, WordComment, WordCommentId, WordComments,
    WordContentControlAppearance, WordContentControlKind, WordContentControlLock,
    WordContentControlProperties, WordCustomXmlStore, WordCustomXmlStoreHandle, WordDataBinding,
    WordDefaultLanguages, WordDocument, WordEmphasisMark, WordField, WordFitText,
    WordFontFamilyIntent, WordFontFamilyPlan, WordFontScalePercent, WordFontSize,
    WordHighlightColor, WordHyperlink, WordHyperlinkTarget, WordHyphenation, WordImage,
    WordImageAlignment, WordKerning, WordLineNumbering, WordLineSpacing, WordMath,
    WordMathAlignment, WordMathBreakBinary, WordMathBreakBinarySub, WordMathLimitLocation,
    WordMathSettings, WordNote, WordNoteId, WordNoteKind, WordNotes, WordNumbering,
    WordNumberingAlignment, WordNumberingFormat, WordNumberingIndentation, WordNumberingLevel,
    WordNumberingLevelParts, WordNumberingRestart, WordNumberingSuffix, WordOutlineLevel,
    WordParagraphAlignment, WordParagraphBorder, WordParagraphBorders, WordParagraphColor,
    WordParagraphDirection, WordParagraphFormat, WordParagraphIndentation, WordParagraphPagination,
    WordParagraphShading, WordParagraphSpacing, WordParagraphStyle, WordParagraphStyleId,
    WordParagraphStyleProperties, WordParagraphTypography, WordPunctuationCompression,
    WordReferenceMode, WordRevision, WordRevisionId, WordRevisionKind, WordSeqFormat, WordSettings,
    WordSettingsParts, WordShadingPattern, WordStyleFont, WordStyles, WordSymbol, WordTabAlignment,
    WordTabLeader, WordTabStop, WordTableAlignment, WordTableBorders, WordTableCellBorders,
    WordTableCellFormat, WordTableCellMargins, WordTableCellVerticalAlignment, WordTableDirection,
    WordTableFormat, WordTableLayout, WordTableRowFormat, WordTableRowHeight, WordTableWidth,
    WordTextAlignment, WordTextDirection, WordTheme, WordUnderlineColor, WordUnderlineStyle,
    WordVerticalMerge,
};
use crate::mir;
use crate::source::{SourceSpan, TextProvenance};

mod math;
mod paragraph;
mod sdt;
mod story;
mod text;

pub(crate) struct MirLower {
    document: mir::Document,
}

impl MirLower {
    pub(crate) const fn new(document: mir::Document) -> Self {
        Self { document }
    }

    pub(crate) fn lower(self) -> Result<PackagePlan, Vec<Diagnostic>> {
        let mir::DocumentParts {
            sections,
            stories: story_arena,
            core_properties,
            settings: document_settings,
            styles: style_catalog,
            numbering: numbering_catalog,
            images: image_catalog,
            notes: note_catalog,
            bookmarks: bookmark_catalog,
            comments: comment_catalog,
            revisions: revision_catalog,
            custom_xml: custom_xml_catalog,
            origin: document_origin,
            syntax: document_syntax,
        } = self.document.into_parts();
        let mut diagnostics = Vec::new();
        let core_properties = core_properties
            .and_then(|properties| Self::lower_core_properties(properties, &mut diagnostics));
        let (
            punctuation_compression,
            punctuation_kerning,
            east_asia_layout,
            default_tab_stop,
            latin_language,
            east_asia_language,
            math_settings,
            has_document_settings,
        ) = match document_settings {
            Some(settings) => {
                let (
                    punctuation_compression,
                    punctuation_kerning,
                    east_asia_layout,
                    default_tab_stop,
                    latin_language,
                    east_asia_language,
                    math,
                    origin,
                ) = settings.into_parts();
                let punctuation_compression = punctuation_compression.map(|value| match value {
                    mir::WordPunctuationCompression::None => WordPunctuationCompression::None,
                    mir::WordPunctuationCompression::Compress => {
                        WordPunctuationCompression::Compress
                    }
                    mir::WordPunctuationCompression::CompressAndKana => {
                        WordPunctuationCompression::CompressAndKana
                    }
                });
                let default_tab_stop =
                    default_tab_stop.map(|twips| Twips::from_validated(twips.value()));
                let latin_language = latin_language.and_then(|language| {
                    Self::lower_property_text(language.into_value(), origin, &mut diagnostics)
                });
                let east_asia_language = east_asia_language.and_then(|language| {
                    Self::lower_property_text(language.into_value(), origin, &mut diagnostics)
                });
                let math = math.map(|m| Self::lower_math_settings(m, origin, &mut diagnostics));
                (
                    punctuation_compression,
                    punctuation_kerning,
                    east_asia_layout,
                    default_tab_stop,
                    latin_language,
                    east_asia_language,
                    math,
                    true,
                )
            }
            None => (None, None, None, None, None, None, None, false),
        };
        let default_languages = (latin_language.is_some() || east_asia_language.is_some())
            .then(|| WordDefaultLanguages::new(latin_language.clone(), east_asia_language.clone()));
        let (
            includes_headings,
            heading_numbering,
            theme,
            normal_style,
            heading_styles,
            toc_styles,
            paragraph_styles,
            character_styles,
        ) = style_catalog.into_parts();
        let heading_numbering = heading_numbering.map(|binding| {
            let (instance, level_count) = binding.into_parts();
            HeadingNumberingBinding::new(
                NumberId::from_instance_index(instance.index()),
                level_count,
            )
        });
        let theme = theme.and_then(|theme| Self::lower_theme(theme, &mut diagnostics));
        const DEFAULT_HEADING_HALF_POINT_SIZES: [u16; 9] = [32, 26, 24, 22, 20, 18, 18, 18, 18];

        let normal_style = normal_style.and_then(|style| {
            let (properties, origin) = style.into_parts();
            Self::lower_style_properties(properties, None, origin, &mut diagnostics)
        });
        let normal_font_size = normal_style
            .as_ref()
            .and_then(|style| style.font().size())
            .map(WordFontSize::half_points);
        let heading_styles = heading_styles.map(|entry| {
            entry.and_then(|style| {
                let (properties, origin) = style.into_parts();
                Self::lower_style_properties(properties, normal_font_size, origin, &mut diagnostics)
            })
        });
        let heading_font_sizes = std::array::from_fn::<Option<u16>, 9, _>(|index| {
            heading_styles[index].as_ref().map_or(
                Some(DEFAULT_HEADING_HALF_POINT_SIZES[index]),
                |style| {
                    style
                        .font()
                        .size()
                        .map(WordFontSize::half_points)
                        .or(normal_font_size)
                },
            )
        });
        let toc_styles = toc_styles.map(|entry| {
            entry.and_then(|style| {
                let (properties, origin) = style.into_parts();
                Self::lower_style_properties(properties, normal_font_size, origin, &mut diagnostics)
            })
        });
        let paragraph_styles = paragraph_styles
            .into_iter()
            .filter_map(|style| Self::lower_style(style, normal_font_size, &mut diagnostics))
            .collect::<Vec<_>>();
        let character_styles = character_styles
            .into_iter()
            .filter_map(|style| Self::lower_character_style(style, &mut diagnostics))
            .collect::<Vec<_>>();
        let paragraph_style_names: Vec<String> = paragraph_styles
            .iter()
            .map(|style| style.name().to_owned())
            .collect();
        let paragraph_style_font_sizes: Vec<Option<u16>> = paragraph_styles
            .iter()
            .map(|style| {
                style
                    .properties()
                    .font()
                    .size()
                    .map(WordFontSize::half_points)
                    .or(normal_font_size)
            })
            .collect();
        let has_builtin_overrides = normal_style.is_some()
            || heading_styles.iter().any(Option::is_some)
            || toc_styles.iter().any(Option::is_some);
        let styles = (default_languages.is_some()
            || includes_headings
            || has_builtin_overrides
            || !paragraph_styles.is_empty()
            || !character_styles.is_empty())
        .then(|| {
            WordStyles::new(
                default_languages,
                includes_headings,
                heading_numbering,
                normal_style,
                heading_styles,
                toc_styles,
                paragraph_styles,
                character_styles,
            )
        });

        let bookmarks: Vec<_> = bookmark_catalog
            .into_bookmarks()
            .into_iter()
            .enumerate()
            .map(|(index, bookmark)| WordBookmark::generated(index, bookmark.origin()))
            .collect();
        let revisions: Vec<_> = revision_catalog
            .into_revisions()
            .into_iter()
            .enumerate()
            .map(|(index, revision)| {
                let (kind, author, date, revision_origin) = revision.into_parts();
                let author = Self::lower_property_text(author, revision_origin, &mut diagnostics)
                    .unwrap_or_else(Text::empty);
                let date = date.and_then(|date| {
                    Self::lower_property_text(date, revision_origin, &mut diagnostics)
                });
                WordRevision::new(
                    WordRevisionId::from_index(index),
                    match kind {
                        mir::RevisionKind::Insert => WordRevisionKind::Insert,
                        mir::RevisionKind::Delete => WordRevisionKind::Delete,
                    },
                    author,
                    date,
                )
            })
            .collect();
        let (main_story_id, stories) = story_arena.into_stories();
        let mut stories: Vec<_> = stories.into_iter().map(Some).collect();
        let mut next_drawing_id = 1_u32;
        let source_comments: Vec<_> = comment_catalog
            .into_comments()
            .into_iter()
            .map(mir::Comment::into_parts)
            .collect();
        let comment_ids: Vec<_> = (0..source_comments.len())
            .map(WordCommentId::from_index)
            .collect();
        let source_notes: Vec<_> = note_catalog
            .into_notes()
            .into_iter()
            .map(mir::Note::into_parts)
            .collect();
        let mut footnote_index = 0_usize;
        let mut endnote_index = 0_usize;
        let note_references: Vec<_> = source_notes
            .iter()
            .map(|(kind, _, _)| {
                let (kind, index) = match kind {
                    mir::NoteKind::Footnote => {
                        let index = footnote_index;
                        footnote_index += 1;
                        (WordNoteKind::Footnote, index)
                    }
                    mir::NoteKind::Endnote => {
                        let index = endnote_index;
                        endnote_index += 1;
                        (WordNoteKind::Endnote, index)
                    }
                };
                NoteReference::new(kind, WordNoteId::from_user_index(index))
            })
            .collect();
        let lower_refs = story::StoryLowerRefs {
            note_references: &note_references,
            bookmarks: &bookmarks,
            comments: &comment_ids,
            revisions: &revisions,
            paragraph_style_names: &paragraph_style_names,
            normal_font_size,
            heading_font_sizes: &heading_font_sizes,
            paragraph_style_font_sizes: &paragraph_style_font_sizes,
        };
        let mut footnote_entries = Vec::with_capacity(footnote_index);
        let mut endnote_entries = Vec::with_capacity(endnote_index);
        for ((kind, story_id, _), reference) in source_notes
            .into_iter()
            .zip(note_references.iter().copied())
        {
            let (story_kind, blocks, _) = stories[story_id.index()]
                .take()
                .expect("each MIR note story must have exactly one owner")
                .into_parts();
            debug_assert!(matches!(
                (kind, story_kind),
                (mir::NoteKind::Footnote, mir::StoryKind::Footnotes)
                    | (mir::NoteKind::Endnote, mir::StoryKind::Endnotes)
            ));
            let blocks = Self::lower_story_blocks(
                blocks,
                lower_refs,
                &mut stories,
                &mut next_drawing_id,
                &mut diagnostics,
            );
            let entry = WordNote::content(reference.note(), blocks);
            match kind {
                mir::NoteKind::Footnote => footnote_entries.push(entry),
                mir::NoteKind::Endnote => endnote_entries.push(entry),
            }
        }
        let footnotes = (!footnote_entries.is_empty())
            .then(|| WordNotes::new(WordNoteKind::Footnote, footnote_entries));
        let endnotes = (!endnote_entries.is_empty())
            .then(|| WordNotes::new(WordNoteKind::Endnote, endnote_entries));
        let mut comment_entries = Vec::with_capacity(source_comments.len());
        for ((author, story_id, comment_origin), id) in
            source_comments.into_iter().zip(comment_ids.iter().copied())
        {
            let (story_kind, blocks, _) = stories[story_id.index()]
                .take()
                .expect("each MIR comment story must have exactly one owner")
                .into_parts();
            debug_assert_eq!(story_kind, mir::StoryKind::Comments);
            let blocks = Self::lower_story_blocks(
                blocks,
                lower_refs,
                &mut stories,
                &mut next_drawing_id,
                &mut diagnostics,
            );
            let (author, initials) = author.into_parts();
            let author = Self::lower_property_text(author, comment_origin, &mut diagnostics)
                .unwrap_or_else(Text::empty);
            let initials = initials.and_then(|initials| {
                Self::lower_property_text(initials, comment_origin, &mut diagnostics)
            });
            comment_entries.push(WordComment::new(id, author, initials, blocks));
        }
        let comments = (!comment_entries.is_empty()).then(|| WordComments::new(comment_entries));
        let (main_kind, main_blocks, _) = stories[main_story_id.index()]
            .take()
            .expect("StoryArena must contain its main story")
            .into_parts();
        debug_assert_eq!(main_kind, mir::StoryKind::Main);

        let mut header_footers = Vec::new();
        let mut header_footer_by_story = vec![None; stories.len()];
        for index in 0..stories.len() {
            let Some(story) = stories[index].as_ref() else {
                continue;
            };
            let kind = story.kind();
            if !matches!(kind, mir::StoryKind::Header(_) | mir::StoryKind::Footer(_)) {
                continue;
            }
            let story = stories[index]
                .take()
                .expect("peeked header/footer story above");
            let (kind, blocks, _) = story.into_parts();
            let kind = match kind {
                mir::StoryKind::Header(_) => HeaderFooterKind::Header,
                mir::StoryKind::Footer(_) => HeaderFooterKind::Footer,
                mir::StoryKind::Main
                | mir::StoryKind::Footnotes
                | mir::StoryKind::Endnotes
                | mir::StoryKind::Comments
                | mir::StoryKind::TextBox => {
                    unreachable!("peeked header/footer story has a different kind")
                }
            };
            let mut blocks = Self::lower_story_blocks(
                blocks,
                lower_refs,
                &mut stories,
                &mut next_drawing_id,
                &mut diagnostics,
            );
            if blocks.is_empty() {
                blocks.push(DocumentBlock::Paragraph(Paragraph::from_runs(Vec::new())));
            }
            let handle = HeaderFooterHandle::from_index(header_footers.len());
            header_footer_by_story[index] = Some(handle);
            header_footers.push(HeaderFooterPart::new(kind, blocks));
        }

        let section_count = sections.len();
        let mut main_blocks = main_blocks.into_iter();
        let mut blocks = Vec::new();
        let mut final_section = None;
        let mut even_and_odd_headers = false;
        let mut effective_headers = [false; 3];
        let mut effective_footers = [false; 3];
        for (section_index, section) in sections.into_iter().enumerate() {
            let is_final = section_index + 1 == section_count;
            let (story, block_count, properties, references, _section_origin) =
                section.into_parts();
            debug_assert_eq!(story, main_story_id);
            let source_blocks: Vec<_> = main_blocks.by_ref().take(block_count).collect();
            debug_assert_eq!(source_blocks.len(), block_count);
            let mut section_blocks = Self::lower_story_blocks(
                source_blocks,
                lower_refs,
                &mut stories,
                &mut next_drawing_id,
                &mut diagnostics,
            );
            even_and_odd_headers |= references.has_even();
            let (headers, footers) = references.into_parts();
            let headers = Self::lower_header_footer_references(headers, &header_footer_by_story);
            let footers = Self::lower_header_footer_references(footers, &header_footer_by_story);
            for index in 0..3 {
                effective_headers[index] |= headers[index].is_some();
                effective_footers[index] |= footers[index].is_some();
            }
            let title_page = match properties
                .as_ref()
                .and_then(|section_properties| section_properties.different_first_page())
            {
                Some(true) => true,
                Some(false) => {
                    effective_headers[1] = false;
                    effective_footers[1] = false;
                    false
                }
                None => effective_headers[1] || effective_footers[1],
            };
            if let Some(properties) = properties {
                let properties = Self::lower_section_properties(
                    properties, headers, footers, title_page, !is_final,
                );
                if is_final {
                    final_section = Some(properties);
                } else {
                    match section_blocks.pop() {
                        Some(DocumentBlock::Paragraph(paragraph)) => {
                            section_blocks.push(DocumentBlock::Paragraph(
                                paragraph.with_section_properties(properties),
                            ));
                        }
                        Some(block) => {
                            section_blocks.push(block);
                            section_blocks.push(DocumentBlock::Paragraph(
                                Paragraph::generated_section_boundary(properties),
                            ));
                        }
                        None => section_blocks.push(DocumentBlock::Paragraph(
                            Paragraph::generated_section_boundary(properties),
                        )),
                    }
                }
            } else {
                debug_assert!(headers.iter().all(Option::is_none));
                debug_assert!(footers.iter().all(Option::is_none));
            }
            blocks.extend(section_blocks);
        }
        debug_assert!(main_blocks.next().is_none());

        let (definitions, instances) = numbering_catalog.into_parts();
        let numbering = if definitions.is_empty() {
            None
        } else {
            let definitions = definitions
                .into_iter()
                .map(|definition| {
                    let (id, multilevel, levels) = definition.into_parts();
                    let levels = levels
                        .into_iter()
                        .map(|level| {
                            let mir::WordNumberingLevelParts {
                                level,
                                start,
                                format,
                                restart,
                                paragraph_style,
                                suffix,
                                text,
                                alignment,
                                indentation,
                            } = level.into_parts();
                            WordNumberingLevel::new(WordNumberingLevelParts {
                                level,
                                start,
                                format: match format {
                                    mir::WordNumberingFormat::Bullet => WordNumberingFormat::Bullet,
                                    mir::WordNumberingFormat::Decimal => {
                                        WordNumberingFormat::Decimal
                                    }
                                    mir::WordNumberingFormat::DecimalZero => {
                                        WordNumberingFormat::DecimalZero
                                    }
                                    mir::WordNumberingFormat::LowerRoman => {
                                        WordNumberingFormat::LowerRoman
                                    }
                                    mir::WordNumberingFormat::UpperRoman => {
                                        WordNumberingFormat::UpperRoman
                                    }
                                    mir::WordNumberingFormat::LowerLetter => {
                                        WordNumberingFormat::LowerLetter
                                    }
                                    mir::WordNumberingFormat::UpperLetter => {
                                        WordNumberingFormat::UpperLetter
                                    }
                                    mir::WordNumberingFormat::ChineseCounting => {
                                        WordNumberingFormat::ChineseCounting
                                    }
                                    mir::WordNumberingFormat::ChineseCountingThousand => {
                                        WordNumberingFormat::ChineseCountingThousand
                                    }
                                    mir::WordNumberingFormat::ChineseLegalSimplified => {
                                        WordNumberingFormat::ChineseLegalSimplified
                                    }
                                    mir::WordNumberingFormat::IdeographTraditional => {
                                        WordNumberingFormat::IdeographTraditional
                                    }
                                    mir::WordNumberingFormat::IdeographEnclosedCircle => {
                                        WordNumberingFormat::IdeographEnclosedCircle
                                    }
                                    mir::WordNumberingFormat::None => WordNumberingFormat::None,
                                },
                                restart: restart.map(|restart| match restart {
                                    mir::WordNumberingRestart::Never => WordNumberingRestart::Never,
                                    mir::WordNumberingRestart::AfterLevel(target) => {
                                        WordNumberingRestart::AfterLevel(target)
                                    }
                                }),
                                paragraph_style,
                                suffix: suffix.map(|suffix| match suffix {
                                    mir::WordNumberingSuffix::Tab => WordNumberingSuffix::Tab,
                                    mir::WordNumberingSuffix::Space => WordNumberingSuffix::Space,
                                    mir::WordNumberingSuffix::Nothing => {
                                        WordNumberingSuffix::Nothing
                                    }
                                }),
                                text,
                                alignment: match alignment {
                                    mir::WordNumberingAlignment::Left => {
                                        WordNumberingAlignment::Left
                                    }
                                    mir::WordNumberingAlignment::Center => {
                                        WordNumberingAlignment::Center
                                    }
                                    mir::WordNumberingAlignment::Right => {
                                        WordNumberingAlignment::Right
                                    }
                                },
                                indentation: indentation.map(|indentation| {
                                    let (left, hanging) = indentation.into_parts();
                                    WordNumberingIndentation::new(
                                        Twips::from_validated(left.value()),
                                        Twips::from_validated(hanging.value()),
                                    )
                                }),
                            })
                        })
                        .collect();
                    AbstractNumbering::new(
                        AbstractNumberId::from_index(id.index()),
                        multilevel,
                        levels,
                    )
                })
                .collect();
            let instances = instances
                .into_iter()
                .map(|instance| {
                    let (id, definition, level_overrides) = instance.into_parts();
                    let level_overrides = level_overrides
                        .into_iter()
                        .map(|level_override| {
                            let (level, start) = level_override.into_parts();
                            NumberingLevelOverride::new(level, start)
                        })
                        .collect();
                    NumberingInstance::new(
                        NumberId::from_instance_index(id.index()),
                        AbstractNumberId::from_index(definition.index()),
                        level_overrides,
                    )
                })
                .collect();
            Some(WordNumbering::new(definitions, instances))
        };
        let images = image_catalog
            .into_resources()
            .into_iter()
            .map(|image| {
                let (format, bytes, _origin) = image.into_parts();
                let format = match format {
                    mir::ImageFormat::Png => ImageFormat::Png,
                    mir::ImageFormat::Jpeg => ImageFormat::Jpeg,
                };
                WordImage::new(format, bytes)
            })
            .collect();
        let custom_xml = custom_xml_catalog
            .into_stores()
            .into_iter()
            .map(|store| {
                let (item_id, xml, schemas, origin) = store.into_parts();
                WordCustomXmlStore::from_source(item_id, xml, schemas, origin)
            })
            .collect();
        if diagnostics.is_empty() {
            let document = WordDocument::from_blocks(blocks, final_section);
            let update_fields = document.requires_field_update()
                || header_footers
                    .iter()
                    .any(HeaderFooterPart::requires_field_update)
                || footnotes
                    .as_ref()
                    .is_some_and(WordNotes::requires_field_update)
                || endnotes
                    .as_ref()
                    .is_some_and(WordNotes::requires_field_update)
                || comments
                    .as_ref()
                    .is_some_and(WordComments::requires_field_update);
            let settings =
                (update_fields || even_and_odd_headers || has_document_settings).then(|| {
                    WordSettings::new(WordSettingsParts {
                        update_fields_on_open: update_fields,
                        even_and_odd_headers,
                        punctuation_compression,
                        punctuation_kerning,
                        east_asia_layout,
                        default_tab_stop,
                        latin_language,
                        east_asia_language,
                        math: math_settings,
                    })
                });
            Ok(PackagePlan::from_source(
                SourcePackageParts {
                    document,
                    styles,
                    theme,
                    numbering,
                    settings,
                    core_properties,
                    footnotes,
                    endnotes,
                    comments,
                    header_footers,
                    images,
                    custom_xml,
                },
                document_origin,
                document_syntax,
            ))
        } else {
            Err(diagnostics)
        }
    }

    fn lower_section_properties(
        properties: mir::SectionPropertiesPlan,
        headers: [Option<HeaderFooterReference>; 3],
        footers: [Option<HeaderFooterReference>; 3],
        title_page: bool,
        include_break: bool,
    ) -> SectionProperties {
        let (page, columns, line_numbering, page_numbering, break_type, doc_grid) =
            properties.into_parts();
        let page = page.map(|page| {
            let (size, margins, mirror_margins) = page.into_parts();
            let (width, height, orientation) = size.into_parts();
            let (top, right, bottom, left, header, footer, gutter) = margins.into_parts();
            PageProperties::new(
                PageSize::new(
                    Twips::from_validated(width.value()),
                    Twips::from_validated(height.value()),
                    orientation.map(|value| match value {
                        mir::WordPageOrientation::Portrait => PageOrientation::Portrait,
                        mir::WordPageOrientation::Landscape => PageOrientation::Landscape,
                    }),
                ),
                PageMargins::new(
                    Twips::from_validated(top.value()),
                    Twips::from_validated(right.value()),
                    Twips::from_validated(bottom.value()),
                    Twips::from_validated(left.value()),
                    Twips::from_validated(header.value()),
                    Twips::from_validated(footer.value()),
                    Twips::from_validated(gutter.value()),
                ),
                mirror_margins,
            )
        });
        let columns = columns.map(|columns| {
            let (count, spacing, separator) = columns.into_parts();
            SectionColumns::from_validated(
                count,
                spacing.map(|value| Twips::from_validated(value.value())),
                separator,
            )
        });
        let line_numbering = line_numbering.map(|line_numbering| {
            let (count_by, start, restart, distance) = line_numbering.into_parts();
            LineNumbering::from_validated(
                count_by.value(),
                start.value(),
                match restart {
                    mir::WordLineNumberRestart::Continuous => LineNumberRestart::Continuous,
                    mir::WordLineNumberRestart::Page => LineNumberRestart::Page,
                    mir::WordLineNumberRestart::Section => LineNumberRestart::Section,
                },
                distance.map(|value| Twips::from_validated(value.value())),
            )
        });
        let page_numbering = page_numbering.map(|page_numbering| {
            let (format, start) = page_numbering.into_parts();
            PageNumbering::from_validated(
                format.map(|format| match format {
                    mir::WordPageNumberFormat::Decimal => PageNumberFormat::Decimal,
                    mir::WordPageNumberFormat::UpperRoman => PageNumberFormat::UpperRoman,
                    mir::WordPageNumberFormat::LowerRoman => PageNumberFormat::LowerRoman,
                    mir::WordPageNumberFormat::UpperLetter => PageNumberFormat::UpperLetter,
                    mir::WordPageNumberFormat::LowerLetter => PageNumberFormat::LowerLetter,
                }),
                start.map(mir::WordPageNumberStart::value),
            )
        });
        let break_kind = match break_type {
            Some(mir::SectionBreakKind::NextPage) => Some(LirSectionBreakKind::NextPage),
            Some(mir::SectionBreakKind::Continuous) => Some(LirSectionBreakKind::Continuous),
            Some(mir::SectionBreakKind::EvenPage) => Some(LirSectionBreakKind::EvenPage),
            Some(mir::SectionBreakKind::OddPage) => Some(LirSectionBreakKind::OddPage),
            None => include_break.then_some(LirSectionBreakKind::NextPage),
        };
        let doc_grid = doc_grid.map(|doc_grid| {
            let (grid_type, line_pitch, char_space) = doc_grid.into_parts();
            DocumentGrid::from_validated(
                grid_type.map(|grid_type| match grid_type {
                    mir::WordDocumentGridType::Default => DocumentGridType::Default,
                    mir::WordDocumentGridType::Lines => DocumentGridType::Lines,
                    mir::WordDocumentGridType::LinesAndChars => DocumentGridType::LinesAndChars,
                    mir::WordDocumentGridType::SnapToChars => DocumentGridType::SnapToChars,
                }),
                line_pitch.map(|value| Twips::from_validated(value.value())),
                char_space,
            )
        });
        SectionProperties::new(
            headers,
            footers,
            page,
            columns,
            line_numbering,
            page_numbering,
            break_kind,
            title_page,
            doc_grid,
        )
    }

    fn lower_theme(theme: mir::WordTheme, diagnostics: &mut Vec<Diagnostic>) -> Option<WordTheme> {
        let (major, minor, primary, text, origin) = theme.into_parts();
        let major = Self::lower_property_text(major, origin, diagnostics);
        let minor = Self::lower_property_text(minor, origin, diagnostics);
        match (major, minor) {
            (Some(major), Some(minor)) => Some(WordTheme::new(
                major,
                minor,
                RgbColor::from_validated(primary.value()),
                RgbColor::from_validated(text.value()),
            )),
            _ => None,
        }
    }

    fn lower_style(
        style: mir::WordParagraphStyle,
        fallback_font_half_points: Option<u16>,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<WordParagraphStyle> {
        let (id, name, _, properties, origin) = style.into_parts();
        Self::lower_style_properties(properties, fallback_font_half_points, origin, diagnostics)
            .map(|properties| {
                WordParagraphStyle::new(
                    WordParagraphStyleId::from_validated(id.value()),
                    name,
                    properties,
                )
            })
    }

    fn lower_character_style(
        style: mir::WordCharacterStyle,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<WordCharacterStyle> {
        let (id, name, properties, origin) = style.into_parts();
        Self::lower_character_style_properties(properties, origin, diagnostics).map(|properties| {
            WordCharacterStyle::new(
                WordCharacterStyleId::from_validated(id.value()),
                name,
                properties,
            )
        })
    }

    fn lower_character_style_properties(
        properties: mir::WordCharacterStyleProperties,
        origin: SourceSpan,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<WordCharacterStyleProperties> {
        let (font, color) = properties.into_parts();
        let font = Self::lower_style_font(font, origin, diagnostics)?;
        let color = color.map(|color| match color {
            mir::WordColorIntent::Rgb(value) => {
                WordColorIntent::Rgb(RgbColor::from_validated(value.value()))
            }
            mir::WordColorIntent::ThemePrimary => WordColorIntent::ThemePrimary,
        });
        Some(WordCharacterStyleProperties::new(font, color))
    }

    fn lower_style_properties(
        properties: mir::WordParagraphStyleProperties,
        fallback_font_half_points: Option<u16>,
        origin: SourceSpan,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<WordParagraphStyleProperties> {
        let (font, color, paragraph) = properties.into_parts();
        let font = Self::lower_style_font(font, origin, diagnostics)?;
        let effective_font_half_points = font
            .size()
            .map(WordFontSize::half_points)
            .or(fallback_font_half_points);
        let color = color.map(|color| match color {
            mir::WordColorIntent::Rgb(value) => {
                WordColorIntent::Rgb(RgbColor::from_validated(value.value()))
            }
            mir::WordColorIntent::ThemePrimary => WordColorIntent::ThemePrimary,
        });
        Some(WordParagraphStyleProperties::new(
            font,
            color,
            Self::lower_paragraph_format(paragraph, effective_font_half_points),
        ))
    }

    fn lower_style_font(
        font: mir::WordStyleFont,
        origin: SourceSpan,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<WordStyleFont> {
        let (
            family,
            size,
            bold,
            italic,
            underline,
            baseline,
            strikethrough,
            emphasis_mark,
            scale,
            spacing,
            position,
            double_strikethrough,
            all_caps,
            small_caps,
            outline,
            shadow,
            emboss,
            imprint,
            hidden,
            kerning,
            underline_color,
            highlight,
            fit_text,
        ) = font.into_parts();
        let family = match family {
            Some(plan) => {
                let (ascii, high_ansi, east_asia, complex_script) = plan.into_parts();
                let ascii = Self::lower_family_intent(ascii, origin, diagnostics)?;
                let high_ansi = Self::lower_family_intent(high_ansi, origin, diagnostics)?;
                let east_asia = Self::lower_family_intent(east_asia, origin, diagnostics)?;
                let complex_script =
                    Self::lower_family_intent(complex_script, origin, diagnostics)?;
                Some(WordFontFamilyPlan::new((
                    ascii,
                    high_ansi,
                    east_asia,
                    complex_script,
                )))
            }
            None => None,
        };
        let underline = underline.map(|value| match value {
            mir::WordUnderlineStyle::None => WordUnderlineStyle::None,
            mir::WordUnderlineStyle::Single => WordUnderlineStyle::Single,
            mir::WordUnderlineStyle::Words => WordUnderlineStyle::Words,
            mir::WordUnderlineStyle::Double => WordUnderlineStyle::Double,
            mir::WordUnderlineStyle::Thick => WordUnderlineStyle::Thick,
            mir::WordUnderlineStyle::Dotted => WordUnderlineStyle::Dotted,
            mir::WordUnderlineStyle::DottedHeavy => WordUnderlineStyle::DottedHeavy,
            mir::WordUnderlineStyle::Dash => WordUnderlineStyle::Dash,
            mir::WordUnderlineStyle::DashedHeavy => WordUnderlineStyle::DashedHeavy,
            mir::WordUnderlineStyle::DashLong => WordUnderlineStyle::DashLong,
            mir::WordUnderlineStyle::DashLongHeavy => WordUnderlineStyle::DashLongHeavy,
            mir::WordUnderlineStyle::DotDash => WordUnderlineStyle::DotDash,
            mir::WordUnderlineStyle::DashDotHeavy => WordUnderlineStyle::DashDotHeavy,
            mir::WordUnderlineStyle::DotDotDash => WordUnderlineStyle::DotDotDash,
            mir::WordUnderlineStyle::DashDotDotHeavy => WordUnderlineStyle::DashDotDotHeavy,
            mir::WordUnderlineStyle::Wave => WordUnderlineStyle::Wave,
            mir::WordUnderlineStyle::WavyHeavy => WordUnderlineStyle::WavyHeavy,
            mir::WordUnderlineStyle::WavyDouble => WordUnderlineStyle::WavyDouble,
        });
        let baseline = baseline.map(|value| match value {
            mir::WordBaselinePosition::Normal => WordBaselinePosition::Normal,
            mir::WordBaselinePosition::Superscript => WordBaselinePosition::Superscript,
            mir::WordBaselinePosition::Subscript => WordBaselinePosition::Subscript,
        });
        let emphasis_mark = emphasis_mark.map(|value| match value {
            mir::WordEmphasisMark::None => WordEmphasisMark::None,
            mir::WordEmphasisMark::Dot => WordEmphasisMark::Dot,
            mir::WordEmphasisMark::Comma => WordEmphasisMark::Comma,
            mir::WordEmphasisMark::Circle => WordEmphasisMark::Circle,
            mir::WordEmphasisMark::UnderDot => WordEmphasisMark::UnderDot,
        });
        let underline_color = underline_color.map(|value| match value {
            mir::WordUnderlineColor::Auto => WordUnderlineColor::Auto,
            mir::WordUnderlineColor::Rgb(value) => {
                WordUnderlineColor::Rgb(RgbColor::from_validated(value.value()))
            }
        });
        let highlight = highlight.map(|value| match value {
            mir::WordHighlightColor::None => WordHighlightColor::None,
            mir::WordHighlightColor::Black => WordHighlightColor::Black,
            mir::WordHighlightColor::Blue => WordHighlightColor::Blue,
            mir::WordHighlightColor::Cyan => WordHighlightColor::Cyan,
            mir::WordHighlightColor::Green => WordHighlightColor::Green,
            mir::WordHighlightColor::Magenta => WordHighlightColor::Magenta,
            mir::WordHighlightColor::Red => WordHighlightColor::Red,
            mir::WordHighlightColor::Yellow => WordHighlightColor::Yellow,
            mir::WordHighlightColor::White => WordHighlightColor::White,
            mir::WordHighlightColor::DarkBlue => WordHighlightColor::DarkBlue,
            mir::WordHighlightColor::DarkCyan => WordHighlightColor::DarkCyan,
            mir::WordHighlightColor::DarkGreen => WordHighlightColor::DarkGreen,
            mir::WordHighlightColor::DarkMagenta => WordHighlightColor::DarkMagenta,
            mir::WordHighlightColor::DarkRed => WordHighlightColor::DarkRed,
            mir::WordHighlightColor::DarkYellow => WordHighlightColor::DarkYellow,
            mir::WordHighlightColor::DarkGray => WordHighlightColor::DarkGray,
            mir::WordHighlightColor::LightGray => WordHighlightColor::LightGray,
        });
        Some(WordStyleFont::new((
            family,
            size.map(|value| WordFontSize::from_validated(value.half_points())),
            bold,
            italic,
            underline,
            baseline,
            strikethrough,
            emphasis_mark,
            scale.map(|value| WordFontScalePercent::from_validated(value.percent())),
            spacing.map(|value| WordCharSpacing::from_validated(value.twips())),
            position.map(|value| WordBaselineOffset::from_validated(value.half_points())),
            double_strikethrough,
            all_caps,
            small_caps,
            outline,
            shadow,
            emboss,
            imprint,
            hidden,
            kerning.map(|value| WordKerning::from_validated(value.half_points())),
            underline_color,
            highlight,
            fit_text.map(|value| WordFitText::from_validated(value.twips(), value.id())),
        )))
    }

    fn lower_family_intent(
        intent: Option<mir::WordFontFamilyIntent>,
        origin: SourceSpan,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<Option<WordFontFamilyIntent>> {
        match intent {
            Some(mir::WordFontFamilyIntent::Literal(value)) => {
                Some(Some(WordFontFamilyIntent::Literal(
                    Self::lower_property_text(value, origin, diagnostics)?,
                )))
            }
            Some(mir::WordFontFamilyIntent::ThemeMajor) => {
                Some(Some(WordFontFamilyIntent::ThemeMajor))
            }
            Some(mir::WordFontFamilyIntent::ThemeMinor) => {
                Some(Some(WordFontFamilyIntent::ThemeMinor))
            }
            None => Some(None),
        }
    }

    fn lower_core_properties(
        properties: mir::CorePropertiesPlan,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<CoreProperties> {
        let (title, authors, language, origin) = properties.into_parts();
        let title = title.and_then(|value| Self::lower_property_text(value, origin, diagnostics));
        let authors = authors
            .into_iter()
            .filter_map(|value| Self::lower_property_text(value, origin, diagnostics))
            .collect();
        let language = language.and_then(|language| {
            Self::lower_property_text(language.into_value(), origin, diagnostics)
                .map(LirLanguageTag::from_validated)
        });
        Some(CoreProperties::new(title, authors, language))
    }

    fn lower_property_text(
        value: mir::PropertyText,
        fallback_origin: SourceSpan,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<Text> {
        let (text, provenance, origin) = value.into_parts();
        Self::lower_text(text, provenance, origin, fallback_origin, diagnostics)
    }

    fn lower_inline_image(
        drawing: mir::DrawingParagraph,
        document_property_id: u32,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<InlineImage> {
        let (resource, extent, alt_text, alignment, keep_with_next, origin) = drawing.into_parts();
        let (width, height) = extent.into_parts();
        let (alt_text, provenance, text_origin) = alt_text.into_parts();
        let alt_text = Self::lower_text(alt_text, provenance, text_origin, origin, diagnostics)?;
        let alignment = alignment.map(|alignment| match alignment {
            mir::WordImageAlignment::Left => WordImageAlignment::Left,
            mir::WordImageAlignment::Center => WordImageAlignment::Center,
            mir::WordImageAlignment::Right => WordImageAlignment::Right,
        });
        Some(InlineImage::from_source(
            ImageHandle::from_index(resource.index()),
            EmuSize::from_validated(
                Emu::from_validated(width.value()),
                Emu::from_validated(height.value()),
            ),
            alt_text,
            document_property_id,
            alignment,
            keep_with_next,
            origin,
        ))
    }

    fn lower_inline_drawing(
        drawing: mir::InlineDrawing,
        document_property_id: u32,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<InlineImage> {
        let (resource, extent, alt_text, origin) = drawing.into_parts();
        let (width, height) = extent.into_parts();
        let (alt_text, provenance, text_origin) = alt_text.into_parts();
        let alt_text = Self::lower_text(alt_text, provenance, text_origin, origin, diagnostics)?;
        Some(InlineImage::from_source(
            ImageHandle::from_index(resource.index()),
            EmuSize::from_validated(
                Emu::from_validated(width.value()),
                Emu::from_validated(height.value()),
            ),
            alt_text,
            document_property_id,
            None,
            None,
            origin,
        ))
    }

    fn lower_table(
        table: mir::Table,
        refs: story::StoryLowerRefs<'_>,
        stories: &mut [Option<mir::Story>],
        next_drawing_id: &mut u32,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Table {
        let (layout, width, grid, format, header, rows, origin) = table.into_parts();
        let (columns, _row_count, _occupancy) = grid.into_parts();
        let grid = TableGrid::from_validated(
            columns
                .into_iter()
                .map(|column| match column {
                    mir::WordTableWidth::Twips(width) => Some(Twips::from_validated(width.value())),
                    mir::WordTableWidth::Auto | mir::WordTableWidth::Percent(_) => None,
                })
                .collect(),
        );
        let layout = match layout {
            mir::WordTableLayout::Fixed => WordTableLayout::Fixed,
            mir::WordTableLayout::Autofit => WordTableLayout::Autofit,
        };
        let header = header
            .map(|row| Self::lower_table_row(row, refs, stories, next_drawing_id, diagnostics));
        let rows = rows
            .into_iter()
            .map(|row| Self::lower_table_row(row, refs, stories, next_drawing_id, diagnostics))
            .collect();
        Table::from_source(
            layout,
            Self::lower_table_width(width),
            grid,
            Self::lower_table_format(format),
            header,
            rows,
            origin,
        )
    }

    fn lower_table_width(width: mir::WordTableWidth) -> WordTableWidth {
        match width {
            mir::WordTableWidth::Auto => WordTableWidth::Auto,
            mir::WordTableWidth::Twips(width) => {
                WordTableWidth::Twips(Twips::from_validated(width.value()))
            }
            mir::WordTableWidth::Percent(width) => {
                WordTableWidth::Percent(PercentFiftieths::from_validated(width.value()))
            }
        }
    }

    fn lower_table_cell_margins(margins: mir::WordTableCellMargins) -> WordTableCellMargins {
        let (top, right, bottom, left) = margins.into_parts();
        WordTableCellMargins::new(
            top.map(|value| Twips::from_validated(value.value())),
            right.map(|value| Twips::from_validated(value.value())),
            bottom.map(|value| Twips::from_validated(value.value())),
            left.map(|value| Twips::from_validated(value.value())),
        )
    }

    fn lower_table_borders(borders: mir::WordTableBorders) -> WordTableBorders {
        let (top, left, bottom, right, inside_horizontal, inside_vertical) = borders.into_parts();
        WordTableBorders::new(
            top.map(Self::lower_paragraph_border),
            left.map(Self::lower_paragraph_border),
            bottom.map(Self::lower_paragraph_border),
            right.map(Self::lower_paragraph_border),
            inside_horizontal.map(Self::lower_paragraph_border),
            inside_vertical.map(Self::lower_paragraph_border),
        )
    }

    fn lower_table_cell_borders(borders: mir::WordTableCellBorders) -> WordTableCellBorders {
        let (
            top,
            left,
            bottom,
            right,
            inside_horizontal,
            inside_vertical,
            diagonal_down,
            diagonal_up,
        ) = borders.into_parts();
        WordTableCellBorders::new(
            top.map(Self::lower_paragraph_border),
            left.map(Self::lower_paragraph_border),
            bottom.map(Self::lower_paragraph_border),
            right.map(Self::lower_paragraph_border),
            inside_horizontal.map(Self::lower_paragraph_border),
            inside_vertical.map(Self::lower_paragraph_border),
            diagonal_down.map(Self::lower_paragraph_border),
            diagonal_up.map(Self::lower_paragraph_border),
        )
    }

    fn lower_table_format(format: mir::WordTableFormat) -> WordTableFormat {
        let (alignment, indent, direction, cell_spacing, cell_margins, borders, shading) =
            format.into_parts();
        WordTableFormat::new(
            alignment.map(|value| match value {
                mir::WordTableAlignment::Start => WordTableAlignment::Start,
                mir::WordTableAlignment::Center => WordTableAlignment::Center,
                mir::WordTableAlignment::End => WordTableAlignment::End,
            }),
            indent.map(|value| Twips::from_validated(value.value())),
            direction.map(|value| match value {
                mir::WordTableDirection::Ltr => WordTableDirection::Ltr,
                mir::WordTableDirection::Rtl => WordTableDirection::Rtl,
            }),
            cell_spacing.map(|value| Twips::from_validated(value.value())),
            cell_margins.map(Self::lower_table_cell_margins),
            Self::lower_table_borders(borders),
            shading.map(Self::lower_paragraph_shading),
        )
    }

    fn lower_table_row_format(format: mir::WordTableRowFormat) -> WordTableRowFormat {
        let (height, allow_split) = format.into_parts();
        WordTableRowFormat::new(
            height.map(|height| match height {
                mir::WordTableRowHeight::AtLeast(value) => {
                    WordTableRowHeight::AtLeast(Twips::from_validated(value.value()))
                }
                mir::WordTableRowHeight::Exact(value) => {
                    WordTableRowHeight::Exact(Twips::from_validated(value.value()))
                }
            }),
            allow_split,
        )
    }

    fn lower_table_cell_format(format: mir::WordTableCellFormat) -> WordTableCellFormat {
        let (margins, borders, shading, vertical_alignment, text_direction, wrap, fit_text) =
            format.into_parts();
        WordTableCellFormat::new(
            margins.map(Self::lower_table_cell_margins),
            Self::lower_table_cell_borders(borders),
            shading.map(Self::lower_paragraph_shading),
            vertical_alignment.map(|value| match value {
                mir::WordTableCellVerticalAlignment::Top => WordTableCellVerticalAlignment::Top,
                mir::WordTableCellVerticalAlignment::Center => {
                    WordTableCellVerticalAlignment::Center
                }
                mir::WordTableCellVerticalAlignment::Bottom => {
                    WordTableCellVerticalAlignment::Bottom
                }
            }),
            text_direction.map(|value| match value {
                mir::WordTextDirection::Horizontal => WordTextDirection::Horizontal,
                mir::WordTextDirection::Vertical => WordTextDirection::Vertical,
                mir::WordTextDirection::BottomToTop => WordTextDirection::BottomToTop,
                mir::WordTextDirection::HorizontalRotated => WordTextDirection::HorizontalRotated,
                mir::WordTextDirection::VerticalRotated => WordTextDirection::VerticalRotated,
                mir::WordTextDirection::VerticalLeftToRightRotated => {
                    WordTextDirection::VerticalLeftToRightRotated
                }
            }),
            wrap,
            fit_text,
        )
    }

    fn lower_table_row(
        row: mir::TableRow,
        refs: story::StoryLowerRefs<'_>,
        stories: &mut [Option<mir::Story>],
        next_drawing_id: &mut u32,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> TableRow {
        let (cells, format, control, origin) = row.into_parts();
        TableRow::from_source(
            cells
                .into_iter()
                .map(|cell| {
                    let (
                        width,
                        grid_span,
                        vertical_merge,
                        format,
                        cell_control,
                        blocks,
                        cell_origin,
                    ) = cell.into_parts();
                    let vertical_merge = match vertical_merge {
                        mir::WordVerticalMerge::None => WordVerticalMerge::None,
                        mir::WordVerticalMerge::Restart => WordVerticalMerge::Restart,
                        mir::WordVerticalMerge::Continue => WordVerticalMerge::Continue,
                    };
                    TableCell::from_source(
                        width.map(Self::lower_table_width),
                        grid_span,
                        vertical_merge,
                        Self::lower_table_cell_format(format),
                        cell_control.map(Self::lower_content_control_properties),
                        Self::lower_story_blocks(
                            blocks,
                            refs,
                            stories,
                            next_drawing_id,
                            diagnostics,
                        ),
                        cell_origin,
                    )
                })
                .collect(),
            Self::lower_table_row_format(format),
            control.map(Self::lower_content_control_properties),
            origin,
        )
    }
}
