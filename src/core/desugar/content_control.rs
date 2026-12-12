use super::*;

#[derive(Clone, Copy)]
pub(super) struct ListNesting {
    pub(super) depth: usize,
    pub(super) active_numbering: Option<NumberingId>,
    pub(super) parent_is_unordered: bool,
}

/// Desugaring state shared by every content control in the document: the
/// declared custom XML store namespace, the declared numbering definitions,
/// declared presets, the active list nesting state, the source-order content-control
/// identifier allocator, and the registry of every assigned id.
pub(super) struct ContentControlContext<'a> {
    graph: Option<&'a ModuleGraph>,
    stores: &'a IndexMap<(ModuleId, String), CustomXmlStoreId>,
    numberings: &'a NumberingCatalog,
    numbering_names: &'a IndexMap<(ModuleId, String), NumberingId>,
    presets: &'a PresetCatalog,
    caption_settings: &'a CaptionSettings,
    evaluation: &'a Evaluation,
    instance: ExpansionId,
    list_nesting: Option<ListNesting>,
    prose_style: Option<ParagraphStyleId>,
    next_ordinal: u32,
    assigned: IndexMap<u32, SourceSpan>,
}

impl<'a> ContentControlContext<'a> {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn new(
        graph: Option<&'a ModuleGraph>,
        stores: &'a IndexMap<(ModuleId, String), CustomXmlStoreId>,
        numberings: &'a NumberingCatalog,
        numbering_names: &'a IndexMap<(ModuleId, String), NumberingId>,
        presets: &'a PresetCatalog,
        caption_settings: &'a CaptionSettings,
        prose_style: Option<ParagraphStyleId>,
        evaluation: &'a Evaluation,
    ) -> Self {
        Self {
            graph,
            stores,
            numberings,
            numbering_names,
            presets,
            caption_settings,
            evaluation,
            instance: Evaluation::root_instance(),
            list_nesting: None,
            prose_style,
            next_ordinal: 0,
            assigned: IndexMap::new(),
        }
    }

    pub(super) const fn active_prose_style(&self) -> Option<ParagraphStyleId> {
        self.prose_style
    }

    pub(super) fn replace_prose_style(
        &mut self,
        prose_style: Option<ParagraphStyleId>,
    ) -> Option<ParagraphStyleId> {
        std::mem::replace(&mut self.prose_style, prose_style)
    }

    pub(super) const fn caption_settings(&self) -> &'a CaptionSettings {
        self.caption_settings
    }

    pub(super) fn current_module(&self) -> ModuleId {
        self.evaluation.module_of(self.instance)
    }

    pub(super) fn current_file_id(&self) -> u32 {
        self.current_module().raw()
    }

    pub(super) fn scope_chain(&self) -> Vec<ModuleId> {
        self.evaluation.scope_chain(self.instance)
    }

    pub(super) fn resolve_alias(&self, alias: &str) -> Option<ModuleId> {
        let graph = self.graph?;
        let scope = self.scope_chain();
        graph.resolve_alias_in_scope(&scope, alias)
    }

    pub(super) fn resolve_numbering_ref(
        &self,
        reference: &str,
        origin: SourceSpan,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Result<Option<NumberingId>, ()> {
        let stamped = origin.with_file_id(self.current_file_id());
        let parts: Vec<&str> = reference.split('.').collect();
        match parts.as_slice() {
            ["numbering", name] => {
                let scope = self.scope_chain();
                let found = scope
                    .iter()
                    .find_map(|&mod_id| self.numbering_names.get(&(mod_id, (*name).to_owned())))
                    .copied();
                if found.is_none() {
                    diagnostics.push(Diagnostic::unknown_numbering(name, stamped));
                }
                Ok(found)
            }
            [alias, "numbering", name] => {
                let Some(target_mod) = self.resolve_alias(alias) else {
                    diagnostics.push(Diagnostic::unknown_import_alias(alias, stamped));
                    return Ok(None);
                };
                let found = self
                    .numbering_names
                    .get(&(target_mod, (*name).to_owned()))
                    .copied();
                if found.is_none() {
                    diagnostics.push(Diagnostic::unknown_numbering(reference, stamped));
                }
                Ok(found)
            }
            _ => Err(()),
        }
    }

    pub(super) fn resolve_store_ref(
        &self,
        reference: &str,
        origin: SourceSpan,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<CustomXmlStoreId> {
        let stamped = origin.with_file_id(self.current_file_id());
        let parts: Vec<&str> = reference.split('.').collect();
        match parts.as_slice() {
            [name] | ["data_stores", name] => {
                let scope = self.scope_chain();
                let found = scope
                    .iter()
                    .find_map(|&mod_id| self.stores.get(&(mod_id, (*name).to_owned())))
                    .copied();
                if found.is_none() {
                    diagnostics.push(Diagnostic::unknown_data_store(reference, stamped));
                }
                found
            }
            [alias, "data_stores", name] | [alias, name] => {
                let Some(target_mod) = self.resolve_alias(alias) else {
                    diagnostics.push(Diagnostic::unknown_import_alias(alias, stamped));
                    return None;
                };
                let found = self.stores.get(&(target_mod, (*name).to_owned())).copied();
                if found.is_none() {
                    diagnostics.push(Diagnostic::unknown_data_store(reference, stamped));
                }
                found
            }
            _ => {
                diagnostics.push(Diagnostic::unknown_data_store(reference, stamped));
                None
            }
        }
    }

    pub(super) fn resolve_page_preset(
        &self,
        reference: &str,
        origin: SourceSpan,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<PageSetup> {
        let stamped = origin.with_file_id(self.current_file_id());
        let parts: Vec<&str> = reference.split('.').collect();
        match parts.as_slice() {
            ["presets", name] => {
                let scope = self.scope_chain();
                let found = scope
                    .iter()
                    .find_map(|&mod_id| self.presets.page.get(&(mod_id, (*name).to_owned())))
                    .cloned();
                if found.is_none() {
                    diagnostics.push(Diagnostic::unknown_preset(reference, "page", stamped));
                }
                found
            }
            [alias, "presets", name] | [alias, name] => {
                let Some(target_mod) = self.resolve_alias(alias) else {
                    diagnostics.push(Diagnostic::unknown_import_alias(alias, stamped));
                    return None;
                };
                let found = self
                    .presets
                    .page
                    .get(&(target_mod, (*name).to_owned()))
                    .cloned();
                if found.is_none() {
                    diagnostics.push(Diagnostic::unknown_preset(reference, "page", stamped));
                }
                found
            }
            _ => {
                diagnostics.push(Diagnostic::unknown_preset(reference, "page", stamped));
                None
            }
        }
    }

    pub(super) fn resolve_doc_grid_preset(
        &self,
        reference: &str,
        origin: SourceSpan,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<DocumentGrid> {
        let stamped = origin.with_file_id(self.current_file_id());
        let parts: Vec<&str> = reference.split('.').collect();
        match parts.as_slice() {
            ["presets", name] => {
                let scope = self.scope_chain();
                let found = scope
                    .iter()
                    .find_map(|&mod_id| self.presets.doc_grid.get(&(mod_id, (*name).to_owned())))
                    .copied();
                if found.is_none() {
                    diagnostics.push(Diagnostic::unknown_preset(reference, "doc_grid", stamped));
                }
                found
            }
            [alias, "presets", name] | [alias, name] => {
                let Some(target_mod) = self.resolve_alias(alias) else {
                    diagnostics.push(Diagnostic::unknown_import_alias(alias, stamped));
                    return None;
                };
                let found = self
                    .presets
                    .doc_grid
                    .get(&(target_mod, (*name).to_owned()))
                    .copied();
                if found.is_none() {
                    diagnostics.push(Diagnostic::unknown_preset(reference, "doc_grid", stamped));
                }
                found
            }
            _ => {
                diagnostics.push(Diagnostic::unknown_preset(reference, "doc_grid", stamped));
                None
            }
        }
    }

    pub(super) fn numbering_definition(&self, id: NumberingId) -> Option<&NumberingDefinition> {
        self.numberings.get(id)
    }

    pub(super) const fn list_nesting(&self) -> Option<ListNesting> {
        self.list_nesting
    }

    pub(super) fn replace_list_nesting(
        &mut self,
        nesting: Option<ListNesting>,
    ) -> Option<ListNesting> {
        std::mem::replace(&mut self.list_nesting, nesting)
    }

    pub(super) fn replace_instance(&mut self, instance: ExpansionId) -> ExpansionId {
        std::mem::replace(&mut self.instance, instance)
    }

    pub(super) fn expanded_blocks(&self, origin: SourceSpan) -> Option<Vec<ExpandedBlock>> {
        self.evaluation.expanded_blocks(self.instance, origin)
    }

    pub(super) fn expanded_blocks_for(
        &self,
        instance: ExpansionId,
        origin: SourceSpan,
    ) -> Option<Vec<ExpandedBlock>> {
        self.evaluation.expanded_blocks(instance, origin)
    }

    pub(super) fn expanded_list_entries(
        &self,
        origin: SourceSpan,
    ) -> Option<Vec<crate::frontend::ExpandedListEntry>> {
        self.evaluation.expanded_list_entries(self.instance, origin)
    }

    pub(super) fn expanded_table_items(
        &self,
        origin: SourceSpan,
    ) -> Option<Vec<crate::frontend::ExpandedTableItem>> {
        self.evaluation.expanded_table_items(self.instance, origin)
    }

    pub(super) fn expanded_table_row_items(
        &self,
        origin: SourceSpan,
    ) -> Option<Vec<crate::frontend::ExpandedTableRowItem>> {
        self.evaluation
            .expanded_table_row_items(self.instance, origin)
    }

    pub(super) fn expanded_inline(
        &self,
        origin: SourceSpan,
    ) -> Option<crate::frontend::ExpandedInline> {
        self.evaluation.expanded_inline(self.instance, origin)
    }

    pub(super) fn interpolation(&self, origin: SourceSpan) -> Option<(&str, TextProvenance)> {
        self.evaluation.interpolation(self.instance, origin)
    }

    pub(super) fn constructor_bool(&self, origin: SourceSpan) -> Option<bool> {
        self.evaluation.constructor_bool(self.instance, origin)
    }

    pub(super) fn constructor_string(&self, origin: SourceSpan) -> Option<&str> {
        self.evaluation.constructor_string(self.instance, origin)
    }

    /// Assigns a deterministic id: the explicit id when provided, otherwise
    /// `0x4000_0000` plus the source-order ordinal. Generated ids skip any
    /// value already assigned, so explicit and generated ids can never
    /// collide even when an explicit id falls inside the generated domain.
    /// Duplicate explicit ids are diagnosed against the first occurrence.
    pub(super) fn allocate_id(
        &mut self,
        explicit: Option<u32>,
        origin: SourceSpan,
    ) -> Result<u32, Diagnostic> {
        let ordinal = self.next_ordinal;
        self.next_ordinal += 1;
        match explicit {
            Some(id) => {
                if let Some(first) = self.assigned.get(&id).copied() {
                    Err(Diagnostic::duplicate_content_control_id(id, first))
                } else {
                    self.assigned.insert(id, origin);
                    Ok(id)
                }
            }
            None => {
                let mut candidate = 0x4000_0000 + ordinal;
                while self.assigned.contains_key(&candidate) {
                    candidate += 1;
                }
                self.assigned.insert(candidate, origin);
                Ok(candidate)
            }
        }
    }
}

impl SurfaceDesugar<'_> {
    /// Lowers every `data_store` declaration into a typed catalog plus the
    /// name-to-handle namespace used by content-control bindings. A store is
    /// registered only when its name, item id, and XML payload all lower
    /// successfully; every other failure is reported and the store is absent.
    pub(super) fn lower_data_stores(
        declarations: Vec<(ModuleId, syntax::DataStore)>,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> (
        CustomXmlCatalog,
        IndexMap<(ModuleId, String), CustomXmlStoreId>,
    ) {
        let mut catalog = CustomXmlCatalog::new();
        let mut names = IndexMap::<(ModuleId, String), CustomXmlStoreId>::new();
        let mut seen_names = IndexMap::<(ModuleId, String), ()>::new();
        let mut item_ids = IndexMap::<String, ()>::new();
        for (module_id, declaration) in declarations {
            let file_id = module_id.raw();
            let origin = declaration.origin().with_file_id(file_id);
            let Some(name_token) = declaration.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed data store has no name",
                    origin,
                ));
                continue;
            };
            let name = name_token.text().to_owned();
            let name_span = SourceSpan::from_range(name_token.text_range()).with_file_id(file_id);
            let key = (module_id, name.clone());
            if seen_names.insert(key.clone(), ()).is_some() {
                diagnostics.push(Diagnostic::duplicate_data_store(&name, name_span));
                continue;
            }

            let mut item_id = None;
            let mut xml = None;
            let mut schemas = None;
            let mut seen = IndexMap::<String, ()>::new();
            let before = diagnostics.len();
            for property in declaration.properties() {
                let property_origin = property.origin();
                let Some(property_name_token) = property.name() else {
                    diagnostics.push(Diagnostic::internal_invariant(
                        "parsed data store property has no name",
                        property_origin,
                    ));
                    continue;
                };
                let property_name = property_name_token.text();
                if seen.insert(property_name.to_owned(), ()).is_some() {
                    diagnostics.push(Diagnostic::duplicate_data_store_argument(
                        property_name,
                        property_origin,
                    ));
                    continue;
                }
                let Some(value) = property.value() else {
                    diagnostics.push(Diagnostic::internal_invariant(
                        "parsed data store property has no value",
                        property_origin,
                    ));
                    continue;
                };
                match property_name {
                    "item_id" => {
                        item_id = Self::lower_data_store_item_id(value, diagnostics);
                    }
                    "xml" => {
                        xml = Self::lower_data_store_xml(value, diagnostics);
                    }
                    "schemas" => {
                        schemas = Self::lower_data_store_schemas(value, diagnostics);
                    }
                    unsupported => diagnostics.push(Diagnostic::unsupported_data_store_argument(
                        unsupported,
                        property_origin,
                    )),
                }
            }
            if !seen.contains_key("item_id") {
                diagnostics.push(Diagnostic::missing_data_store_argument("item_id", origin));
            }
            if !seen.contains_key("xml") {
                diagnostics.push(Diagnostic::missing_data_store_argument("xml", origin));
            }
            if let Some(item_id) = &item_id
                && item_ids.insert(item_id.clone(), ()).is_some()
            {
                diagnostics.push(Diagnostic::duplicate_data_store_item_id(item_id, name_span));
            }
            ModuleGraph::stamp_diagnostics(diagnostics, before, module_id);
            let Some(item_id) = item_id else { continue };
            let Some(xml) = xml else { continue };
            let id = catalog.register(CustomXmlStore::new(
                item_id,
                xml,
                schemas.unwrap_or_default(),
                origin,
            ));
            names.insert(key, id);
        }
        (catalog, names)
    }

    fn lower_data_store_item_id(
        expression: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<String> {
        let origin = expression.origin();
        let (text, _, _) = match Self::lower_data_store_string(expression, "item_id") {
            Ok(value) => value,
            Err(error) => {
                diagnostics.push(error);
                return None;
            }
        };
        let canonical = Self::canonicalize_guid(&text);
        if canonical.is_none() {
            diagnostics.push(Diagnostic::invalid_data_store_argument(
                "item_id",
                "a GUID string in `XXXXXXXX-XXXX-XXXX-XXXX-XXXXXXXXXXXX` or `{...}` form",
                origin,
            ));
        }
        canonical
    }

    fn lower_data_store_xml(
        expression: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<String> {
        let origin = expression.origin();
        let (text, _, _) = match Self::lower_data_store_string(expression, "xml") {
            Ok(value) => value,
            Err(error) => {
                diagnostics.push(error);
                return None;
            }
        };
        if let Err(reason) = Self::validate_custom_xml(&text) {
            diagnostics.push(Diagnostic::invalid_custom_xml(reason, origin));
            return None;
        }
        Some(text)
    }

    fn lower_data_store_schemas(
        expression: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<Vec<String>> {
        const EXPECTED: &str = "a list of non-empty schema URI strings";
        let origin = expression.origin();
        let Some(list) = expression.list() else {
            diagnostics.push(Diagnostic::invalid_data_store_argument(
                "schemas", EXPECTED, origin,
            ));
            return None;
        };
        let mut schemas = Vec::new();
        let mut ok = true;
        for item in list.items() {
            let item_origin = item.origin();
            match Self::lower_data_store_string(item, "schemas") {
                Ok((text, _, _)) if !text.trim().is_empty() => schemas.push(text),
                Ok(_) => {
                    diagnostics.push(Diagnostic::invalid_data_store_argument(
                        "schemas",
                        EXPECTED,
                        item_origin,
                    ));
                    ok = false;
                }
                Err(error) => {
                    diagnostics.push(error);
                    ok = false;
                }
            }
        }
        ok.then_some(schemas)
    }

    fn lower_data_store_string(
        expression: syntax::Expression,
        name: &str,
    ) -> Result<(String, TextProvenance, SourceSpan), Diagnostic> {
        let origin = expression.origin();
        if expression.is_negative() || expression.list().is_some() || expression.record().is_some()
        {
            return Err(Diagnostic::invalid_data_store_argument(
                name, "a string", origin,
            ));
        }
        let Some(token) = expression.scalar_token() else {
            return Err(Diagnostic::invalid_data_store_argument(
                name, "a string", origin,
            ));
        };
        if token.kind() != syntax::SyntaxKind::StringLiteral {
            return Err(Diagnostic::invalid_data_store_argument(
                name, "a string", origin,
            ));
        }
        let token_origin = SourceSpan::from_range(token.text_range());
        let (text, provenance) = Self::decode_string_literal(token.text(), token_origin)?;
        Ok((text, provenance, token_origin))
    }

    /// Canonicalizes a GUID to braced uppercase form: `{XXXXXXXX-XXXX-XXXX-XXXX-XXXXXXXXXXXX}`.
    fn canonicalize_guid(raw: &str) -> Option<String> {
        let inner = raw
            .strip_prefix('{')
            .and_then(|rest| rest.strip_suffix('}'))
            .unwrap_or(raw);
        if inner.len() != 36 {
            return None;
        }
        let bytes = inner.as_bytes();
        if bytes[8] != b'-' || bytes[13] != b'-' || bytes[18] != b'-' || bytes[23] != b'-' {
            return None;
        }
        let mut canonical = String::with_capacity(38);
        canonical.push('{');
        for (index, byte) in bytes.iter().enumerate() {
            if matches!(index, 8 | 13 | 18 | 23) {
                canonical.push('-');
                continue;
            }
            let character = char::from(*byte);
            if !character.is_ascii_hexdigit() {
                return None;
            }
            canonical.push(character.to_ascii_uppercase());
        }
        canonical.push('}');
        Some(canonical)
    }

    /// Validates that `xml` is a well-formed XML document with exactly one
    /// root element: no DOCTYPE, no text outside the root, closed elements,
    /// and a declaration encoding of UTF-8 (or absent) only.
    fn validate_custom_xml(xml: &str) -> Result<(), &'static str> {
        let mut reader = quick_xml::Reader::from_str(xml);
        let mut buffer = Vec::new();
        let mut depth = 0_u32;
        let mut roots = 0_u32;
        loop {
            match reader.read_event_into(&mut buffer) {
                Ok(quick_xml::events::Event::Eof) => break,
                Ok(quick_xml::events::Event::Start(_)) => {
                    if depth == 0 {
                        roots += 1;
                    }
                    depth += 1;
                }
                Ok(quick_xml::events::Event::Empty(_)) => {
                    if depth == 0 {
                        roots += 1;
                    }
                }
                Ok(quick_xml::events::Event::End(_)) => {
                    if depth == 0 {
                        return Err("unexpected closing tag");
                    }
                    depth -= 1;
                }
                Ok(quick_xml::events::Event::Text(text)) => {
                    if depth == 0 && !text.trim().is_empty() {
                        return Err("text outside the root element");
                    }
                }
                Ok(quick_xml::events::Event::CData(text)) => {
                    if depth == 0 && !text.trim().is_empty() {
                        return Err("text outside the root element");
                    }
                }
                Ok(quick_xml::events::Event::GeneralRef(text)) => {
                    if depth == 0 && !text.trim().is_empty() {
                        return Err("text outside the root element");
                    }
                }
                Ok(quick_xml::events::Event::DocType(_)) => {
                    return Err("DOCTYPE declarations are not allowed");
                }
                Ok(quick_xml::events::Event::Decl(declaration)) => {
                    if let Some(encoding) = Self::xml_declaration_encoding(&declaration)
                        && !matches!(encoding.as_str(), "utf-8" | "utf8")
                    {
                        return Err("XML declaration encoding must be UTF-8");
                    }
                }
                Ok(_) => {}
                Err(_) => return Err("malformed XML"),
            }
            buffer.clear();
        }
        if depth != 0 {
            return Err("unclosed elements");
        }
        if roots != 1 {
            return Err("expected exactly one root element");
        }
        Ok(())
    }

    /// Extracts the `encoding` pseudo-attribute value of an XML declaration,
    /// lowercased, or `None` when no encoding is declared.
    fn xml_declaration_encoding(declaration: &str) -> Option<String> {
        let lower = declaration.to_ascii_lowercase();
        let index = lower.find("encoding")?;
        let rest = lower[index + "encoding".len()..].trim_start();
        let rest = rest.strip_prefix('=')?.trim_start();
        let quote = rest.chars().next()?;
        if quote != '"' && quote != '\'' {
            return None;
        }
        let rest = &rest[quote.len_utf8()..];
        rest.split(quote).next().map(|encoding| encoding.to_owned())
    }

    /// Lowers the property list of a block, inline, row, or cell content
    /// control into typed properties, reporting every invalid property.
    pub(super) fn lower_content_control_properties(
        implicit_kind: Option<syntax::SyntaxToken>,
        arguments: impl Iterator<Item = syntax::NamedArgument>,
        context: &mut ContentControlContext<'_>,
        origin: SourceSpan,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<ContentControlProperties> {
        let has_implicit_kind = implicit_kind.is_some();
        let mut kind = implicit_kind.and_then(|token| {
            let parsed = Self::parse_content_control_kind(token.text());
            if parsed.is_none() {
                diagnostics.push(Diagnostic::invalid_content_control_kind(
                    token.text(),
                    SourceSpan::from_range(token.text_range()),
                ));
            }
            parsed
        });
        let mut alias = None;
        let mut tag = None;
        let mut lock = None;
        let mut placeholder = None;
        let mut temporary = None;
        let mut appearance = None;
        let mut color = None;
        let mut explicit_id = None;
        let mut multiline = None;
        let mut items = None;
        let mut last_value = None;
        let mut full_date = None;
        let mut date_format = None;
        let mut language = None;
        let mut checked = None;
        let mut checked_symbol = None;
        let mut checked_font = None;
        let mut unchecked_symbol = None;
        let mut unchecked_font = None;
        let mut gallery = None;
        let mut category = None;
        let mut section_title = None;
        let mut allow_insert_delete = None;
        let mut store_name = None;
        let mut xpath = None;
        let mut prefix_mappings = None;
        let mut seen = IndexMap::<String, SourceSpan>::new();

        for argument in arguments {
            let argument_origin = argument.origin();
            let Some(name_token) = argument.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed content control argument has no name",
                    argument_origin,
                ));
                continue;
            };
            let name = name_token.text();
            if seen.insert(name.to_owned(), argument_origin).is_some() {
                diagnostics.push(Diagnostic::duplicate_content_control_property(
                    name,
                    argument_origin,
                ));
                continue;
            }
            let Some(value) = argument.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed content control argument has no value",
                    argument_origin,
                ));
                continue;
            };
            match name {
                "kind" => {
                    if has_implicit_kind {
                        diagnostics.push(Diagnostic::duplicate_content_control_property(
                            "kind",
                            argument_origin,
                        ));
                    } else {
                        kind = Self::lower_content_control_kind(value, diagnostics);
                    }
                }
                "alias" => alias = Self::lower_content_control_string(value, name, diagnostics),
                "tag" => tag = Self::lower_content_control_string(value, name, diagnostics),
                "placeholder" => {
                    placeholder = Self::lower_content_control_string(value, name, diagnostics);
                }
                "id" => {
                    explicit_id = Self::lower_content_control_id(value, diagnostics);
                }
                "lock" => {
                    lock = Self::lower_content_control_lock(value, diagnostics);
                }
                "temporary" => {
                    temporary =
                        Self::lower_content_control_boolean(value, name, context, diagnostics);
                }
                "appearance" => {
                    appearance = Self::lower_content_control_appearance(value, diagnostics);
                }
                "color" => {
                    color = Self::lower_content_control_color(value, diagnostics);
                }
                "store" => {
                    store_name = Self::lower_content_control_store_name(value, diagnostics);
                }
                "xpath" => {
                    xpath = Self::lower_content_control_string(value, name, diagnostics);
                }
                "prefix_mappings" => {
                    prefix_mappings = Self::lower_content_control_string(value, name, diagnostics);
                }
                "multiline" => {
                    multiline =
                        Self::lower_content_control_boolean(value, name, context, diagnostics);
                }
                "items" => {
                    items = Self::lower_choice_items(value, name, diagnostics);
                }
                "last_value" => {
                    last_value = Self::lower_content_control_string(value, name, diagnostics);
                }
                "full_date" => {
                    full_date = Self::lower_content_control_full_date(value, name, diagnostics);
                }
                "date_format" => {
                    date_format = Self::lower_content_control_string(value, name, diagnostics);
                }
                "language" => {
                    language = Self::lower_content_control_string(value, name, diagnostics);
                }
                "checked" => {
                    checked =
                        Self::lower_content_control_boolean(value, name, context, diagnostics);
                }
                "checked_symbol" => {
                    checked_symbol = Self::lower_checkbox_symbol(value, name, diagnostics);
                }
                "checked_font" => {
                    checked_font = Self::lower_content_control_string(value, name, diagnostics);
                }
                "unchecked_symbol" => {
                    unchecked_symbol = Self::lower_checkbox_symbol(value, name, diagnostics);
                }
                "unchecked_font" => {
                    unchecked_font = Self::lower_content_control_string(value, name, diagnostics);
                }
                "gallery" => {
                    gallery = Self::lower_content_control_string(value, name, diagnostics);
                }
                "category" => {
                    category = Self::lower_content_control_string(value, name, diagnostics);
                }
                "section_title" => {
                    section_title = Self::lower_content_control_string(value, name, diagnostics);
                }
                "allow_insert_delete" => {
                    allow_insert_delete =
                        Self::lower_content_control_boolean(value, name, context, diagnostics);
                }
                unsupported => diagnostics.push(Diagnostic::unsupported_content_control_property(
                    unsupported,
                    argument_origin,
                )),
            }
        }

        let Some(kind) = kind else {
            if !has_implicit_kind && !seen.contains_key("kind") {
                diagnostics.push(Diagnostic::missing_content_control_argument("kind", origin));
            }
            return None;
        };
        for property in [
            "multiline",
            "items",
            "last_value",
            "full_date",
            "date_format",
            "language",
            "checked",
            "checked_symbol",
            "checked_font",
            "unchecked_symbol",
            "unchecked_font",
            "gallery",
            "category",
            "section_title",
            "allow_insert_delete",
        ] {
            if let Some(&property_origin) = seen.get(property)
                && !Self::content_control_property_allowed(property, &kind)
            {
                diagnostics.push(Diagnostic::unsupported_content_control_property(
                    property,
                    property_origin,
                ));
            }
        }
        if seen.contains_key("checked_font") && !seen.contains_key("checked_symbol") {
            diagnostics.push(Diagnostic::invalid_content_control_property(
                "checked_font",
                "accompanied by `checked_symbol`",
                origin,
            ));
        }
        if seen.contains_key("unchecked_font") && !seen.contains_key("unchecked_symbol") {
            diagnostics.push(Diagnostic::invalid_content_control_property(
                "unchecked_font",
                "accompanied by `unchecked_symbol`",
                origin,
            ));
        }

        let has_store = seen.contains_key("store");
        let has_xpath = seen.contains_key("xpath");
        let has_prefix_mappings = seen.contains_key("prefix_mappings");
        let binding = if has_store != has_xpath || (has_prefix_mappings && !has_store) {
            diagnostics.push(Diagnostic::missing_data_store_binding(origin));
            None
        } else if let Some(store_name) = store_name {
            context
                .resolve_store_ref(&store_name, origin, diagnostics)
                .map(|store| DataBinding::new(store, xpath.unwrap_or_default(), prefix_mappings))
        } else {
            None
        };

        let kind = match kind {
            ContentControlKind::RichText { .. } => ContentControlKind::RichText {
                multiline: multiline.unwrap_or(false),
            },
            ContentControlKind::PlainText { .. } => ContentControlKind::PlainText {
                multiline: multiline.unwrap_or(false),
            },
            ContentControlKind::ComboBox { .. } => ContentControlKind::ComboBox {
                items: items.unwrap_or_default(),
                last_value,
            },
            ContentControlKind::DropDownList { .. } => ContentControlKind::DropDownList {
                items: items.unwrap_or_default(),
                last_value,
            },
            ContentControlKind::Date { .. } => ContentControlKind::Date {
                full_date,
                date_format,
                language,
            },
            ContentControlKind::Picture => ContentControlKind::Picture,
            ContentControlKind::Checkbox { .. } => ContentControlKind::Checkbox {
                checked,
                checked_symbol,
                checked_font,
                unchecked_symbol,
                unchecked_font,
            },
            ContentControlKind::Group => ContentControlKind::Group,
            ContentControlKind::BuildingBlock { .. } => ContentControlKind::BuildingBlock {
                gallery,
                category,
                section_title,
                allow_insert_delete,
            },
            ContentControlKind::Equation => ContentControlKind::Equation,
            ContentControlKind::Citation => ContentControlKind::Citation,
            ContentControlKind::Bibliography => ContentControlKind::Bibliography,
            ContentControlKind::RepeatingSection { .. } => ContentControlKind::RepeatingSection {
                section_title,
                allow_insert_delete,
            },
            ContentControlKind::RepeatingSectionItem => ContentControlKind::RepeatingSectionItem,
        };

        let id = match context.allocate_id(explicit_id, origin) {
            Ok(id) => id,
            Err(diagnostic) => {
                diagnostics.push(diagnostic);
                return None;
            }
        };
        Some(ContentControlProperties::new(
            id,
            kind,
            alias,
            tag,
            lock.unwrap_or(ContentControlLock::Unlocked),
            placeholder,
            temporary.unwrap_or(false),
            appearance,
            color,
            binding,
            origin,
        ))
    }

    /// Whether a kind-specific property is allowed for a content control kind.
    fn content_control_property_allowed(property: &str, kind: &ContentControlKind) -> bool {
        matches!(
            (property, kind),
            ("multiline", ContentControlKind::PlainText { .. })
                | ("items", ContentControlKind::ComboBox { .. })
                | ("items", ContentControlKind::DropDownList { .. })
                | ("last_value", ContentControlKind::ComboBox { .. })
                | ("last_value", ContentControlKind::DropDownList { .. })
                | ("full_date", ContentControlKind::Date { .. })
                | ("date_format", ContentControlKind::Date { .. })
                | ("language", ContentControlKind::Date { .. })
                | ("checked", ContentControlKind::Checkbox { .. })
                | ("checked_symbol", ContentControlKind::Checkbox { .. })
                | ("checked_font", ContentControlKind::Checkbox { .. })
                | ("unchecked_symbol", ContentControlKind::Checkbox { .. })
                | ("unchecked_font", ContentControlKind::Checkbox { .. })
                | ("gallery", ContentControlKind::BuildingBlock { .. })
                | ("category", ContentControlKind::BuildingBlock { .. })
                | ("section_title", ContentControlKind::RepeatingSection { .. })
                | (
                    "allow_insert_delete",
                    ContentControlKind::RepeatingSection { .. }
                )
        )
    }

    pub(super) fn reject_repeating_kind_in_scope(
        properties: &ContentControlProperties,
        scope: &str,
        origin: SourceSpan,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        let kind = match properties.kind() {
            ContentControlKind::RepeatingSection { .. } => Some("repeating_section"),
            ContentControlKind::RepeatingSectionItem => Some("repeating_section_item"),
            _ => None,
        };
        if let Some(kind) = kind {
            diagnostics.push(Diagnostic::content_control_kind_in_unsupported_scope(
                kind, scope, origin,
            ));
        }
    }

    fn parse_content_control_kind(name: &str) -> Option<ContentControlKind> {
        match name {
            "rich_text" => Some(ContentControlKind::RichText { multiline: false }),
            "plain_text" => Some(ContentControlKind::PlainText { multiline: false }),
            "combo_box" => Some(ContentControlKind::ComboBox {
                items: Vec::new(),
                last_value: None,
            }),
            "drop_down_list" => Some(ContentControlKind::DropDownList {
                items: Vec::new(),
                last_value: None,
            }),
            "date" => Some(ContentControlKind::Date {
                full_date: None,
                date_format: None,
                language: None,
            }),
            "picture" => Some(ContentControlKind::Picture),
            "checkbox" => Some(ContentControlKind::Checkbox {
                checked: None,
                checked_symbol: None,
                checked_font: None,
                unchecked_symbol: None,
                unchecked_font: None,
            }),
            "group" => Some(ContentControlKind::Group),
            "building_block" => Some(ContentControlKind::BuildingBlock {
                gallery: None,
                category: None,
                section_title: None,
                allow_insert_delete: None,
            }),
            "equation" => Some(ContentControlKind::Equation),
            "citation" => Some(ContentControlKind::Citation),
            "bibliography" => Some(ContentControlKind::Bibliography),
            "repeating_section" => Some(ContentControlKind::RepeatingSection {
                section_title: None,
                allow_insert_delete: None,
            }),
            "repeating_section_item" => Some(ContentControlKind::RepeatingSectionItem),
            _ => None,
        }
    }

    fn lower_content_control_kind(
        expression: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<ContentControlKind> {
        let origin = expression.origin();
        let kind = expression
            .dot_variant()
            .and_then(|token| Self::parse_content_control_kind(token.text()));
        if kind.is_none() {
            let found = if let Some(variant) = expression.dot_variant() {
                format!(".{}", variant.text())
            } else {
                expression.scalar_token().map_or_else(
                    || "<non-scalar>".to_owned(),
                    |token| token.text().to_owned(),
                )
            };
            diagnostics.push(Diagnostic::invalid_content_control_kind(&found, origin));
        }
        kind
    }

    fn lower_content_control_string(
        expression: syntax::Expression,
        name: &str,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<String> {
        let origin = expression.origin();
        if expression.is_negative() || expression.list().is_some() || expression.record().is_some()
        {
            diagnostics.push(Diagnostic::invalid_content_control_property(
                name,
                "a non-empty string",
                origin,
            ));
            return None;
        }
        let Some(token) = expression.scalar_token() else {
            diagnostics.push(Diagnostic::invalid_content_control_property(
                name,
                "a non-empty string",
                origin,
            ));
            return None;
        };
        if token.kind() != syntax::SyntaxKind::StringLiteral {
            diagnostics.push(Diagnostic::invalid_content_control_property(
                name,
                "a non-empty string",
                origin,
            ));
            return None;
        }
        let token_origin = SourceSpan::from_range(token.text_range());
        let (text, _) = match Self::decode_string_literal(token.text(), token_origin) {
            Ok(value) => value,
            Err(error) => {
                diagnostics.push(error);
                return None;
            }
        };
        if text.trim().is_empty() {
            diagnostics.push(Diagnostic::invalid_content_control_property(
                name,
                "a non-empty string",
                token_origin,
            ));
            return None;
        }
        Some(text)
    }

    fn lower_content_control_boolean(
        expression: syntax::Expression,
        name: &str,
        context: &ContentControlContext<'_>,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<bool> {
        let origin = expression.origin();
        if let Some(value) = context.constructor_bool(origin) {
            return Some(value);
        }
        if expression.is_negative() {
            diagnostics.push(Diagnostic::invalid_content_control_property(
                name,
                "`true` or `false`",
                origin,
            ));
            return None;
        }
        match expression.scalar_token().as_ref().map(|token| token.text()) {
            Some("true") => Some(true),
            Some("false") => Some(false),
            _ => {
                diagnostics.push(Diagnostic::invalid_content_control_property(
                    name,
                    "`true` or `false`",
                    origin,
                ));
                None
            }
        }
    }

    fn lower_content_control_lock(
        expression: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<ContentControlLock> {
        let origin = expression.origin();
        let lock = expression
            .dot_variant()
            .and_then(|token| match token.text() {
                "unlocked" => Some(ContentControlLock::Unlocked),
                "content" => Some(ContentControlLock::Content),
                "control" => Some(ContentControlLock::Control),
                "both" => Some(ContentControlLock::Both),
                _ => None,
            });
        if lock.is_none() {
            diagnostics.push(Diagnostic::invalid_content_control_property(
                "lock",
                "`.unlocked`, `.content`, `.control`, or `.both`",
                origin,
            ));
        }
        lock
    }

    fn lower_content_control_appearance(
        expression: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<ContentControlAppearance> {
        let origin = expression.origin();
        let appearance = expression
            .dot_variant()
            .and_then(|token| match token.text() {
                "bounding_box" => Some(ContentControlAppearance::BoundingBox),
                "tags" => Some(ContentControlAppearance::Tags),
                "hidden" => Some(ContentControlAppearance::Hidden),
                _ => None,
            });
        if appearance.is_none() {
            diagnostics.push(Diagnostic::invalid_content_control_property(
                "appearance",
                "`.bounding_box`, `.tags`, or `.hidden`",
                origin,
            ));
        }
        appearance
    }

    fn lower_content_control_color(
        expression: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<RgbColor> {
        let origin = expression.origin();
        let color = (!expression.is_negative())
            .then(|| expression.scalar_token())
            .flatten()
            .filter(|token| token.kind() == syntax::SyntaxKind::ColorLiteral)
            .and_then(|token| {
                let raw = token.text();
                (raw.len() == 7)
                    .then(|| u32::from_str_radix(&raw[1..], 16).ok())
                    .flatten()
            })
            .and_then(RgbColor::new);
        if color.is_none() {
            diagnostics.push(Diagnostic::invalid_content_control_property(
                "color",
                "a `#RRGGBB` color",
                origin,
            ));
        }
        color
    }

    fn lower_content_control_id(
        expression: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<u32> {
        let origin = expression.origin();
        let id = (!expression.is_negative())
            .then(|| expression.scalar_token())
            .flatten()
            .filter(|token| token.kind() == syntax::SyntaxKind::IntegerLiteral)
            .and_then(|token| token.text().parse::<u32>().ok())
            .filter(|value| (1..=0x3fff_ffff).contains(value));
        if id.is_none() {
            diagnostics.push(Diagnostic::invalid_content_control_property(
                "id",
                "an integer from 1 through 1073741823",
                origin,
            ));
        }
        id
    }

    fn lower_content_control_store_name(
        expression: syntax::Expression,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<String> {
        let origin = expression.origin();
        let name = if let Some(qualified) = Self::qualified_name(&expression) {
            Some(qualified)
        } else {
            (!expression.is_negative())
                .then(|| expression.scalar_token())
                .flatten()
                .filter(|token| token.kind() == syntax::SyntaxKind::Identifier)
                .map(|token| token.text().to_owned())
        };
        if name.is_none() {
            diagnostics.push(Diagnostic::invalid_content_control_property(
                "store",
                "the name of a declared `data_store`",
                origin,
            ));
        }
        name
    }

    fn lower_content_control_full_date(
        expression: syntax::Expression,
        name: &str,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<String> {
        let origin = expression.origin();
        let text = Self::lower_content_control_string(expression, name, diagnostics)?;
        if time::OffsetDateTime::parse(&text, &time::format_description::well_known::Rfc3339)
            .is_err()
        {
            diagnostics.push(Diagnostic::invalid_content_control_property(
                name,
                "an RFC 3339 timestamp string",
                origin,
            ));
            return None;
        }
        Some(text)
    }

    fn lower_checkbox_symbol(
        expression: syntax::Expression,
        name: &str,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<char> {
        let origin = expression.origin();
        let text = Self::lower_content_control_string(expression, name, diagnostics)?;
        let mut characters = text.chars();
        let Some(character) = characters.next() else {
            diagnostics.push(Diagnostic::invalid_content_control_property(
                name,
                "a single BMP character",
                origin,
            ));
            return None;
        };
        if characters.next().is_some() || (character as u32) > 0xFFFF {
            diagnostics.push(Diagnostic::invalid_content_control_property(
                name,
                "a single BMP character",
                origin,
            ));
            return None;
        }
        Some(character)
    }

    fn lower_choice_items(
        expression: syntax::Expression,
        name: &str,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<Vec<ChoiceItem>> {
        const EXPECTED: &str =
            "a list of non-empty strings or `{ display: <string>, value: <string> }` records";
        let origin = expression.origin();
        let Some(list) = expression.list() else {
            diagnostics.push(Diagnostic::invalid_content_control_property(
                name, EXPECTED, origin,
            ));
            return None;
        };
        let mut items = Vec::new();
        let mut ok = true;
        for item in list.items() {
            match Self::lower_choice_item(item, name, diagnostics) {
                Some(item) => items.push(item),
                None => ok = false,
            }
        }
        ok.then_some(items)
    }

    fn lower_choice_item(
        expression: syntax::Expression,
        name: &str,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<ChoiceItem> {
        const EXPECTED: &str = "a string or `{ display: <string>, value: <string> }` record";
        let origin = expression.origin();
        if expression.record().is_none() && !expression.is_negative() {
            if let Some(token) = expression.scalar_token()
                && token.kind() == syntax::SyntaxKind::StringLiteral
            {
                let token_origin = SourceSpan::from_range(token.text_range());
                let (text, _) = match Self::decode_string_literal(token.text(), token_origin) {
                    Ok(value) => value,
                    Err(error) => {
                        diagnostics.push(error);
                        return None;
                    }
                };
                if text.trim().is_empty() {
                    diagnostics.push(Diagnostic::invalid_content_control_property(
                        name,
                        EXPECTED,
                        token_origin,
                    ));
                    return None;
                }
                return Some(ChoiceItem::new(None, text));
            }
            diagnostics.push(Diagnostic::invalid_content_control_property(
                name, EXPECTED, origin,
            ));
            return None;
        }
        let Some(record) = expression.record() else {
            diagnostics.push(Diagnostic::invalid_content_control_property(
                name, EXPECTED, origin,
            ));
            return None;
        };
        let mut display = None;
        let mut value = None;
        let mut seen = IndexMap::<String, ()>::new();
        for field in record.arguments() {
            let field_origin = field.origin();
            let Some(field_name_token) = field.name() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed choice-item field has no name",
                    field_origin,
                ));
                continue;
            };
            let field_name = field_name_token.text();
            let qualified = format!("{name}.{field_name}");
            if seen.insert(field_name.to_owned(), ()).is_some() {
                diagnostics.push(Diagnostic::duplicate_content_control_property(
                    &qualified,
                    field_origin,
                ));
                continue;
            }
            let Some(field_value) = field.value() else {
                diagnostics.push(Diagnostic::internal_invariant(
                    "parsed choice-item field has no value",
                    field_origin,
                ));
                continue;
            };
            match field_name {
                "display" => {
                    display =
                        Self::lower_content_control_string(field_value, &qualified, diagnostics);
                }
                "value" => {
                    value =
                        Self::lower_content_control_string(field_value, &qualified, diagnostics);
                }
                _ => diagnostics.push(Diagnostic::unsupported_content_control_property(
                    &qualified,
                    field_origin,
                )),
            }
        }
        if !seen.contains_key("value") {
            diagnostics.push(Diagnostic::missing_content_control_argument(
                &format!("{name}.value"),
                origin,
            ));
            return None;
        }
        value.map(|value| ChoiceItem::new(display, value))
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn lower_block_content_control(
        control: syntax::BlockContentControl,
        style_names: StyleNames<'_>,
        content_controls: &mut ContentControlContext<'_>,
        notes: &mut NoteCatalog,
        bookmarks: &mut BookmarkCatalog,
        comments: &mut CommentCatalog,
        revisions: &mut RevisionCatalog,
        story: ContentStory,
    ) -> Result<BlockContentControl, Vec<Diagnostic>> {
        let origin = control.origin();
        let mut diagnostics = Vec::new();
        let properties = Self::lower_content_control_properties(
            control.kind_token(),
            control.arguments(),
            content_controls,
            origin,
            &mut diagnostics,
        );
        let previous_nesting = content_controls.replace_list_nesting(None);
        let blocks = Self::lower_blocks(
            control.blocks(),
            style_names,
            content_controls,
            InlineCatalogs::new(notes, bookmarks, comments, revisions),
            story,
            &mut diagnostics,
        );
        content_controls.replace_list_nesting(previous_nesting);
        match (properties, diagnostics.is_empty()) {
            (Some(properties), true) => Ok(BlockContentControl::new(properties, blocks, origin)),
            _ => Err(diagnostics),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn lower_inline_content_control(
        control: syntax::InlineContentControl,
        style_names: StyleNames<'_>,
        content_controls: &mut ContentControlContext<'_>,
        notes: &mut NoteCatalog,
        bookmarks: &mut BookmarkCatalog,
        comments: &mut CommentCatalog,
        revisions: &mut RevisionCatalog,
        story: ContentStory,
    ) -> Result<InlineContentControl, Vec<Diagnostic>> {
        let origin = control.origin();
        let mut diagnostics = Vec::new();
        let properties = Self::lower_content_control_properties(
            control.kind_token(),
            control.arguments(),
            content_controls,
            origin,
            &mut diagnostics,
        );
        if let Some(properties) = &properties {
            Self::reject_repeating_kind_in_scope(
                properties,
                "inline content",
                origin,
                &mut diagnostics,
            );
        }
        let content = match control.content() {
            Some(content) => {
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
                    Ok(content) => content,
                    Err(mut errors) => {
                        diagnostics.append(&mut errors);
                        InlineSequence::new()
                    }
                }
            }
            None => InlineSequence::new(),
        };
        match (properties, diagnostics.is_empty()) {
            (Some(properties), true) => Ok(InlineContentControl::new(properties, content, origin)),
            _ => Err(diagnostics),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_control_ids_never_collide_between_generated_and_explicit() {
        let stores = IndexMap::new();
        let numberings = NumberingCatalog::default();
        let numbering_names = IndexMap::new();
        let presets = PresetCatalog::default();
        let caption_settings = CaptionSettings::default();
        let evaluation = Evaluation::empty();
        let mut context = ContentControlContext::new(
            None,
            &stores,
            &numberings,
            &numbering_names,
            &presets,
            &caption_settings,
            None,
            &evaluation,
        );
        let origin = SourceSpan::empty(0);

        // An explicit id that happens to fall inside the generated domain is
        // assigned first; the following generated id skips it instead of
        // colliding, keeping the conflict-free invariant structural.
        let explicit = context
            .allocate_id(Some(0x4000_0000), origin)
            .expect("explicit id is assigned");
        assert_eq!(explicit, 0x4000_0000);
        let generated = context
            .allocate_id(None, origin)
            .expect("generated id is assigned");
        assert_eq!(generated, 0x4000_0001);
        let second_generated = context
            .allocate_id(None, origin)
            .expect("second generated id is assigned");
        assert_eq!(second_generated, 0x4000_0002);

        // Legal explicit ids coexist with generated ids without interference.
        let legal = context
            .allocate_id(Some(7), origin)
            .expect("legal-range explicit id is assigned");
        assert_eq!(legal, 7);
        let third_generated = context
            .allocate_id(None, origin)
            .expect("third generated id is assigned");
        assert_eq!(third_generated, 0x4000_0004);

        // A later explicit id equal to an already-assigned generated id is
        // diagnosed rather than silently duplicated.
        assert!(context.allocate_id(Some(0x4000_0001), origin).is_err());
    }
}
