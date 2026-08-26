use super::*;

impl SurfaceDesugar {
    pub(super) fn lower_paragraph_tabs(
        expression: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Vec<TabStop> {
        let origin = expression.origin();
        let Some(list) = expression.list() else {
            diagnostics.push(Diagnostic::invalid_paragraph_argument(
                "tabs",
                "a list of tab-stop records",
                origin,
            ));
            return Vec::new();
        };
        let mut tabs = Vec::new();
        let mut positions = IndexMap::<u32, ()>::new();
        for (index, item) in list.items().enumerate() {
            let item_origin = item.origin();
            let Some(record) = item.record() else {
                diagnostics.push(Diagnostic::invalid_paragraph_argument(
                    &format!("tabs[{index}]"),
                    "`(position: <length>, alignment: <kind>, leader: <kind>)`",
                    item_origin,
                ));
                continue;
            };
            let mut position = None;
            let mut alignment = TabAlignment::Start;
            let mut leader = TabLeader::None;
            let mut seen = IndexMap::<String, ()>::new();
            for field in record.arguments() {
                let field_origin = field.origin();
                let Some(name_token) = field.name() else {
                    diagnostics.push(Diagnostic::internal_invariant(
                        "parsed tab-stop field has no name",
                        field_origin,
                    ));
                    continue;
                };
                let name = name_token.text();
                let qualified = format!("tabs[{index}].{name}");
                if seen.insert(name.to_owned(), ()).is_some() {
                    diagnostics.push(Diagnostic::duplicate_paragraph_argument(
                        &qualified,
                        field_origin,
                    ));
                    continue;
                }
                let Some(value) = field.value() else {
                    diagnostics.push(Diagnostic::internal_invariant(
                        "parsed tab-stop field has no value",
                        field_origin,
                    ));
                    continue;
                };
                match name {
                    "position" => {
                        position = Self::lower_paragraph_length(value, &qualified, diagnostics);
                    }
                    "alignment" => {
                        if let Some(value) =
                            Self::lower_tab_alignment(value, &qualified, diagnostics)
                        {
                            alignment = value;
                        }
                    }
                    "leader" => {
                        if let Some(value) = Self::lower_tab_leader(value, &qualified, diagnostics)
                        {
                            leader = value;
                        }
                    }
                    unsupported => diagnostics.push(Diagnostic::unsupported_paragraph_argument(
                        &format!("tabs[{index}].{unsupported}"),
                        field_origin,
                    )),
                }
            }
            let Some(position) = position else {
                if !seen.contains_key("position") {
                    diagnostics.push(Diagnostic::invalid_paragraph_argument(
                        &format!("tabs[{index}].position"),
                        "a required positive absolute length",
                        item_origin,
                    ));
                }
                continue;
            };
            let position_twips = Self::validated_length_twips(position);
            if positions.insert(position_twips, ()).is_some() {
                diagnostics.push(Diagnostic::invalid_paragraph_argument(
                    &format!("tabs[{index}].position"),
                    "unique within the paragraph tab list",
                    item_origin,
                ));
                continue;
            }
            tabs.push((position_twips, TabStop::new(position, alignment, leader)));
        }
        tabs.sort_by_key(|(position, _)| *position);
        tabs.into_iter().map(|(_, tab)| tab).collect()
    }

    fn lower_tab_alignment(
        expression: syntax::Expression,
        name: &str,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<TabAlignment> {
        let identifier = Self::paragraph_identifier(&expression);
        let value = identifier.as_deref().and_then(|value| match value {
            "start" => Some(TabAlignment::Start),
            "center" => Some(TabAlignment::Center),
            "end" => Some(TabAlignment::End),
            "decimal" => Some(TabAlignment::Decimal),
            "bar" => Some(TabAlignment::Bar),
            "clear" => Some(TabAlignment::Clear),
            _ => None,
        });
        if value.is_none() {
            diagnostics.push(Diagnostic::invalid_paragraph_argument(
                name,
                "`start`, `center`, `end`, `decimal`, `bar`, or `clear`",
                expression.origin(),
            ));
        }
        value
    }

    fn lower_tab_leader(
        expression: syntax::Expression,
        name: &str,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<TabLeader> {
        let identifier = Self::paragraph_identifier(&expression);
        let value = identifier.as_deref().and_then(|value| match value {
            "none" => Some(TabLeader::None),
            "dot" => Some(TabLeader::Dot),
            "hyphen" => Some(TabLeader::Hyphen),
            "underscore" => Some(TabLeader::Underscore),
            "heavy" => Some(TabLeader::Heavy),
            "middle_dot" => Some(TabLeader::MiddleDot),
            _ => None,
        });
        if value.is_none() {
            diagnostics.push(Diagnostic::invalid_paragraph_argument(
                name,
                "`none`, `dot`, `hyphen`, `underscore`, `heavy`, or `middle_dot`",
                expression.origin(),
            ));
        }
        value
    }
}
