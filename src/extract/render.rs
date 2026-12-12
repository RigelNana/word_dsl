use std::fmt::Write as _;

use indexmap::IndexMap;

use super::model::{
    ExtractedBorder, ExtractedBorders, ExtractedColor, ExtractedColumns, ExtractedDocGrid,
    ExtractedFont, ExtractedFontFamily, ExtractedHeaderFooter, ExtractedHeaderParagraph,
    ExtractedIndentation, ExtractedInline, ExtractedLineNumbering, ExtractedLineSpacing,
    ExtractedMathSettings, ExtractedMetadata, ExtractedPageNumbering, ExtractedPageSetup,
    ExtractedParagraphFormat, ExtractedParagraphStyle, ExtractedSection, ExtractedSettings,
    ExtractedShading, ExtractedSpacing, ExtractedStyleRefTarget, ExtractedTabStop,
    ExtractedTemplate, ExtractedTheme,
};
use super::{ExtractOptions, ExtractStats};

/// Renders an `ExtractedTemplate` into clean, idiomatic Word DSL source text.
pub(super) struct ScaffoldRenderer<'a> {
    template: &'a ExtractedTemplate,
    options: ExtractOptions,
    source_label: Option<&'a str>,
    use_chinese_sizes: bool,
    page_presets: IndexMap<ExtractedPageSetup, String>,
    grid_presets: IndexMap<ExtractedDocGrid, String>,
    out: String,
}

impl<'a> ScaffoldRenderer<'a> {
    pub(super) fn new(
        template: &'a ExtractedTemplate,
        options: ExtractOptions,
        source_label: Option<&'a str>,
    ) -> Self {
        let use_chinese_sizes = !options.no_chinese_sizes && template.uses_east_asia;
        let mut page_presets: IndexMap<ExtractedPageSetup, String> = IndexMap::new();
        let mut grid_presets: IndexMap<ExtractedDocGrid, String> = IndexMap::new();

        for section in &template.sections {
            if let Some(page) = &section.page
                && !page_presets.contains_key(page)
            {
                let name = if page_presets.is_empty() {
                    "page_default".to_owned()
                } else {
                    format!("page_{}", page_presets.len() + 1)
                };
                page_presets.insert(page.clone(), name);
            }
            if let Some(grid) = &section.doc_grid
                && !grid_presets.contains_key(grid)
            {
                let name = if grid_presets.is_empty() {
                    "grid_default".to_owned()
                } else {
                    format!("grid_{}", grid_presets.len() + 1)
                };
                grid_presets.insert(grid.clone(), name);
            }
        }

        Self {
            template,
            options,
            source_label,
            use_chinese_sizes,
            page_presets,
            grid_presets,
            out: String::with_capacity(8192),
        }
    }

    pub(super) fn render(mut self) -> (String, ExtractStats) {
        let stats = self.collect_stats();

        self.write_preamble();
        if !self.options.template_only {
            self.write_document_skeleton();
        }

        (self.out, stats)
    }

    fn collect_stats(&self) -> ExtractStats {
        let builtin_styles = usize::from(self.template.normal.is_some())
            + self
                .template
                .headings
                .iter()
                .filter(|h| h.is_some())
                .count()
            + self.template.tocs.iter().filter(|t| t.is_some()).count();
        let header_footer_regions = self
            .template
            .sections
            .iter()
            .map(|s| s.headers.len() + s.footers.len())
            .sum();
        ExtractStats {
            has_metadata: self.template.metadata.is_some(),
            has_settings: self.template.settings.is_some(),
            page_presets: self.page_presets.len(),
            doc_grid_presets: self.grid_presets.len(),
            builtin_styles,
            custom_paragraph_styles: self.template.custom_paragraphs.len(),
            custom_character_styles: self.template.custom_characters.len(),
            omitted_unused_styles: self.template.omitted_unused_styles,
            sections: self.template.sections.len(),
            original_sections: self.template.total_original_sections,
            header_footer_regions,
        }
    }

    fn write_preamble(&mut self) {
        self.out.push_str("---\n");
        if let Some(label) = self.source_label {
            let _ = writeln!(self.out, "// Extracted by `word-dsl extract` from: {label}");
        } else {
            self.out.push_str("// Extracted by `word-dsl extract`\n");
        }
        if self.options.template_only {
            self.out
                .push_str("// Template module (`--template-only`): import this file from your main `.wdsl`.\n");
        } else {
            self.out.push_str(
                "// Review styles, presets, and headers/footers below, then replace placeholder content.\n",
            );
        }
        self.out.push('\n');

        if let Some(meta) = &self.template.metadata {
            self.write_metadata(meta);
            self.out.push('\n');
        }

        if let Some(theme) = &self.template.theme
            && theme.can_emit_declaration()
        {
            self.write_theme(theme);
            self.out.push('\n');
        }

        if let Some(settings) = &self.template.settings {
            self.write_settings(settings);
            self.out.push('\n');
        }

        if !self.page_presets.is_empty() || !self.grid_presets.is_empty() {
            self.out
                .push_str("// ==========================================================\n");
            self.out.push_str("// Page & Document Grid Presets\n");
            self.out
                .push_str("// ==========================================================\n\n");
            let pages: Vec<(ExtractedPageSetup, String)> = self
                .page_presets
                .iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect();
            for (page, name) in pages {
                self.write_page_preset(&name, &page);
                self.out.push('\n');
            }
            let grids: Vec<(ExtractedDocGrid, String)> = self
                .grid_presets
                .iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect();
            for (grid, name) in grids {
                self.write_doc_grid_preset(&name, &grid);
                self.out.push('\n');
            }
        }

        let has_builtins = self.template.normal.is_some()
            || self.template.headings.iter().any(Option::is_some)
            || self.template.tocs.iter().any(Option::is_some);
        if has_builtins {
            self.out
                .push_str("// ==========================================================\n");
            self.out
                .push_str("// Built-in Word Styles (Normal / Heading1..9 / TOC1..9)\n");
            self.out
                .push_str("// ==========================================================\n\n");
            if let Some(normal) = &self.template.normal {
                self.write_paragraph_style_decl("word.styles.normal", normal, false);
                self.out.push('\n');
            }
            for (idx, heading) in self.template.headings.iter().enumerate() {
                if let Some(style) = heading {
                    let target = format!("word.styles.heading{}", idx + 1);
                    self.write_paragraph_style_decl(&target, style, false);
                    self.out.push('\n');
                }
            }
            for (idx, toc) in self.template.tocs.iter().enumerate() {
                if let Some(style) = toc {
                    let target = format!("word.styles.toc{}", idx + 1);
                    self.write_paragraph_style_decl(&target, style, false);
                    self.out.push('\n');
                }
            }
        }

        if !self.template.custom_paragraphs.is_empty() {
            self.out
                .push_str("// ==========================================================\n");
            self.out.push_str("// Paragraph Styles\n");
            self.out
                .push_str("// ==========================================================\n\n");
            for style in &self.template.custom_paragraphs {
                if style.usage_count > 0 {
                    let _ = writeln!(
                        self.out,
                        "// Word style: {} (used {}x)",
                        Self::quote_str(&style.word_name),
                        style.usage_count
                    );
                } else {
                    let _ = writeln!(
                        self.out,
                        "// Word style: {}",
                        Self::quote_str(&style.word_name)
                    );
                }
                self.write_paragraph_style_decl(&style.dsl_name, &style.style, true);
                self.out.push('\n');
            }
        }

        if !self.template.custom_characters.is_empty() {
            self.out
                .push_str("// ==========================================================\n");
            self.out.push_str("// Character Styles\n");
            self.out
                .push_str("// ==========================================================\n\n");
            for style in &self.template.custom_characters {
                if style.usage_count > 0 {
                    let _ = writeln!(
                        self.out,
                        "// Word style: {} (used {}x)",
                        Self::quote_str(&style.word_name),
                        style.usage_count
                    );
                } else {
                    let _ = writeln!(
                        self.out,
                        "// Word style: {}",
                        Self::quote_str(&style.word_name)
                    );
                }
                self.write_character_style_decl(&style.dsl_name, &style.font);
                self.out.push('\n');
            }
        }

        self.out.push_str("---\n");
    }

    fn write_metadata(&mut self, meta: &ExtractedMetadata) {
        self.out.push_str("metadata {\n");
        if let Some(title) = &meta.title {
            let _ = writeln!(self.out, "  title: {}", Self::quote_str(title));
        }
        if !meta.authors.is_empty() {
            let items: Vec<String> = meta.authors.iter().map(|a| Self::quote_str(a)).collect();
            let _ = writeln!(self.out, "  author: [{}]", items.join(", "));
        }
        if let Some(lang) = &meta.language {
            let _ = writeln!(self.out, "  language: {}", Self::quote_str(lang));
        }
        self.out.push_str("}\n");
    }

    fn write_theme(&mut self, theme: &ExtractedTheme) {
        let (Some(primary), Some(major), Some(minor)) =
            (&theme.primary_color, &theme.major_latin, &theme.minor_latin)
        else {
            return;
        };
        self.out.push_str("theme {\n");
        let _ = writeln!(self.out, "  primary: #{primary}");
        let _ = writeln!(
            self.out,
            "  fonts: {{ major: {}, minor: {} }}",
            Self::quote_str(major),
            Self::quote_str(minor)
        );
        self.out.push_str("}\n");
    }

    fn write_settings(&mut self, settings: &ExtractedSettings) {
        self.out.push_str("settings {\n");
        if let Some(comp) = settings.punctuation_compression {
            let _ = writeln!(self.out, "  punctuation_compression: .{comp}");
        }
        if let Some(kern) = settings.punctuation_kerning {
            let _ = writeln!(self.out, "  punctuation_kerning: {kern}");
        }
        if let Some(ea) = settings.east_asia_layout {
            let _ = writeln!(self.out, "  east_asia_layout: {ea}");
        }
        if let Some(tab_twips) = settings.default_tab_stop_twips {
            let _ = writeln!(
                self.out,
                "  default_tab_stop: {}",
                Self::format_twips_pt(tab_twips)
            );
        }
        if let Some(latin) = &settings.latin_language {
            let _ = writeln!(self.out, "  latin_language: {}", Self::quote_str(latin));
        }
        if let Some(ea) = &settings.east_asia_language {
            let _ = writeln!(self.out, "  east_asia_language: {}", Self::quote_str(ea));
        }
        if let Some(math) = &settings.math
            && math.has_any()
        {
            self.write_math_settings(math);
        }
        self.out.push_str("}\n");
    }

    fn write_math_settings(&mut self, math: &ExtractedMathSettings) {
        let mut fields = Vec::new();
        if let Some(font) = &math.font {
            fields.push(format!("font: {}", Self::quote_str(font)));
        }
        if let Some(val) = math.break_binary {
            fields.push(format!("break_binary: .{val}"));
        }
        if let Some(val) = math.break_binary_sub {
            fields.push(format!("break_binary_sub: .{val}"));
        }
        if let Some(val) = math.small_frac {
            fields.push(format!("small_frac: {val}"));
        }
        if let Some(val) = math.display_defaults {
            fields.push(format!("display_defaults: {val}"));
        }
        if let Some(val) = math.left_margin_twips {
            fields.push(format!("left_margin: {}", Self::format_twips_pt(val)));
        }
        if let Some(val) = math.right_margin_twips {
            fields.push(format!("right_margin: {}", Self::format_twips_pt(val)));
        }
        if let Some(val) = math.default_alignment {
            fields.push(format!("default_alignment: .{val}"));
        }
        if let Some(val) = math.wrap_indent_twips {
            fields.push(format!("wrap_indent: {}", Self::format_twips_pt(val)));
        }
        if let Some(val) = math.integral_limits {
            fields.push(format!("integral_limits: .{val}"));
        }
        if let Some(val) = math.nary_limits {
            fields.push(format!("nary_limits: .{val}"));
        }
        if !fields.is_empty() {
            let _ = writeln!(self.out, "  math: {{ {} }}", fields.join(", "));
        }
    }

    fn write_page_preset(&mut self, name: &str, page: &ExtractedPageSetup) {
        let _ = writeln!(self.out, "preset {name}: page {{");
        let (size_expr, implied_orient) =
            Self::format_page_size(page.width_twips, page.height_twips);
        let _ = writeln!(self.out, "  size: {size_expr}");
        let orient = page.orientation.or(implied_orient);
        if let Some(orient) = orient
            && (orient == "landscape" || page.orientation.is_some())
        {
            let _ = writeln!(self.out, "  orientation: .{orient}");
        }
        if page.margin_top_twips == page.margin_right_twips
            && page.margin_right_twips == page.margin_bottom_twips
            && page.margin_bottom_twips == page.margin_left_twips
        {
            let _ = writeln!(
                self.out,
                "  margin: {}",
                Self::format_twips_page(page.margin_top_twips)
            );
        } else {
            let _ = writeln!(
                self.out,
                "  margin: {{ top: {}, right: {}, bottom: {}, left: {} }}",
                Self::format_twips_page(page.margin_top_twips),
                Self::format_twips_page(page.margin_right_twips),
                Self::format_twips_page(page.margin_bottom_twips),
                Self::format_twips_page(page.margin_left_twips),
            );
        }
        if page.header_distance_twips != 720 {
            let _ = writeln!(
                self.out,
                "  header_distance: {}",
                Self::format_twips_page(page.header_distance_twips)
            );
        }
        if page.footer_distance_twips != 720 {
            let _ = writeln!(
                self.out,
                "  footer_distance: {}",
                Self::format_twips_page(page.footer_distance_twips)
            );
        }
        if page.gutter_twips != 0 {
            let _ = writeln!(
                self.out,
                "  gutter: {}",
                Self::format_twips_page(page.gutter_twips)
            );
        }
        if let Some(mirror) = page.mirror_margins {
            let _ = writeln!(self.out, "  mirror_margins: {mirror}");
        }
        self.out.push_str("}\n");
    }

    fn write_doc_grid_preset(&mut self, name: &str, grid: &ExtractedDocGrid) {
        let _ = writeln!(self.out, "preset {name}: doc_grid {{");
        if let Some(grid_type) = grid.grid_type {
            let _ = writeln!(self.out, "  type: .{grid_type}");
        }
        if let Some(pitch) = grid.line_pitch_twips {
            let _ = writeln!(self.out, "  line_pitch: {}", Self::format_twips_pt(pitch));
        }
        if let Some(char_space) = grid.char_space {
            let _ = writeln!(self.out, "  char_space: {char_space}");
        }
        self.out.push_str("}\n");
    }

    fn write_paragraph_style_decl(
        &mut self,
        name: &str,
        style: &ExtractedParagraphStyle,
        include_based_on: bool,
    ) {
        let _ = writeln!(self.out, "style {name}: paragraph {{");
        if include_based_on {
            self.out.push_str("  based_on: word.styles.normal\n");
        }
        if style.font.has_font_block_fields() {
            let _ = writeln!(self.out, "  font: {}", self.format_font_record(&style.font));
        }
        if let Some(rgb) = &style.font.color_rgb {
            let _ = writeln!(self.out, "  color: #{rgb}");
        }
        for line in self.format_paragraph_format_entries(&style.paragraph) {
            let _ = writeln!(self.out, "  {line}");
        }
        self.out.push_str("}\n");
    }

    fn write_character_style_decl(&mut self, name: &str, font: &ExtractedFont) {
        let _ = writeln!(self.out, "style {name}: character {{");
        if font.has_font_block_fields() {
            let _ = writeln!(self.out, "  font: {}", self.format_font_record(font));
        }
        if let Some(rgb) = &font.color_rgb {
            let _ = writeln!(self.out, "  color: #{rgb}");
        }
        self.out.push_str("}\n");
    }

    fn format_font_record(&self, font: &ExtractedFont) -> String {
        let mut fields = Vec::new();
        if let Some(family) = &font.family
            && !family.is_empty()
        {
            fields.push(format!("family: {}", Self::format_font_family(family)));
        }
        if let Some(hp) = font.size_half_points {
            fields.push(format!(
                "size: {}",
                Self::format_half_points(hp, self.use_chinese_sizes)
            ));
        }
        if let Some(v) = font.bold {
            fields.push(format!("bold: {v}"));
        }
        if let Some(v) = font.italic {
            fields.push(format!("italic: {v}"));
        }
        if let Some(u) = font.underline {
            fields.push(format!("underline: .{u}"));
        }
        if let Some(uc) = &font.underline_color {
            fields.push(format!("underline_color: {}", Self::format_color(uc)));
        }
        if let Some(b) = font.baseline {
            fields.push(format!("baseline: .{b}"));
        }
        if let Some(v) = font.strikethrough {
            fields.push(format!("strikethrough: {v}"));
        }
        if let Some(v) = font.double_strikethrough {
            fields.push(format!("double_strikethrough: {v}"));
        }
        if let Some(em) = font.emphasis_mark {
            fields.push(format!("emphasis_mark: .{em}"));
        }
        if let Some(scale) = font.scale_percent {
            fields.push(format!("scale: {scale}%"));
        }
        if let Some(sp) = font.spacing_twips {
            fields.push(format!(
                "spacing: {}",
                Self::format_signed_twips_pt(i32::from(sp))
            ));
        }
        if let Some(pos) = font.position_half_points {
            fields.push(format!(
                "position: {}",
                Self::format_signed_half_points(pos)
            ));
        }
        if let Some(v) = font.all_caps {
            fields.push(format!("all_caps: {v}"));
        }
        if let Some(v) = font.small_caps {
            fields.push(format!("small_caps: {v}"));
        }
        if let Some(v) = font.outline {
            fields.push(format!("outline: {v}"));
        }
        if let Some(v) = font.shadow {
            fields.push(format!("shadow: {v}"));
        }
        if let Some(v) = font.emboss {
            fields.push(format!("emboss: {v}"));
        }
        if let Some(v) = font.imprint {
            fields.push(format!("imprint: {v}"));
        }
        if let Some(v) = font.hidden {
            fields.push(format!("hidden: {v}"));
        }
        if let Some(kern) = font.kerning_half_points {
            fields.push(format!(
                "kerning: {}",
                Self::format_half_points(kern, false)
            ));
        }
        if let Some(hl) = font.highlight {
            fields.push(format!("highlight: .{hl}"));
        }
        if let Some(fit) = font.fit_width_twips {
            fields.push(format!("fit_width: {}", Self::format_twips_pt(fit)));
        }
        format!("{{ {} }}", fields.join(", "))
    }

    fn format_font_family(family: &ExtractedFontFamily) -> String {
        if let (Some(a), Some(h), Some(e), Some(c)) = (
            &family.ascii,
            &family.high_ansi,
            &family.east_asia,
            &family.complex_script,
        ) && a == h
            && h == e
            && e == c
        {
            return Self::quote_str(a);
        }
        let mut slots = Vec::new();
        if let Some(v) = &family.ascii {
            slots.push(format!("ascii: {}", Self::quote_str(v)));
        }
        if let Some(v) = &family.high_ansi {
            slots.push(format!("high_ansi: {}", Self::quote_str(v)));
        }
        if let Some(v) = &family.east_asia {
            slots.push(format!("east_asia: {}", Self::quote_str(v)));
        }
        if let Some(v) = &family.complex_script {
            slots.push(format!("complex_script: {}", Self::quote_str(v)));
        }
        format!("{{ {} }}", slots.join(", "))
    }

    fn format_paragraph_format_entries(&self, fmt: &ExtractedParagraphFormat) -> Vec<String> {
        let mut entries = Vec::new();
        if let Some(v) = fmt.alignment {
            entries.push(format!("alignment: .{v}"));
        }
        if let Some(v) = fmt.direction {
            entries.push(format!("direction: .{v}"));
        }
        if let Some(v) = fmt.text_direction {
            entries.push(format!("text_direction: .{v}"));
        }
        if let Some(lvl) = fmt.outline_level {
            if lvl == 0 {
                entries.push("outline_level: .body".to_owned());
            } else {
                entries.push(format!("outline_level: {lvl}"));
            }
        }
        if !fmt.indentation.is_empty() {
            entries.push(format!(
                "indentation: {}",
                Self::format_indentation(&fmt.indentation)
            ));
        }
        if !fmt.spacing.is_empty() {
            entries.push(format!("spacing: {}", Self::format_spacing(&fmt.spacing)));
        }
        if let Some(v) = fmt.keep_with_next {
            entries.push(format!("keep_with_next: {v}"));
        }
        if let Some(v) = fmt.keep_together {
            entries.push(format!("keep_together: {v}"));
        }
        if let Some(v) = fmt.widow_control {
            entries.push(format!("widow_control: {v}"));
        }
        if let Some(v) = fmt.page_break_before {
            entries.push(format!("page_break_before: {v}"));
        }
        if let Some(v) = fmt.snap_to_grid {
            entries.push(format!("snap_to_grid: {v}"));
        }
        if let Some(v) = fmt.line_numbering {
            entries.push(format!("line_numbering: .{v}"));
        }
        if let Some(v) = fmt.hyphenation {
            entries.push(format!("hyphenation: .{v}"));
        }
        if let Some(v) = fmt.auto_space_latin_asian {
            entries.push(format!("auto_space_latin_asian: {v}"));
        }
        if let Some(v) = fmt.auto_space_asian_numbers {
            entries.push(format!("auto_space_asian_numbers: {v}"));
        }
        if let Some(v) = fmt.kinsoku {
            entries.push(format!("kinsoku: {v}"));
        }
        if let Some(v) = fmt.overflow_punctuation {
            entries.push(format!("overflow_punctuation: {v}"));
        }
        if let Some(v) = fmt.top_line_punctuation {
            entries.push(format!("top_line_punctuation: {v}"));
        }
        if let Some(v) = fmt.word_wrap {
            entries.push(format!("word_wrap: {v}"));
        }
        if let Some(v) = fmt.adjust_right_indent {
            entries.push(format!("adjust_right_indent: {v}"));
        }
        if let Some(v) = fmt.contextual_spacing {
            entries.push(format!("contextual_spacing: {v}"));
        }
        if let Some(v) = fmt.text_alignment {
            entries.push(format!("text_alignment: .{v}"));
        }
        if !fmt.borders.is_empty() {
            entries.push(format!("borders: {}", Self::format_borders(&fmt.borders)));
        }
        if let Some(shd) = &fmt.shading {
            entries.push(format!("shading: {}", Self::format_shading(shd)));
        }
        if !fmt.tabs.is_empty() {
            entries.push(format!("tabs: {}", Self::format_tabs(&fmt.tabs)));
        }
        entries
    }

    fn format_indentation(indent: &ExtractedIndentation) -> String {
        let mut fields = Vec::new();
        if let Some(v) = indent.start_chars_hundredths {
            fields.push(format!("start_chars: {}", Self::format_hundredths(v)));
        } else if let Some(v) = indent.start_twips {
            fields.push(format!("start: {}", Self::format_signed_twips_pt(v)));
        }
        if let Some(v) = indent.end_chars_hundredths {
            fields.push(format!("end_chars: {}", Self::format_hundredths(v)));
        } else if let Some(v) = indent.end_twips {
            fields.push(format!("end: {}", Self::format_signed_twips_pt(v)));
        }
        if let Some(v) = indent.first_line_chars_hundredths {
            fields.push(format!("first_line_chars: {}", Self::format_hundredths(v)));
        } else if let Some(v) = indent.first_line_twips {
            fields.push(format!("first_line: {}", Self::format_twips_pt(v)));
        }
        if let Some(v) = indent.hanging_chars_hundredths {
            fields.push(format!("hanging_chars: {}", Self::format_hundredths(v)));
        } else if let Some(v) = indent.hanging_twips {
            fields.push(format!("hanging: {}", Self::format_twips_pt(v)));
        }
        format!("{{ {} }}", fields.join(", "))
    }

    fn format_spacing(spacing: &ExtractedSpacing) -> String {
        let mut fields = Vec::new();
        if let Some(v) = spacing.before_twips {
            fields.push(format!("before: {}", Self::format_twips_pt(v)));
        }
        if let Some(v) = spacing.before_lines_hundredths {
            fields.push(format!("before_lines: {}", Self::format_hundredths(v)));
        }
        if let Some(v) = spacing.after_twips {
            fields.push(format!("after: {}", Self::format_twips_pt(v)));
        }
        if let Some(v) = spacing.after_lines_hundredths {
            fields.push(format!("after_lines: {}", Self::format_hundredths(v)));
        }
        if let Some(line) = spacing.line {
            let line_expr = match line {
                ExtractedLineSpacing::ExactTwips(twips) => {
                    format!("{{ exact: {} }}", Self::format_twips_pt(twips))
                }
                ExtractedLineSpacing::AtLeastTwips(twips) => {
                    format!("{{ at_least: {} }}", Self::format_twips_pt(twips))
                }
                ExtractedLineSpacing::Multiple240ths(raw) => {
                    format!("{{ multiple: {} }}", Self::format_line_multiple(raw))
                }
            };
            fields.push(format!("line: {line_expr}"));
        }
        format!("{{ {} }}", fields.join(", "))
    }

    fn format_borders(borders: &ExtractedBorders) -> String {
        let mut sides = Vec::new();
        for (name, border) in [
            ("top", &borders.top),
            ("left", &borders.left),
            ("bottom", &borders.bottom),
            ("right", &borders.right),
            ("between", &borders.between),
            ("bar", &borders.bar),
        ] {
            if let Some(b) = border {
                sides.push(format!("{name}: {}", Self::format_border(b)));
            }
        }
        format!("{{ {} }}", sides.join(", "))
    }

    fn format_border(border: &ExtractedBorder) -> String {
        let mut fields = vec![format!("style: .{}", border.style)];
        if let Some(sz) = border.size_eighth_pts {
            fields.push(format!("size: {}", Self::format_eighth_points(sz)));
        }
        if let Some(sp) = border.space_pts {
            fields.push(format!("space: {sp}pt"));
        }
        if let Some(color) = &border.color {
            fields.push(format!("color: {}", Self::format_color(color)));
        }
        format!("{{ {} }}", fields.join(", "))
    }

    fn format_shading(shd: &ExtractedShading) -> String {
        let mut fields = vec![format!("pattern: .{}", shd.pattern)];
        if let Some(fill) = &shd.fill {
            fields.push(format!("fill: {}", Self::format_color(fill)));
        }
        if let Some(color) = &shd.color {
            fields.push(format!("color: {}", Self::format_color(color)));
        }
        format!("{{ {} }}", fields.join(", "))
    }

    fn format_tabs(tabs: &[ExtractedTabStop]) -> String {
        let items: Vec<String> = tabs
            .iter()
            .map(|tab| {
                let mut fields = vec![
                    format!("position: {}", Self::format_twips_pt(tab.position_twips)),
                    format!("alignment: .{}", tab.alignment),
                ];
                if let Some(leader) = tab.leader {
                    fields.push(format!("leader: .{leader}"));
                }
                format!("{{ {} }}", fields.join(", "))
            })
            .collect();
        format!("[{}]", items.join(", "))
    }

    fn format_color(color: &ExtractedColor) -> String {
        match color {
            ExtractedColor::Auto => ".auto".to_owned(),
            ExtractedColor::Rgb(hex) => format!("#{hex}"),
        }
    }

    fn write_document_skeleton(&mut self) {
        self.out.push_str("\n@document {\n");

        let body_style_name = self.pick_default_body_style();
        let has_toc = self.template.has_toc_field || self.template.tocs.iter().any(Option::is_some);

        if self.template.sections.is_empty() {
            self.write_placeholder_body(body_style_name.as_deref(), has_toc);
            self.out.push_str("}\n");
            return;
        }

        let last_idx = self.template.sections.len() - 1;
        for (idx, section) in self.template.sections.iter().enumerate() {
            self.write_section(
                idx,
                idx == last_idx,
                section,
                body_style_name.as_deref(),
                has_toc && idx == last_idx,
            );
            if idx != last_idx {
                self.out.push('\n');
            }
        }

        self.out.push_str("}\n");
    }

    fn pick_default_body_style(&self) -> Option<String> {
        if let Some(body) = self.template.custom_paragraphs.iter().find(|s| {
            let n = s.dsl_name.as_str();
            (n.starts_with("body") || s.word_name.contains("正文")) && s.usage_count > 0
        }) {
            return Some(body.dsl_name.clone());
        }
        self.template
            .custom_paragraphs
            .iter()
            .find(|s| {
                let n = s.dsl_name.as_str();
                !matches!(
                    n,
                    "header_bar" | "footer_bar" | "caption_text" | "footnote_text"
                ) && !n.starts_with("table_")
                    && !n.starts_with("cover_")
                    && s.usage_count > 0
            })
            .map(|s| s.dsl_name.clone())
    }

    fn write_section(
        &mut self,
        idx: usize,
        is_last: bool,
        section: &ExtractedSection,
        body_style_name: Option<&str>,
        emit_toc_sample: bool,
    ) {
        let (start, end) = section.index_range;
        if start == end {
            match &section.sample_heading {
                Some(h) => {
                    let _ = writeln!(self.out, "  // Section {start}: {h}");
                }
                None => {
                    let _ = writeln!(self.out, "  // Section {start}");
                }
            }
        } else {
            match &section.sample_heading {
                Some(h) => {
                    let _ = writeln!(
                        self.out,
                        "  // Sections {start}..={end} (shared layout): {h}"
                    );
                }
                None => {
                    let _ = writeln!(self.out, "  // Sections {start}..={end} (shared layout)");
                }
            }
        }

        let mut args = Vec::new();
        if let Some(page) = &section.page
            && let Some(preset_name) = self.page_presets.get(page)
        {
            args.push(format!("page: presets.{preset_name}"));
        }
        if let Some(grid) = &section.doc_grid
            && let Some(preset_name) = self.grid_presets.get(grid)
        {
            args.push(format!("doc_grid: presets.{preset_name}"));
        }
        if let Some(cols) = &section.columns {
            args.push(format!("columns: {}", Self::format_columns(cols)));
        }
        if let Some(ln) = &section.line_numbering {
            args.push(format!(
                "line_numbering: {}",
                Self::format_line_numbering(ln)
            ));
        }
        if let Some(bt) = section.break_type {
            args.push(format!("break_type: .{bt}"));
        }
        if let Some(pn) = &section.page_numbering {
            args.push(format!(
                "page_numbering: {}",
                Self::format_page_numbering(pn)
            ));
        }
        if let Some(dfp) = section.different_first_page {
            args.push(format!("different_first_page: {dfp}"));
        }

        if args.is_empty() {
            self.out.push_str("  @section {\n");
        } else {
            let _ = writeln!(self.out, "  @section({}) {{", args.join(", "));
        }

        for header in &section.headers {
            self.write_header_footer("header", header);
        }
        for footer in &section.footers {
            self.write_header_footer("footer", footer);
        }

        if is_last {
            self.write_placeholder_body(body_style_name, emit_toc_sample);
        } else if let Some(heading) = &section.sample_heading {
            let _ = writeln!(self.out, "    # {}", Self::escape_inline_text(heading));
            self.write_sample_paragraph(body_style_name, idx + 1);
        } else {
            self.write_sample_paragraph(body_style_name, idx + 1);
        }

        self.out.push_str("  }\n");
    }

    fn write_header_footer(&mut self, directive: &str, region: &ExtractedHeaderFooter) {
        let slot = region.slot.dsl_variant();
        if region.paragraphs.is_empty() {
            let _ = writeln!(self.out, "    @{directive}({slot}) {{}}");
            return;
        }
        let _ = writeln!(self.out, "    @{directive}({slot}) {{");
        for para in &region.paragraphs {
            self.write_header_paragraph(para);
        }
        self.out.push_str("    }\n");
    }

    fn write_header_paragraph(&mut self, para: &ExtractedHeaderParagraph) {
        let mut args = Vec::new();
        if let Some(style_name) = &para.style_dsl_name {
            args.push(format!("style: styles.{style_name}"));
        }
        args.extend(self.format_paragraph_format_entries(&para.format));

        let mut content = String::new();
        for inline in &para.inlines {
            match inline {
                ExtractedInline::Text(text) => {
                    content.push_str(&Self::escape_inline_text(text));
                }
                ExtractedInline::StyledText { text, font } => {
                    let mut span_args = Vec::new();
                    if font.has_font_block_fields() {
                        span_args.push(format!("font: {}", self.format_font_record(font)));
                    }
                    if let Some(rgb) = &font.color_rgb {
                        span_args.push(format!("color: #{rgb}"));
                    }
                    if span_args.is_empty() {
                        content.push_str(&Self::escape_inline_text(text));
                    } else {
                        let _ = write!(
                            content,
                            "@span({})[{}]",
                            span_args.join(", "),
                            Self::escape_inline_text(text)
                        );
                    }
                }
                ExtractedInline::PageField => content.push_str("@word.page()"),
                ExtractedInline::PagesField => content.push_str("@word.pages()"),
                ExtractedInline::StyleRef { target, number } => {
                    let target_expr = match target {
                        ExtractedStyleRefTarget::Normal => "word.styles.normal".to_owned(),
                        ExtractedStyleRefTarget::Heading(level) => {
                            format!("word.styles.heading{level}")
                        }
                        ExtractedStyleRefTarget::Custom(name) => format!("styles.{name}"),
                    };
                    if *number {
                        let _ = write!(content, "@word.style_ref({target_expr}, number: true)");
                    } else {
                        let _ = write!(content, "@word.style_ref({target_expr})");
                    }
                }
                ExtractedInline::Tab => content.push_str("@tab()"),
                ExtractedInline::LineBreak => content.push_str("@br()"),
                ExtractedInline::Symbol { font, char_hex } => {
                    let _ = write!(
                        content,
                        "@symbol(font: {}, char: {})",
                        Self::quote_str(font),
                        Self::quote_str(char_hex)
                    );
                }
            }
        }

        if args.is_empty() {
            let _ = writeln!(self.out, "      @p[{content}]");
        } else {
            let _ = writeln!(self.out, "      @p({})[{content}]", args.join(", "));
        }
    }

    fn write_placeholder_body(&mut self, body_style_name: Option<&str>, emit_toc: bool) {
        if emit_toc {
            self.out.push_str(
                "    @word.toc(levels: 1..=3, include_page_numbers: true, hyperlinks: true)\n\n",
            );
        }
        if self.use_chinese_sizes {
            self.out.push_str("    # 第一章 章节标题占位\n\n");
            self.out.push_str("    ## 1.1 小节标题占位\n\n");
            if let Some(style_name) = body_style_name {
                let _ = writeln!(
                    self.out,
                    "    @p(style: styles.{style_name})[正文段落占位文本，请替换为实际内容。]"
                );
            } else {
                self.out
                    .push_str("    @p[正文段落占位文本，请替换为实际内容。]\n");
            }
        } else {
            self.out.push_str("    # Chapter 1 Sample Heading\n\n");
            self.out.push_str("    ## 1.1 Section Heading\n\n");
            if let Some(style_name) = body_style_name {
                let _ = writeln!(
                    self.out,
                    "    @p(style: styles.{style_name})[Placeholder body paragraph extracted from template.]"
                );
            } else {
                self.out
                    .push_str("    @p[Placeholder body paragraph extracted from template.]\n");
            }
        }
    }

    fn write_sample_paragraph(&mut self, body_style_name: Option<&str>, section_num: usize) {
        let text = if self.use_chinese_sizes {
            format!("第 {section_num} 节占位内容，请按模板需要替换。")
        } else {
            format!("Placeholder content for section {section_num}.")
        };
        if let Some(style_name) = body_style_name {
            let _ = writeln!(self.out, "    @p(style: styles.{style_name})[{text}]");
        } else {
            let _ = writeln!(self.out, "    @p[{text}]");
        }
    }

    fn format_columns(cols: &ExtractedColumns) -> String {
        let mut fields = vec![format!("count: {}", cols.count)];
        if let Some(sp) = cols.spacing_twips {
            fields.push(format!("spacing: {}", Self::format_twips_pt(sp)));
        }
        if let Some(sep) = cols.separator {
            fields.push(format!("separator: {sep}"));
        }
        format!("{{ {} }}", fields.join(", "))
    }

    fn format_line_numbering(ln: &ExtractedLineNumbering) -> String {
        let mut fields = Vec::new();
        if let Some(v) = ln.count_by {
            fields.push(format!("count_by: {v}"));
        }
        if let Some(v) = ln.start {
            fields.push(format!("start: {v}"));
        }
        if let Some(v) = ln.restart {
            fields.push(format!("restart: .{v}"));
        }
        if let Some(v) = ln.distance_twips {
            fields.push(format!("distance: {}", Self::format_twips_pt(v)));
        }
        format!("{{ {} }}", fields.join(", "))
    }

    fn format_page_numbering(pn: &ExtractedPageNumbering) -> String {
        let mut fields = Vec::new();
        if let Some(fmt) = pn.format {
            fields.push(format!("format: .{fmt}"));
        }
        if let Some(start) = pn.start {
            fields.push(format!("start: {start}"));
        }
        format!("{{ {} }}", fields.join(", "))
    }

    fn format_page_size(width_twips: u32, height_twips: u32) -> (String, Option<&'static str>) {
        const PRESETS: [(&str, u32, u32); 6] = [
            (".a3", 16_838, 23_811),
            (".a4", 11_906, 16_838),
            (".a5", 8_391, 11_906),
            (".letter", 12_240, 15_840),
            (".legal", 12_240, 20_160),
            (".tabloid", 15_840, 24_480),
        ];
        for (name, pw, ph) in PRESETS {
            if width_twips.abs_diff(pw) <= 4 && height_twips.abs_diff(ph) <= 4 {
                return (name.to_owned(), Some("portrait"));
            }
            if width_twips.abs_diff(ph) <= 4 && height_twips.abs_diff(pw) <= 4 {
                return (name.to_owned(), Some("landscape"));
            }
        }
        (
            format!(
                "{{ width: {}, height: {} }}",
                Self::format_twips_page(width_twips),
                Self::format_twips_page(height_twips)
            ),
            None,
        )
    }

    /// Formats a page/margin length cleanly: uses `in` or `cm` only when round-trip to twips is exact,
    /// otherwise emits lossless `pt`.
    fn format_twips_page(twips: u32) -> String {
        if twips == 0 {
            return "0pt".to_owned();
        }
        // Check exact quarter-inch multiples (360 twips = 0.25in).
        if twips.is_multiple_of(360) {
            let quarters = twips / 360;
            return match quarters % 4 {
                0 => format!("{}in", quarters / 4),
                2 => format!("{}.5in", quarters / 4),
                1 => format!("{}.25in", quarters / 4),
                _ => format!("{}.75in", quarters / 4),
            };
        }
        // Check exact 0.1cm (millimeter) values that round back to the identical twips count.
        // 1 mm = 7200 / 127 twips.
        let approx_mm = ((u64::from(twips) * 127 + 3600) / 7200) as u32;
        for mm in approx_mm.saturating_sub(1)..=approx_mm.saturating_add(1) {
            if mm == 0 {
                continue;
            }
            let round_twips = ((u64::from(mm) * 7200 + 63) / 127) as u32;
            if round_twips == twips {
                if mm.is_multiple_of(10) {
                    return format!("{}cm", mm / 10);
                }
                if mm.is_multiple_of(5) {
                    return format!("{}.{}cm", mm / 10, mm % 10);
                }
                return format!("{mm}mm");
            }
        }
        Self::format_twips_pt(twips)
    }

    fn format_twips_pt(twips: u32) -> String {
        let whole = twips / 20;
        let rem = twips % 20;
        if rem == 0 {
            format!("{whole}pt")
        } else {
            let hundredths = rem * 5; // 0..95
            if hundredths.is_multiple_of(10) {
                format!("{whole}.{}pt", hundredths / 10)
            } else {
                format!("{whole}.{hundredths:02}pt")
            }
        }
    }

    fn format_signed_twips_pt(twips: i32) -> String {
        if twips < 0 {
            format!("-{}", Self::format_twips_pt(twips.unsigned_abs()))
        } else {
            Self::format_twips_pt(twips as u32)
        }
    }

    fn format_half_points(hp: u16, use_chinese_sizes: bool) -> String {
        if use_chinese_sizes {
            let cn = match hp {
                84 => Some(".初号"),
                72 => Some(".小初"),
                52 => Some(".一号"),
                48 => Some(".小一"),
                44 => Some(".二号"),
                36 => Some(".小二"),
                32 => Some(".三号"),
                30 => Some(".小三"),
                28 => Some(".四号"),
                24 => Some(".小四"),
                21 => Some(".五号"),
                18 => Some(".小五"),
                15 => Some(".六号"),
                13 => Some(".小六"),
                11 => Some(".七号"),
                10 => Some(".八号"),
                _ => None,
            };
            if let Some(variant) = cn {
                return variant.to_owned();
            }
        }
        if hp.is_multiple_of(2) {
            format!("{}pt", hp / 2)
        } else {
            format!("{}.5pt", hp / 2)
        }
    }

    fn format_signed_half_points(hp: i16) -> String {
        if hp < 0 {
            format!("-{}", Self::format_half_points(hp.unsigned_abs(), false))
        } else {
            Self::format_half_points(hp as u16, false)
        }
    }

    fn format_eighth_points(ep: u8) -> String {
        let thousandths = u32::from(ep) * 125;
        let whole = thousandths / 1000;
        let frac = thousandths % 1000;
        if frac == 0 {
            format!("{whole}pt")
        } else if frac.is_multiple_of(100) {
            format!("{whole}.{}pt", frac / 100)
        } else if frac.is_multiple_of(10) {
            format!("{whole}.{:02}pt", frac / 10)
        } else {
            format!("{whole}.{frac:03}pt")
        }
    }

    fn format_hundredths(value: u32) -> String {
        let whole = value / 100;
        let frac = value % 100;
        if frac == 0 {
            format!("{whole}.0")
        } else if frac.is_multiple_of(10) {
            format!("{whole}.{}", frac / 10)
        } else {
            format!("{whole}.{frac:02}")
        }
    }

    fn format_line_multiple(raw_240ths: u32) -> String {
        let scaled_hundredths = ((u64::from(raw_240ths) * 100 + 120) / 240).max(1) as u32;
        Self::format_hundredths(scaled_hundredths)
    }

    fn quote_str(value: &str) -> String {
        let mut out = String::with_capacity(value.len() + 2);
        out.push('"');
        for ch in value.chars() {
            match ch {
                '\\' => out.push_str("\\\\"),
                '"' => out.push_str("\\\""),
                '\n' => out.push_str("\\n"),
                '\r' => out.push_str("\\r"),
                '\t' => out.push_str("\\t"),
                c if c.is_control() => {
                    let _ = write!(out, "\\u{{{:04X}}}", c as u32);
                }
                c => out.push(c),
            }
        }
        out.push('"');
        out
    }

    fn escape_inline_text(value: &str) -> String {
        let mut out = String::with_capacity(value.len());
        for ch in value.chars() {
            match ch {
                '\\' | '@' | '[' | ']' | '{' | '}' | '$' | '*' | '^' | '~' | '#' => {
                    out.push('\\');
                    out.push(ch);
                }
                '\n' | '\r' => out.push(' '),
                c => out.push(c),
            }
        }
        out
    }
}
