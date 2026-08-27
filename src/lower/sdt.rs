use super::*;

impl MirLower {
    /// Lowers validated MIR content-control properties to the schema-ready LIR
    /// form. All DSL-level validation already happened at the MIR boundary, so
    /// this mapping cannot fail.
    pub(super) fn lower_content_control_properties(
        properties: mir::WordContentControlProperties,
    ) -> WordContentControlProperties {
        let (id, alias, tag, lock, placeholder, temporary, appearance, color, binding, kind) =
            properties.into_parts();
        WordContentControlProperties::new(
            id.value(),
            alias,
            tag,
            match lock {
                mir::WordContentControlLock::Unlocked => WordContentControlLock::Unlocked,
                mir::WordContentControlLock::Content => WordContentControlLock::Content,
                mir::WordContentControlLock::Control => WordContentControlLock::Control,
                mir::WordContentControlLock::Both => WordContentControlLock::Both,
            },
            placeholder,
            temporary,
            appearance.map(|appearance| match appearance {
                mir::WordContentControlAppearance::BoundingBox => {
                    WordContentControlAppearance::BoundingBox
                }
                mir::WordContentControlAppearance::Tags => WordContentControlAppearance::Tags,
                mir::WordContentControlAppearance::Hidden => WordContentControlAppearance::Hidden,
            }),
            color.map(|color| RgbColor::from_validated(color.value())),
            binding.map(|binding| {
                let (store, xpath, prefix_mappings) = binding.into_parts();
                WordDataBinding::new(
                    WordCustomXmlStoreHandle::from_index(store.index()),
                    xpath,
                    prefix_mappings,
                )
            }),
            Self::lower_content_control_kind(kind),
        )
    }

    fn lower_content_control_kind(kind: mir::WordContentControlKind) -> WordContentControlKind {
        match kind {
            mir::WordContentControlKind::RichText { multiline } => {
                WordContentControlKind::RichText { multiline }
            }
            mir::WordContentControlKind::PlainText { multiline } => {
                WordContentControlKind::PlainText { multiline }
            }
            mir::WordContentControlKind::ComboBox { items, last_value } => {
                WordContentControlKind::ComboBox {
                    items: items.into_iter().map(Self::lower_choice_item).collect(),
                    last_value,
                }
            }
            mir::WordContentControlKind::DropDownList { items, last_value } => {
                WordContentControlKind::DropDownList {
                    items: items.into_iter().map(Self::lower_choice_item).collect(),
                    last_value,
                }
            }
            mir::WordContentControlKind::Date {
                full_date,
                date_format,
                language,
            } => WordContentControlKind::Date {
                full_date,
                date_format,
                language,
            },
            mir::WordContentControlKind::Picture => WordContentControlKind::Picture,
            mir::WordContentControlKind::Group => WordContentControlKind::Group,
            mir::WordContentControlKind::Equation => WordContentControlKind::Equation,
            mir::WordContentControlKind::Citation => WordContentControlKind::Citation,
            mir::WordContentControlKind::Bibliography => WordContentControlKind::Bibliography,
            mir::WordContentControlKind::RepeatingSectionItem => {
                WordContentControlKind::RepeatingSectionItem
            }
            mir::WordContentControlKind::Checkbox {
                checked,
                checked_symbol,
                checked_font,
                unchecked_symbol,
                unchecked_font,
            } => WordContentControlKind::Checkbox {
                checked,
                checked_symbol,
                checked_font,
                unchecked_symbol,
                unchecked_font,
            },
            mir::WordContentControlKind::BuildingBlock {
                gallery,
                category,
                section_title,
                allow_insert_delete,
            } => WordContentControlKind::BuildingBlock {
                gallery,
                category,
                section_title,
                allow_insert_delete,
            },
            mir::WordContentControlKind::RepeatingSection {
                section_title,
                allow_insert_delete,
            } => WordContentControlKind::RepeatingSection {
                section_title,
                allow_insert_delete,
            },
        }
    }

    fn lower_choice_item(item: mir::WordChoiceItem) -> WordChoiceItem {
        let (display, value) = item.into_parts();
        WordChoiceItem::new(display, value)
    }
}
