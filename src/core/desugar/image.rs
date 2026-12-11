use super::*;

impl SurfaceDesugar {
    pub(super) fn lower_image(image: syntax::Image) -> Result<Image, Vec<Diagnostic>> {
        let origin = image.origin();
        let mut source = None;
        let mut size = None;
        let mut alt = None;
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

        match (
            parsed_source,
            parsed_size,
            parsed_alt,
            diagnostics.is_empty(),
        ) {
            (Some((source, _, source_origin)), Some((width, height)), Some(alt_text), true) => Ok(
                Image::new(source, source_origin, width, height, alt_text, origin),
            ),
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
    ) -> Result<(Length, Length), Vec<Diagnostic>> {
        let origin = expression.origin();
        let Some(record) = expression.record() else {
            return Err(vec![Diagnostic::invalid_image_argument(
                "size",
                "a `{ width: length, height: length }` record",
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
        let width = match width {
            Some(value) => match Self::lower_image_dimension(value, "width") {
                Ok(value) => Some(value),
                Err(diagnostic) => {
                    diagnostics.push(diagnostic);
                    None
                }
            },
            None => {
                diagnostics.push(Diagnostic::missing_image_argument(
                    "size.width",
                    record.origin(),
                ));
                None
            }
        };
        let height = match height {
            Some(value) => match Self::lower_image_dimension(value, "height") {
                Ok(value) => Some(value),
                Err(diagnostic) => {
                    diagnostics.push(diagnostic);
                    None
                }
            },
            None => {
                diagnostics.push(Diagnostic::missing_image_argument(
                    "size.height",
                    record.origin(),
                ));
                None
            }
        };
        match (width, height, diagnostics.is_empty()) {
            (Some(width), Some(height), true) => Ok((width, height)),
            _ => Err(diagnostics),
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
