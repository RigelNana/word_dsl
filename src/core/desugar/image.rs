use super::*;

impl SurfaceDesugar<'_> {
    pub(super) fn lower_image(image: syntax::Image) -> Result<Image, Vec<Diagnostic>> {
        let origin = image.origin();
        let (source, source_origin, size, alt_text, alignment, keep_with_next) =
            Self::lower_image_common(image, true)?;
        Ok(Image::new(
            source,
            source_origin,
            size,
            alt_text,
            alignment,
            keep_with_next,
            origin,
        ))
    }

    pub(super) fn lower_inline_image(image: syntax::Image) -> Result<InlineImage, Vec<Diagnostic>> {
        let origin = image.origin();
        let (source, source_origin, size, alt_text, _, _) = Self::lower_image_common(image, false)?;
        Ok(InlineImage::new(
            source,
            source_origin,
            size,
            alt_text,
            origin,
        ))
    }

    #[allow(clippy::type_complexity)]
    fn lower_image_common(
        image: syntax::Image,
        allow_block_options: bool,
    ) -> Result<
        (
            String,
            SourceSpan,
            ImageSizeSpec,
            TextFragment,
            Option<ImageAlignment>,
            Option<bool>,
        ),
        Vec<Diagnostic>,
    > {
        let origin = image.origin();
        let mut source = None;
        let mut size = None;
        let mut alt = None;
        let mut alignment = None;
        let mut keep_with_next = None;
        let mut diagnostics = Vec::new();

        for argument in image.arguments() {
            let argument_origin = argument.origin();
            let Some(name_token) = argument.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed image argument has no name",
                    argument_origin,
                ));
                continue;
            };
            let name = name_token.text();
            let Some(value) = argument.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed image argument has no value",
                    argument_origin,
                ));
                continue;
            };
            let slot = match name {
                "source" => &mut source,
                "size" => &mut size,
                "alt" => &mut alt,
                "alignment" if allow_block_options => &mut alignment,
                "keep_with_next" if allow_block_options => &mut keep_with_next,
                unsupported => {
                    diagnostics.push(Diagnostic::unsupported_image_argument(
                        unsupported,
                        SourceSpan::from_range(name_token.text_range()),
                    ));
                    continue;
                }
            };
            if slot.is_some() {
                diagnostics.push(Diagnostic::duplicate_image_argument(
                    name,
                    SourceSpan::from_range(name_token.text_range()),
                ));
            } else {
                *slot = Some(value);
            }
        }

        let parsed_source = match source {
            Some(value) => match Self::lower_image_string(value, "source") {
                Ok(value) if value.0.is_empty() => {
                    diagnostics.push(Diagnostic::invalid_image_argument(
                        "source",
                        "a non-empty string",
                        value.2,
                    ));
                    None
                }
                Ok(value) => Some(value),
                Err(diagnostic) => {
                    diagnostics.push(diagnostic);
                    None
                }
            },
            None => {
                diagnostics.push(Diagnostic::missing_image_argument("source", origin));
                None
            }
        };
        let parsed_size = match size {
            Some(value) => match Self::lower_image_size(value) {
                Ok(value) => Some(value),
                Err(mut errors) => {
                    diagnostics.append(&mut errors);
                    None
                }
            },
            None => {
                diagnostics.push(Diagnostic::missing_image_argument("size", origin));
                None
            }
        };
        let parsed_alt = match alt {
            Some(value) => match Self::lower_image_string(value, "alt") {
                Ok((text, provenance, token_origin)) => {
                    Some(TextFragment::from_source(text, provenance, token_origin))
                }
                Err(diagnostic) => {
                    diagnostics.push(diagnostic);
                    None
                }
            },
            None => {
                diagnostics.push(Diagnostic::missing_image_argument("alt", origin));
                None
            }
        };
        let parsed_alignment = alignment.and_then(|value| {
            let parsed = value.dot_variant().and_then(|token| match token.text() {
                "left" => Some(ImageAlignment::Left),
                "center" => Some(ImageAlignment::Center),
                "right" => Some(ImageAlignment::Right),
                _ => None,
            });
            if parsed.is_none() {
                diagnostics.push(Diagnostic::invalid_image_argument(
                    "alignment",
                    "`.left`, `.center`, or `.right`",
                    value.origin(),
                ));
            }
            parsed
        });
        let parsed_keep_with_next = keep_with_next.and_then(|value| {
            let parsed = (!value.is_negative())
                .then(|| value.scalar_token())
                .flatten()
                .filter(|token| token.kind() == syntax::SyntaxKind::Identifier)
                .and_then(|token| match token.text() {
                    "true" => Some(true),
                    "false" => Some(false),
                    _ => None,
                });
            if parsed.is_none() {
                diagnostics.push(Diagnostic::invalid_image_argument(
                    "keep_with_next",
                    "`true` or `false`",
                    value.origin(),
                ));
            }
            parsed
        });

        match (
            parsed_source,
            parsed_size,
            parsed_alt,
            diagnostics.is_empty(),
        ) {
            (Some((source, _, source_origin)), Some(size), Some(alt_text), true) => Ok((
                source,
                source_origin,
                size,
                alt_text,
                parsed_alignment,
                parsed_keep_with_next,
            )),
            _ => Err(diagnostics),
        }
    }
    pub(super) fn lower_image_string(
        expression: syntax::Expression,
        name: &str,
    ) -> Result<(String, TextProvenance, SourceSpan), Diagnostic> {
        let origin = expression.origin();
        if expression.is_negative() || expression.list().is_some() || expression.record().is_some()
        {
            return Err(Diagnostic::invalid_image_argument(name, "a string", origin));
        }
        let Some(token) = expression.scalar_token() else {
            return Err(Diagnostic::invalid_image_argument(name, "a string", origin));
        };
        if token.kind() != syntax::SyntaxKind::StringLiteral {
            return Err(Diagnostic::invalid_image_argument(name, "a string", origin));
        }
        let token_origin = SourceSpan::from_range(token.text_range());
        let (text, provenance) = Self::decode_string_literal(token.text(), token_origin)?;
        Ok((text, provenance, token_origin))
    }
    pub(super) fn lower_image_size(
        expression: syntax::Expression,
    ) -> Result<ImageSizeSpec, Vec<Diagnostic>> {
        let origin = expression.origin();
        let Some(record) = expression.record() else {
            return Err(vec![Diagnostic::invalid_image_argument(
                "size",
                "a record with `width`, `height`, or both",
                origin,
            )]);
        };
        let mut width = None;
        let mut height = None;
        let mut diagnostics = Vec::new();
        for argument in record.arguments() {
            let argument_origin = argument.origin();
            let Some(name_token) = argument.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed image size entry has no name",
                    argument_origin,
                ));
                continue;
            };
            let name = name_token.text();
            let Some(value) = argument.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed image size entry has no value",
                    argument_origin,
                ));
                continue;
            };
            let slot = match name {
                "width" => &mut width,
                "height" => &mut height,
                unsupported => {
                    diagnostics.push(Diagnostic::unsupported_image_argument(
                        &format!("size.{unsupported}"),
                        SourceSpan::from_range(name_token.text_range()),
                    ));
                    continue;
                }
            };
            if slot.is_some() {
                diagnostics.push(Diagnostic::duplicate_image_argument(
                    &format!("size.{name}"),
                    SourceSpan::from_range(name_token.text_range()),
                ));
            } else {
                *slot = Some(value);
            }
        }
        let width = width.and_then(|value| match Self::lower_image_dimension(value, "width") {
            Ok(value) => Some(value),
            Err(diagnostic) => {
                diagnostics.push(diagnostic);
                None
            }
        });
        let height = height.and_then(|value| match Self::lower_image_dimension(value, "height") {
            Ok(value) => Some(value),
            Err(diagnostic) => {
                diagnostics.push(diagnostic);
                None
            }
        });
        if width.is_none() && height.is_none() && diagnostics.is_empty() {
            diagnostics.push(Diagnostic::invalid_image_argument(
                "size",
                "a record with `width`, `height`, or both",
                record.origin(),
            ));
        }
        if !diagnostics.is_empty() {
            return Err(diagnostics);
        }
        match (width, height) {
            (Some(width), Some(height)) => Ok(ImageSizeSpec::Exact { width, height }),
            (Some(width), None) => Ok(ImageSizeSpec::FitWidth(width)),
            (None, Some(height)) => Ok(ImageSizeSpec::FitHeight(height)),
            (None, None) => Err(diagnostics),
        }
    }
    pub(super) fn lower_image_dimension(
        expression: syntax::Expression,
        dimension: &str,
    ) -> Result<Length, Diagnostic> {
        let origin = expression.origin();
        let Some(token) = expression.scalar_token() else {
            return Err(Diagnostic::invalid_image_size(
                dimension,
                "<non-scalar>",
                origin,
            ));
        };
        let raw = token.text();
        if expression.is_negative() || token.kind() != syntax::SyntaxKind::LengthLiteral {
            let found = if expression.is_negative() {
                format!("-{raw}")
            } else {
                raw.to_owned()
            };
            return Err(Diagnostic::invalid_image_size(dimension, &found, origin));
        }
        let Some((number, unit)) = Self::split_absolute_length(raw) else {
            return Err(Diagnostic::invalid_image_size(dimension, raw, origin));
        };
        let Some((numerator, denominator)) = Self::parse_positive_decimal(number) else {
            return Err(Diagnostic::invalid_image_size(dimension, raw, origin));
        };
        if Self::length_to_emu(numerator, denominator, unit).is_none() {
            return Err(Diagnostic::invalid_image_size(dimension, raw, origin));
        }
        Ok(Length::new(numerator, denominator, unit))
    }
}
