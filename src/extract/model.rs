use std::collections::{BTreeMap, HashMap, HashSet};

use indexmap::IndexMap;

use super::archive::DocxArchive;
use super::xml::XmlElement;
use super::{ExtractError, ExtractNote, ExtractOptions};

#[derive(Debug, Clone, Default)]
pub(super) struct ExtractedTemplate {
    pub(super) metadata: Option<ExtractedMetadata>,
    pub(super) theme: Option<ExtractedTheme>,
    pub(super) settings: Option<ExtractedSettings>,
    pub(super) normal: Option<ExtractedParagraphStyle>,
    pub(super) headings: [Option<ExtractedParagraphStyle>; 9],
    pub(super) tocs: [Option<ExtractedParagraphStyle>; 9],
    pub(super) custom_paragraphs: Vec<ExtractedCustomParagraphStyle>,
    pub(super) custom_characters: Vec<ExtractedCustomCharacterStyle>,
    pub(super) sections: Vec<ExtractedSection>,
    pub(super) uses_east_asia: bool,
    pub(super) has_toc_field: bool,
    pub(super) total_original_sections: usize,
    pub(super) omitted_unused_styles: usize,
}

#[derive(Debug, Clone, Default)]
pub(super) struct ExtractedMetadata {
    pub(super) title: Option<String>,
    pub(super) authors: Vec<String>,
    pub(super) language: Option<String>,
}

impl ExtractedMetadata {
    pub(super) fn is_empty(&self) -> bool {
        self.title.is_none() && self.authors.is_empty() && self.language.is_none()
    }
}

#[derive(Debug, Clone, Default)]
pub(super) struct ExtractedTheme {
    pub(super) primary_color: Option<String>,
    pub(super) major_latin: Option<String>,
    pub(super) minor_latin: Option<String>,
    pub(super) major_ea: Option<String>,
    pub(super) minor_ea: Option<String>,
    pub(super) major_cs: Option<String>,
    pub(super) minor_cs: Option<String>,
}

impl ExtractedTheme {
    pub(super) fn can_emit_declaration(&self) -> bool {
        self.primary_color.is_some() && self.major_latin.is_some() && self.minor_latin.is_some()
    }

    fn resolve_theme_font(&self, theme_attr: &str) -> Option<&str> {
        match theme_attr {
            "majorHAnsi" | "majorAscii" => self.major_latin.as_deref(),
            "minorHAnsi" | "minorAscii" => self.minor_latin.as_deref(),
            "majorEastAsia" => self.major_ea.as_deref().or(self.major_latin.as_deref()),
            "minorEastAsia" => self.minor_ea.as_deref().or(self.minor_latin.as_deref()),
            "majorBidi" => self.major_cs.as_deref().or(self.major_latin.as_deref()),
            "minorBidi" => self.minor_cs.as_deref().or(self.minor_latin.as_deref()),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub(super) struct ExtractedSettings {
    pub(super) punctuation_compression: Option<&'static str>,
    pub(super) punctuation_kerning: Option<bool>,
    pub(super) east_asia_layout: Option<bool>,
    pub(super) default_tab_stop_twips: Option<u32>,
    pub(super) latin_language: Option<String>,
    pub(super) east_asia_language: Option<String>,
    pub(super) even_and_odd_headers: bool,
    pub(super) math: Option<ExtractedMathSettings>,
}

impl ExtractedSettings {
    pub(super) fn has_dsl_properties(&self) -> bool {
        self.punctuation_compression.is_some()
            || self.punctuation_kerning.is_some()
            || self.east_asia_layout.is_some()
            || self.default_tab_stop_twips.is_some()
            || self.latin_language.is_some()
            || self.east_asia_language.is_some()
            || self
                .math
                .as_ref()
                .is_some_and(ExtractedMathSettings::has_any)
    }
}

#[derive(Debug, Clone, Default)]
pub(super) struct ExtractedMathSettings {
    pub(super) font: Option<String>,
    pub(super) break_binary: Option<&'static str>,
    pub(super) break_binary_sub: Option<&'static str>,
    pub(super) small_frac: Option<bool>,
    pub(super) display_defaults: Option<bool>,
    pub(super) left_margin_twips: Option<u32>,
    pub(super) right_margin_twips: Option<u32>,
    pub(super) default_alignment: Option<&'static str>,
    pub(super) wrap_indent_twips: Option<u32>,
    pub(super) integral_limits: Option<&'static str>,
    pub(super) nary_limits: Option<&'static str>,
}

impl ExtractedMathSettings {
    pub(super) fn has_any(&self) -> bool {
        self.font.is_some()
            || self.break_binary.is_some()
            || self.break_binary_sub.is_some()
            || self.small_frac.is_some()
            || self.display_defaults.is_some()
            || self.left_margin_twips.is_some()
            || self.right_margin_twips.is_some()
            || self.default_alignment.is_some()
            || self.wrap_indent_twips.is_some()
            || self.integral_limits.is_some()
            || self.nary_limits.is_some()
    }
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub(super) struct ExtractedFontFamily {
    pub(super) ascii: Option<String>,
    pub(super) high_ansi: Option<String>,
    pub(super) east_asia: Option<String>,
    pub(super) complex_script: Option<String>,
}

impl ExtractedFontFamily {
    pub(super) fn is_empty(&self) -> bool {
        self.ascii.is_none()
            && self.high_ansi.is_none()
            && self.east_asia.is_none()
            && self.complex_script.is_none()
    }

    fn overlay(&mut self, child: &Self) {
        if child.ascii.is_some() {
            self.ascii = child.ascii.clone();
        }
        if child.high_ansi.is_some() {
            self.high_ansi = child.high_ansi.clone();
        }
        if child.east_asia.is_some() {
            self.east_asia = child.east_asia.clone();
        }
        if child.complex_script.is_some() {
            self.complex_script = child.complex_script.clone();
        }
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub(super) enum ExtractedColor {
    Auto,
    Rgb(String),
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub(super) struct ExtractedFont {
    pub(super) family: Option<ExtractedFontFamily>,
    pub(super) size_half_points: Option<u16>,
    pub(super) bold: Option<bool>,
    pub(super) italic: Option<bool>,
    pub(super) underline: Option<&'static str>,
    pub(super) underline_color: Option<ExtractedColor>,
    pub(super) baseline: Option<&'static str>,
    pub(super) strikethrough: Option<bool>,
    pub(super) double_strikethrough: Option<bool>,
    pub(super) emphasis_mark: Option<&'static str>,
    pub(super) scale_percent: Option<u16>,
    pub(super) spacing_twips: Option<i16>,
    pub(super) position_half_points: Option<i16>,
    pub(super) all_caps: Option<bool>,
    pub(super) small_caps: Option<bool>,
    pub(super) outline: Option<bool>,
    pub(super) shadow: Option<bool>,
    pub(super) emboss: Option<bool>,
    pub(super) imprint: Option<bool>,
    pub(super) hidden: Option<bool>,
    pub(super) kerning_half_points: Option<u16>,
    pub(super) highlight: Option<&'static str>,
    pub(super) fit_width_twips: Option<u32>,
    pub(super) color_rgb: Option<String>,
}

impl ExtractedFont {
    pub(super) fn is_empty(&self) -> bool {
        self.family
            .as_ref()
            .is_none_or(ExtractedFontFamily::is_empty)
            && self.size_half_points.is_none()
            && self.bold.is_none()
            && self.italic.is_none()
            && self.underline.is_none()
            && self.baseline.is_none()
            && self.strikethrough.is_none()
            && self.double_strikethrough.is_none()
            && self.emphasis_mark.is_none()
            && self.scale_percent.is_none()
            && self.spacing_twips.is_none()
            && self.position_half_points.is_none()
            && self.all_caps.is_none()
            && self.small_caps.is_none()
            && self.outline.is_none()
            && self.shadow.is_none()
            && self.emboss.is_none()
            && self.imprint.is_none()
            && self.hidden.is_none()
            && self.kerning_half_points.is_none()
            && self.highlight.is_none()
            && self.fit_width_twips.is_none()
            && self.color_rgb.is_none()
    }

    pub(super) fn has_font_block_fields(&self) -> bool {
        self.family.as_ref().is_some_and(|f| !f.is_empty())
            || self.size_half_points.is_some()
            || self.bold.is_some()
            || self.italic.is_some()
            || self.underline.is_some()
            || self.baseline.is_some()
            || self.strikethrough.is_some()
            || self.double_strikethrough.is_some()
            || self.emphasis_mark.is_some()
            || self.scale_percent.is_some()
            || self.spacing_twips.is_some()
            || self.position_half_points.is_some()
            || self.all_caps.is_some()
            || self.small_caps.is_some()
            || self.outline.is_some()
            || self.shadow.is_some()
            || self.emboss.is_some()
            || self.imprint.is_some()
            || self.hidden.is_some()
            || self.kerning_half_points.is_some()
            || self.highlight.is_some()
            || self.fit_width_twips.is_some()
    }

    fn overlay(&mut self, child: &Self) {
        if let Some(child_fam) = &child.family
            && !child_fam.is_empty()
        {
            match &mut self.family {
                Some(base_fam) => base_fam.overlay(child_fam),
                None => self.family = Some(child_fam.clone()),
            }
        }
        if child.size_half_points.is_some() {
            self.size_half_points = child.size_half_points;
        }
        if child.bold.is_some() {
            self.bold = child.bold;
        }
        if child.italic.is_some() {
            self.italic = child.italic;
        }
        if child.underline.is_some() {
            self.underline = child.underline;
            self.underline_color = child.underline_color.clone();
        }
        if child.baseline.is_some() {
            self.baseline = child.baseline;
        }
        if child.strikethrough.is_some() {
            self.strikethrough = child.strikethrough;
        }
        if child.double_strikethrough.is_some() {
            self.double_strikethrough = child.double_strikethrough;
        }
        if child.emphasis_mark.is_some() {
            self.emphasis_mark = child.emphasis_mark;
        }
        if child.scale_percent.is_some() {
            self.scale_percent = child.scale_percent;
        }
        if child.spacing_twips.is_some() {
            self.spacing_twips = child.spacing_twips;
        }
        if child.position_half_points.is_some() {
            self.position_half_points = child.position_half_points;
        }
        if child.all_caps.is_some() {
            self.all_caps = child.all_caps;
        }
        if child.small_caps.is_some() {
            self.small_caps = child.small_caps;
        }
        if child.outline.is_some() {
            self.outline = child.outline;
        }
        if child.shadow.is_some() {
            self.shadow = child.shadow;
        }
        if child.emboss.is_some() {
            self.emboss = child.emboss;
        }
        if child.imprint.is_some() {
            self.imprint = child.imprint;
        }
        if child.hidden.is_some() {
            self.hidden = child.hidden;
        }
        if child.kerning_half_points.is_some() {
            self.kerning_half_points = child.kerning_half_points;
        }
        if child.highlight.is_some() {
            self.highlight = child.highlight;
        }
        if child.fit_width_twips.is_some() {
            self.fit_width_twips = child.fit_width_twips;
        }
        if child.color_rgb.is_some() {
            self.color_rgb = child.color_rgb.clone();
        }
        self.enforce_invariants();
    }

    fn enforce_invariants(&mut self) {
        if self.underline.is_none() {
            self.underline_color = None;
        }
        if self.strikethrough == Some(true) && self.double_strikethrough == Some(true) {
            self.strikethrough = None;
        }
        if self.emboss == Some(true) && self.imprint == Some(true) {
            self.imprint = None;
        }
        if matches!(self.baseline, Some("superscript") | Some("subscript"))
            && self.position_half_points.is_some_and(|pos| pos != 0)
        {
            self.position_half_points = None;
        }
    }
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub(super) struct ExtractedIndentation {
    pub(super) start_twips: Option<i32>,
    pub(super) start_chars_hundredths: Option<u32>,
    pub(super) end_twips: Option<i32>,
    pub(super) end_chars_hundredths: Option<u32>,
    pub(super) first_line_twips: Option<u32>,
    pub(super) first_line_chars_hundredths: Option<u32>,
    pub(super) hanging_twips: Option<u32>,
    pub(super) hanging_chars_hundredths: Option<u32>,
}

impl ExtractedIndentation {
    pub(super) fn is_empty(&self) -> bool {
        self.start_twips.is_none()
            && self.start_chars_hundredths.is_none()
            && self.end_twips.is_none()
            && self.end_chars_hundredths.is_none()
            && self.first_line_twips.is_none()
            && self.first_line_chars_hundredths.is_none()
            && self.hanging_twips.is_none()
            && self.hanging_chars_hundredths.is_none()
    }

    fn overlay(&mut self, child: &Self) {
        if child.start_chars_hundredths.is_some() || child.start_twips.is_some() {
            self.start_twips = child.start_twips;
            self.start_chars_hundredths = child.start_chars_hundredths;
        }
        if child.end_chars_hundredths.is_some() || child.end_twips.is_some() {
            self.end_twips = child.end_twips;
            self.end_chars_hundredths = child.end_chars_hundredths;
        }
        if child.first_line_chars_hundredths.is_some()
            || child.first_line_twips.is_some()
            || child.hanging_chars_hundredths.is_some()
            || child.hanging_twips.is_some()
        {
            self.first_line_twips = child.first_line_twips;
            self.first_line_chars_hundredths = child.first_line_chars_hundredths;
            self.hanging_twips = child.hanging_twips;
            self.hanging_chars_hundredths = child.hanging_chars_hundredths;
        }
        self.enforce_invariants();
    }

    fn enforce_invariants(&mut self) {
        // Word DSL forbids both absolute and character-count forms on the same axis.
        if self.start_chars_hundredths.is_some() {
            self.start_twips = None;
        }
        if self.end_chars_hundredths.is_some() {
            self.end_twips = None;
        }
        if self.first_line_chars_hundredths.is_some() {
            self.first_line_twips = None;
        }
        if self.hanging_chars_hundredths.is_some() {
            self.hanging_twips = None;
        }
        // Word DSL forbids both first_line and hanging simultaneously.
        let has_first =
            self.first_line_twips.is_some() || self.first_line_chars_hundredths.is_some();
        let has_hanging = self.hanging_twips.is_some() || self.hanging_chars_hundredths.is_some();
        if has_first && has_hanging {
            let hanging_nonzero = self.hanging_twips.is_some_and(|v| v > 0)
                || self.hanging_chars_hundredths.is_some_and(|v| v > 0);
            if hanging_nonzero {
                self.first_line_twips = None;
                self.first_line_chars_hundredths = None;
            } else {
                self.hanging_twips = None;
                self.hanging_chars_hundredths = None;
            }
        }
    }
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub(super) enum ExtractedLineSpacing {
    ExactTwips(u32),
    AtLeastTwips(u32),
    Multiple240ths(u32),
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub(super) struct ExtractedSpacing {
    pub(super) before_twips: Option<u32>,
    pub(super) before_lines_hundredths: Option<u32>,
    pub(super) after_twips: Option<u32>,
    pub(super) after_lines_hundredths: Option<u32>,
    pub(super) line: Option<ExtractedLineSpacing>,
}

impl ExtractedSpacing {
    pub(super) fn is_empty(&self) -> bool {
        self.before_twips.is_none()
            && self.before_lines_hundredths.is_none()
            && self.after_twips.is_none()
            && self.after_lines_hundredths.is_none()
            && self.line.is_none()
    }

    fn overlay(&mut self, child: &Self) {
        if child.before_twips.is_some() {
            self.before_twips = child.before_twips;
        }
        if child.before_lines_hundredths.is_some() {
            self.before_lines_hundredths = child.before_lines_hundredths;
        }
        if child.after_twips.is_some() {
            self.after_twips = child.after_twips;
        }
        if child.after_lines_hundredths.is_some() {
            self.after_lines_hundredths = child.after_lines_hundredths;
        }
        if child.line.is_some() {
            self.line = child.line;
        }
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub(super) struct ExtractedBorder {
    pub(super) style: &'static str,
    pub(super) size_eighth_pts: Option<u8>,
    pub(super) space_pts: Option<u8>,
    pub(super) color: Option<ExtractedColor>,
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub(super) struct ExtractedBorders {
    pub(super) top: Option<ExtractedBorder>,
    pub(super) left: Option<ExtractedBorder>,
    pub(super) bottom: Option<ExtractedBorder>,
    pub(super) right: Option<ExtractedBorder>,
    pub(super) between: Option<ExtractedBorder>,
    pub(super) bar: Option<ExtractedBorder>,
}

impl ExtractedBorders {
    pub(super) fn is_empty(&self) -> bool {
        self.top.is_none()
            && self.left.is_none()
            && self.bottom.is_none()
            && self.right.is_none()
            && self.between.is_none()
            && self.bar.is_none()
    }

    pub(super) fn has_visible_border(&self) -> bool {
        [
            &self.top,
            &self.left,
            &self.bottom,
            &self.right,
            &self.between,
            &self.bar,
        ]
        .into_iter()
        .flatten()
        .any(|border| border.style != "none")
    }

    fn overlay(&mut self, child: &Self) {
        if child.top.is_some() {
            self.top = child.top.clone();
        }
        if child.left.is_some() {
            self.left = child.left.clone();
        }
        if child.bottom.is_some() {
            self.bottom = child.bottom.clone();
        }
        if child.right.is_some() {
            self.right = child.right.clone();
        }
        if child.between.is_some() {
            self.between = child.between.clone();
        }
        if child.bar.is_some() {
            self.bar = child.bar.clone();
        }
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub(super) struct ExtractedShading {
    pub(super) pattern: &'static str,
    pub(super) fill: Option<ExtractedColor>,
    pub(super) color: Option<ExtractedColor>,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub(super) struct ExtractedTabStop {
    pub(super) position_twips: u32,
    pub(super) alignment: &'static str,
    pub(super) leader: Option<&'static str>,
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub(super) struct ExtractedParagraphFormat {
    pub(super) alignment: Option<&'static str>,
    pub(super) direction: Option<&'static str>,
    pub(super) text_direction: Option<&'static str>,
    pub(super) outline_level: Option<u8>, // 0 = .body, 1..=9 = level
    pub(super) indentation: ExtractedIndentation,
    pub(super) spacing: ExtractedSpacing,
    pub(super) keep_with_next: Option<bool>,
    pub(super) keep_together: Option<bool>,
    pub(super) widow_control: Option<bool>,
    pub(super) page_break_before: Option<bool>,
    pub(super) snap_to_grid: Option<bool>,
    pub(super) line_numbering: Option<&'static str>,
    pub(super) hyphenation: Option<&'static str>,
    pub(super) auto_space_latin_asian: Option<bool>,
    pub(super) auto_space_asian_numbers: Option<bool>,
    pub(super) kinsoku: Option<bool>,
    pub(super) overflow_punctuation: Option<bool>,
    pub(super) top_line_punctuation: Option<bool>,
    pub(super) word_wrap: Option<bool>,
    pub(super) adjust_right_indent: Option<bool>,
    pub(super) contextual_spacing: Option<bool>,
    pub(super) text_alignment: Option<&'static str>,
    pub(super) borders: ExtractedBorders,
    pub(super) shading: Option<ExtractedShading>,
    pub(super) tabs: Vec<ExtractedTabStop>,
}

impl ExtractedParagraphFormat {
    pub(super) fn is_empty(&self) -> bool {
        self.alignment.is_none()
            && self.direction.is_none()
            && self.text_direction.is_none()
            && self.outline_level.is_none()
            && self.indentation.is_empty()
            && self.spacing.is_empty()
            && self.keep_with_next.is_none()
            && self.keep_together.is_none()
            && self.widow_control.is_none()
            && self.page_break_before.is_none()
            && self.snap_to_grid.is_none()
            && self.line_numbering.is_none()
            && self.hyphenation.is_none()
            && self.auto_space_latin_asian.is_none()
            && self.auto_space_asian_numbers.is_none()
            && self.kinsoku.is_none()
            && self.overflow_punctuation.is_none()
            && self.top_line_punctuation.is_none()
            && self.word_wrap.is_none()
            && self.adjust_right_indent.is_none()
            && self.contextual_spacing.is_none()
            && self.text_alignment.is_none()
            && self.borders.is_empty()
            && self.shading.is_none()
            && self.tabs.is_empty()
    }

    fn overlay(&mut self, child: &Self) {
        if child.alignment.is_some() {
            self.alignment = child.alignment;
        }
        if child.direction.is_some() {
            self.direction = child.direction;
        }
        if child.text_direction.is_some() {
            self.text_direction = child.text_direction;
        }
        if child.outline_level.is_some() {
            self.outline_level = child.outline_level;
        }
        self.indentation.overlay(&child.indentation);
        self.spacing.overlay(&child.spacing);
        if child.keep_with_next.is_some() {
            self.keep_with_next = child.keep_with_next;
        }
        if child.keep_together.is_some() {
            self.keep_together = child.keep_together;
        }
        if child.widow_control.is_some() {
            self.widow_control = child.widow_control;
        }
        if child.page_break_before.is_some() {
            self.page_break_before = child.page_break_before;
        }
        if child.snap_to_grid.is_some() {
            self.snap_to_grid = child.snap_to_grid;
        }
        if child.line_numbering.is_some() {
            self.line_numbering = child.line_numbering;
        }
        if child.hyphenation.is_some() {
            self.hyphenation = child.hyphenation;
        }
        if child.auto_space_latin_asian.is_some() {
            self.auto_space_latin_asian = child.auto_space_latin_asian;
        }
        if child.auto_space_asian_numbers.is_some() {
            self.auto_space_asian_numbers = child.auto_space_asian_numbers;
        }
        if child.kinsoku.is_some() {
            self.kinsoku = child.kinsoku;
        }
        if child.overflow_punctuation.is_some() {
            self.overflow_punctuation = child.overflow_punctuation;
        }
        if child.top_line_punctuation.is_some() {
            self.top_line_punctuation = child.top_line_punctuation;
        }
        if child.word_wrap.is_some() {
            self.word_wrap = child.word_wrap;
        }
        if child.adjust_right_indent.is_some() {
            self.adjust_right_indent = child.adjust_right_indent;
        }
        if child.contextual_spacing.is_some() {
            self.contextual_spacing = child.contextual_spacing;
        }
        if child.text_alignment.is_some() {
            self.text_alignment = child.text_alignment;
        }
        self.borders.overlay(&child.borders);
        if child.shading.is_some() {
            self.shading = child.shading.clone();
        }
        if !child.tabs.is_empty() {
            let mut merged: BTreeMap<u32, ExtractedTabStop> = self
                .tabs
                .iter()
                .cloned()
                .map(|tab| (tab.position_twips, tab))
                .collect();
            for tab in &child.tabs {
                merged.insert(tab.position_twips, tab.clone());
            }
            self.tabs = merged.into_values().collect();
        }
    }
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub(super) struct ExtractedParagraphStyle {
    pub(super) font: ExtractedFont,
    pub(super) paragraph: ExtractedParagraphFormat,
}

impl ExtractedParagraphStyle {
    pub(super) fn is_empty(&self) -> bool {
        self.font.is_empty() && self.paragraph.is_empty()
    }
}

#[derive(Debug, Clone)]
pub(super) struct ExtractedCustomParagraphStyle {
    pub(super) dsl_name: String,
    pub(super) word_name: String,
    pub(super) usage_count: usize,
    pub(super) style: ExtractedParagraphStyle,
}

#[derive(Debug, Clone)]
pub(super) struct ExtractedCustomCharacterStyle {
    pub(super) dsl_name: String,
    pub(super) word_name: String,
    pub(super) usage_count: usize,
    pub(super) font: ExtractedFont,
}

#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub(super) struct ExtractedPageSetup {
    pub(super) width_twips: u32,
    pub(super) height_twips: u32,
    pub(super) orientation: Option<&'static str>,
    pub(super) margin_top_twips: u32,
    pub(super) margin_right_twips: u32,
    pub(super) margin_bottom_twips: u32,
    pub(super) margin_left_twips: u32,
    pub(super) header_distance_twips: u32,
    pub(super) footer_distance_twips: u32,
    pub(super) gutter_twips: u32,
    pub(super) mirror_margins: Option<bool>,
}

#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub(super) struct ExtractedDocGrid {
    pub(super) grid_type: Option<&'static str>,
    pub(super) line_pitch_twips: Option<u32>,
    pub(super) char_space: Option<i32>,
}

impl ExtractedDocGrid {
    pub(super) fn is_empty(&self) -> bool {
        self.grid_type.is_none() && self.line_pitch_twips.is_none() && self.char_space.is_none()
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub(super) struct ExtractedColumns {
    pub(super) count: u16,
    pub(super) spacing_twips: Option<u32>,
    pub(super) separator: Option<bool>,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub(super) struct ExtractedLineNumbering {
    pub(super) count_by: Option<u16>,
    pub(super) start: Option<u16>,
    pub(super) restart: Option<&'static str>,
    pub(super) distance_twips: Option<u32>,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub(super) struct ExtractedPageNumbering {
    pub(super) format: Option<&'static str>,
    pub(super) start: Option<u16>,
}

impl ExtractedPageNumbering {
    pub(super) fn is_empty(&self) -> bool {
        self.format.is_none() && self.start.is_none()
    }
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub(super) enum HeaderFooterSlot {
    Default,
    First,
    Even,
}

impl HeaderFooterSlot {
    pub(super) fn dsl_variant(self) -> &'static str {
        match self {
            Self::Default => ".default",
            Self::First => ".first",
            Self::Even => ".even",
        }
    }

    fn from_ooxml(value: &str) -> Option<Self> {
        match value {
            "default" => Some(Self::Default),
            "first" => Some(Self::First),
            "even" => Some(Self::Even),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub(super) enum ExtractedStyleRefTarget {
    Normal,
    Heading(u8),
    Custom(String),
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub(super) enum ExtractedInline {
    Text(String),
    StyledText {
        text: String,
        font: Box<ExtractedFont>,
    },
    PageField,
    PagesField,
    StyleRef {
        target: ExtractedStyleRefTarget,
        number: bool,
    },
    Tab,
    LineBreak,
    Symbol {
        font: String,
        char_hex: String,
    },
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub(super) struct ExtractedHeaderParagraph {
    pub(super) style_dsl_name: Option<String>,
    pub(super) format: ExtractedParagraphFormat,
    pub(super) inlines: Vec<ExtractedInline>,
}

impl ExtractedHeaderParagraph {
    fn is_visually_empty(&self) -> bool {
        self.inlines.iter().all(|inline| match inline {
            ExtractedInline::Text(text) | ExtractedInline::StyledText { text, .. } => {
                text.trim().is_empty()
            }
            _ => false,
        }) && !self.format.borders.has_visible_border()
    }
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub(super) struct ExtractedHeaderFooter {
    pub(super) slot: HeaderFooterSlot,
    pub(super) paragraphs: Vec<ExtractedHeaderParagraph>,
}

#[derive(Debug, Clone)]
pub(super) struct ExtractedSection {
    pub(super) index_range: (usize, usize),
    pub(super) sample_heading: Option<String>,
    pub(super) break_type: Option<&'static str>,
    pub(super) page: Option<ExtractedPageSetup>,
    pub(super) doc_grid: Option<ExtractedDocGrid>,
    pub(super) columns: Option<ExtractedColumns>,
    pub(super) line_numbering: Option<ExtractedLineNumbering>,
    pub(super) page_numbering: Option<ExtractedPageNumbering>,
    pub(super) different_first_page: Option<bool>,
    pub(super) headers: Vec<ExtractedHeaderFooter>,
    pub(super) footers: Vec<ExtractedHeaderFooter>,
}

impl ExtractedSection {
    fn layout_equivalent(&self, other: &Self) -> bool {
        self.page == other.page
            && self.doc_grid == other.doc_grid
            && self.columns == other.columns
            && self.line_numbering == other.line_numbering
            && self.page_numbering == other.page_numbering
            && self.different_first_page == other.different_first_page
            && self.headers == other.headers
            && self.footers == other.footers
    }
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
enum BuiltinStyleTarget {
    Normal,
    Heading(usize), // 0..9
    Toc(usize),     // 0..9
}

#[derive(Debug, Clone)]
struct RawStyle {
    style_id: String,
    kind: String,
    name: String,
    based_on: Option<String>,
    is_default: bool,
    font: ExtractedFont,
    paragraph: ExtractedParagraphFormat,
}

#[derive(Debug, Default)]
struct StyleUsage {
    paragraphs: HashMap<String, usize>,
    characters: HashMap<String, usize>,
}

/// Parses an OOXML `.docx` archive into a typed `ExtractedTemplate`.
pub(super) struct DocxParser<'a> {
    archive: &'a DocxArchive,
    options: ExtractOptions,
    notes: Vec<ExtractNote>,
}

impl<'a> DocxParser<'a> {
    pub(super) fn new(archive: &'a DocxArchive, options: ExtractOptions) -> Self {
        Self {
            archive,
            options,
            notes: Vec::new(),
        }
    }

    pub(super) fn parse(mut self) -> Result<(ExtractedTemplate, Vec<ExtractNote>), ExtractError> {
        let metadata = self.parse_metadata()?;
        let theme = self.parse_theme()?;
        let mut settings = self.parse_settings()?;
        let rels = self.parse_document_rels()?;

        let doc_xml = self.archive.required_part_utf8("word/document.xml")?;
        let doc_root = XmlElement::parse("word/document.xml", doc_xml)?;

        // Parse header/footer parts upfront so style usage counts include header & footer paragraphs.
        let mut header_footer_xmls: HashMap<String, XmlElement> = HashMap::new();
        for target_path in rels.values() {
            if (target_path.starts_with("word/header") || target_path.starts_with("word/footer"))
                && !header_footer_xmls.contains_key(target_path)
                && let Some(xml) = self.archive.part_utf8(target_path)?
            {
                let parsed = XmlElement::parse(target_path, xml)?;
                header_footer_xmls.insert(target_path.clone(), parsed);
            }
        }

        let mut usage = StyleUsage::default();
        Self::collect_style_usage(&doc_root, &mut usage);
        for hf_root in header_footer_xmls.values() {
            Self::collect_style_usage(hf_root, &mut usage);
        }

        let (
            doc_default_langs,
            normal,
            headings,
            tocs,
            custom_paragraphs,
            custom_characters,
            style_id_to_dsl,
            style_id_to_builtin,
            omitted_unused_styles,
        ) = self.parse_styles(theme.as_ref(), &usage)?;

        // Backfill default languages from w:docDefaults when settings.xml omitted w:themeFontLang.
        if let Some((latin, east_asia)) = doc_default_langs {
            let entry = settings.get_or_insert_with(ExtractedSettings::default);
            if entry.latin_language.is_none() {
                entry.latin_language = latin;
            }
            if entry.east_asia_language.is_none() {
                entry.east_asia_language = east_asia;
            }
        }
        let even_and_odd_headers = settings.as_ref().is_some_and(|s| s.even_and_odd_headers);
        let settings = settings.filter(ExtractedSettings::has_dsl_properties);

        let (sections, total_original_sections, has_toc_field) = self.parse_sections(
            &doc_root,
            &rels,
            &header_footer_xmls,
            theme.as_ref(),
            &style_id_to_dsl,
            &style_id_to_builtin,
            even_and_odd_headers,
        );

        let uses_east_asia = Self::detect_east_asia(
            settings.as_ref(),
            normal.as_ref(),
            &headings,
            &custom_paragraphs,
        );

        let template = ExtractedTemplate {
            metadata,
            theme,
            settings,
            normal,
            headings,
            tocs,
            custom_paragraphs,
            custom_characters,
            sections,
            uses_east_asia,
            has_toc_field,
            total_original_sections,
            omitted_unused_styles,
        };
        Ok((template, self.notes))
    }

    fn parse_metadata(&self) -> Result<Option<ExtractedMetadata>, ExtractError> {
        let Some(xml) = self.archive.part_utf8("docProps/core.xml")? else {
            return Ok(None);
        };
        let root = XmlElement::parse("docProps/core.xml", xml)?;
        let title = root
            .child("title")
            .map(XmlElement::text_content)
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty());
        let authors: Vec<String> = root
            .child("creator")
            .map(XmlElement::text_content)
            .map(|raw| {
                raw.split(';')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default();
        let language = root
            .child("language")
            .map(XmlElement::text_content)
            .map(|s| s.trim().to_owned())
            .filter(|s| Self::is_well_formed_bcp47(s));

        let meta = ExtractedMetadata {
            title,
            authors,
            language,
        };
        Ok((!meta.is_empty()).then_some(meta))
    }

    fn parse_theme(&self) -> Result<Option<ExtractedTheme>, ExtractError> {
        let Some(xml) = self.archive.part_utf8("word/theme/theme1.xml")? else {
            return Ok(None);
        };
        let root = XmlElement::parse("word/theme/theme1.xml", xml)?;
        let Some(elements) = root.child("themeElements") else {
            return Ok(None);
        };
        let mut theme = ExtractedTheme::default();
        if let Some(clr_scheme) = elements.child("clrScheme")
            && let Some(accent1) = clr_scheme.child("accent1")
            && let Some(srgb) = accent1.child("srgbClr")
            && let Some(val) = srgb.val_attr()
        {
            theme.primary_color = Self::parse_rgb_hex(val);
        }
        if let Some(font_scheme) = elements.child("fontScheme") {
            if let Some(major) = font_scheme.child("majorFont") {
                theme.major_latin = Self::theme_font_typeface(major, "latin");
                theme.major_ea = Self::theme_font_typeface(major, "ea")
                    .or_else(|| Self::theme_script_font(major, "Hans"));
                theme.major_cs = Self::theme_font_typeface(major, "cs");
            }
            if let Some(minor) = font_scheme.child("minorFont") {
                theme.minor_latin = Self::theme_font_typeface(minor, "latin");
                theme.minor_ea = Self::theme_font_typeface(minor, "ea")
                    .or_else(|| Self::theme_script_font(minor, "Hans"));
                theme.minor_cs = Self::theme_font_typeface(minor, "cs");
            }
        }
        Ok(Some(theme))
    }

    fn theme_font_typeface(parent: &XmlElement, child: &str) -> Option<String> {
        let typeface = parent.child(child)?.attr("typeface")?.trim();
        Self::validate_font_name(typeface)
    }

    fn theme_script_font(parent: &XmlElement, script: &str) -> Option<String> {
        for elem in parent.children_named("font") {
            if elem.attr("script") == Some(script)
                && let Some(tf) = elem.attr("typeface")
            {
                return Self::validate_font_name(tf.trim());
            }
        }
        None
    }

    fn parse_settings(&self) -> Result<Option<ExtractedSettings>, ExtractError> {
        let Some(xml) = self.archive.part_utf8("word/settings.xml")? else {
            return Ok(None);
        };
        let root = XmlElement::parse("word/settings.xml", xml)?;
        let mut settings = ExtractedSettings::default();

        if let Some(tab) = root.child("defaultTabStop")
            && let Some(twips) = tab.u32_attr("val")
            && (1..=31_680).contains(&twips)
        {
            settings.default_tab_stop_twips = Some(twips);
        }
        if let Some(even_odd) = root.child("evenAndOddHeaders") {
            settings.even_and_odd_headers = even_odd.on_off();
        }
        if let Some(no_kern) = root.child("noPunctuationKerning") {
            settings.punctuation_kerning = Some(!no_kern.on_off());
        }
        if let Some(ctrl) = root.child("characterSpacingControl")
            && let Some(val) = ctrl.val_attr()
        {
            settings.punctuation_compression = match val {
                "doNotCompress" => Some("none"),
                "compressPunctuation" => Some("compress"),
                "compressPunctuationAndJapaneseKana" => Some("compress_and_kana"),
                _ => None,
            };
        }
        if let Some(compat) = root.child("compat")
            && let Some(fe) = compat.child("useFELayout")
            && fe.on_off()
        {
            settings.east_asia_layout = Some(true);
        }
        if let Some(lang) = root.child("themeFontLang") {
            if let Some(latin) = lang.attr("val").map(str::trim)
                && Self::is_well_formed_bcp47(latin)
            {
                settings.latin_language = Some(latin.to_owned());
            }
            if let Some(ea) = lang.attr("eastAsia").map(str::trim)
                && Self::is_well_formed_bcp47(ea)
            {
                settings.east_asia_language = Some(ea.to_owned());
            }
        }
        if let Some(math_pr) = root.child("mathPr") {
            let math = Self::parse_math_settings(math_pr);
            if math.has_any() {
                settings.math = Some(math);
            }
        }

        Ok(Some(settings))
    }

    fn parse_math_settings(math_pr: &XmlElement) -> ExtractedMathSettings {
        let mut math = ExtractedMathSettings::default();
        if let Some(font) = math_pr.child("mathFont").and_then(XmlElement::val_attr) {
            math.font = Self::validate_font_name(font.trim());
        }
        if let Some(brk) = math_pr.child("brkBin").and_then(XmlElement::val_attr) {
            math.break_binary = match brk {
                "before" => Some("before"),
                "after" => Some("after"),
                "repeat" => Some("repeat"),
                _ => None,
            };
        }
        if let Some(sub) = math_pr.child("brkBinSub").and_then(XmlElement::val_attr) {
            math.break_binary_sub = match sub {
                "--" => Some("minus_minus"),
                "-+" => Some("minus_plus"),
                "+-" => Some("plus_minus"),
                _ => None,
            };
        }
        if let Some(elem) = math_pr.child("smallFrac") {
            math.small_frac = Some(elem.on_off());
        }
        if let Some(elem) = math_pr.child("dispDef") {
            math.display_defaults = Some(elem.on_off());
        }
        if let Some(twips) = math_pr
            .child("lMargin")
            .and_then(|e| e.u32_attr("val"))
            .filter(|v| *v <= 31_680)
        {
            math.left_margin_twips = Some(twips);
        }
        if let Some(twips) = math_pr
            .child("rMargin")
            .and_then(|e| e.u32_attr("val"))
            .filter(|v| *v <= 31_680)
        {
            math.right_margin_twips = Some(twips);
        }
        if let Some(jc) = math_pr.child("defJc").and_then(XmlElement::val_attr) {
            math.default_alignment = match jc {
                "centerGroup" => Some("center_group"),
                "center" => Some("center"),
                "left" => Some("left"),
                "right" => Some("right"),
                _ => None,
            };
        }
        if let Some(twips) = math_pr
            .child("wrapIndent")
            .and_then(|e| e.u32_attr("val"))
            .filter(|v| *v <= 31_680)
        {
            math.wrap_indent_twips = Some(twips);
        }
        if let Some(lim) = math_pr.child("intLim").and_then(XmlElement::val_attr) {
            math.integral_limits = match lim {
                "subSup" => Some("sub_sup"),
                "undOvr" => Some("under_over"),
                _ => None,
            };
        }
        if let Some(lim) = math_pr.child("naryLim").and_then(XmlElement::val_attr) {
            math.nary_limits = match lim {
                "subSup" => Some("sub_sup"),
                "undOvr" => Some("under_over"),
                _ => None,
            };
        }
        math
    }

    fn parse_document_rels(&self) -> Result<HashMap<String, String>, ExtractError> {
        let mut rels = HashMap::new();
        let Some(xml) = self.archive.part_utf8("word/_rels/document.xml.rels")? else {
            return Ok(rels);
        };
        let root = XmlElement::parse("word/_rels/document.xml.rels", xml)?;
        for elem in root.children_named("Relationship") {
            let Some(id) = elem.attr("Id") else {
                continue;
            };
            let Some(target) = elem.attr("Target") else {
                continue;
            };
            if elem.attr("TargetMode") == Some("External") {
                continue;
            }
            rels.insert(id.to_owned(), DocxArchive::resolve_word_target(target));
        }
        Ok(rels)
    }

    fn collect_style_usage(node: &XmlElement, usage: &mut StyleUsage) {
        match node.local_name() {
            "pStyle" => {
                if let Some(val) = node.val_attr() {
                    *usage.paragraphs.entry(val.to_owned()).or_insert(0) += 1;
                }
            }
            "rStyle" => {
                if let Some(val) = node.val_attr() {
                    *usage.characters.entry(val.to_owned()).or_insert(0) += 1;
                }
            }
            _ => {}
        }
        for child in node.child_elements() {
            Self::collect_style_usage(child, usage);
        }
    }

    #[allow(clippy::type_complexity)]
    fn parse_styles(
        &mut self,
        theme: Option<&ExtractedTheme>,
        usage: &StyleUsage,
    ) -> Result<
        (
            Option<(Option<String>, Option<String>)>,
            Option<ExtractedParagraphStyle>,
            [Option<ExtractedParagraphStyle>; 9],
            [Option<ExtractedParagraphStyle>; 9],
            Vec<ExtractedCustomParagraphStyle>,
            Vec<ExtractedCustomCharacterStyle>,
            HashMap<String, String>,
            HashMap<String, BuiltinStyleTarget>,
            usize,
        ),
        ExtractError,
    > {
        let mut headings: [Option<ExtractedParagraphStyle>; 9] = std::array::from_fn(|_| None);
        let mut tocs: [Option<ExtractedParagraphStyle>; 9] = std::array::from_fn(|_| None);
        let mut style_id_to_dsl = HashMap::new();
        let mut style_id_to_builtin = HashMap::new();

        let Some(xml) = self.archive.part_utf8("word/styles.xml")? else {
            return Ok((
                None,
                None,
                headings,
                tocs,
                Vec::new(),
                Vec::new(),
                style_id_to_dsl,
                style_id_to_builtin,
                0,
            ));
        };
        let root = XmlElement::parse("word/styles.xml", xml)?;

        let mut doc_default_font = ExtractedFont::default();
        let mut doc_default_ppr = ExtractedParagraphFormat::default();
        let mut doc_default_langs: Option<(Option<String>, Option<String>)> = None;

        if let Some(defaults) = root.child("docDefaults") {
            if let Some(rpr) = defaults.child("rPrDefault").and_then(|e| e.child("rPr")) {
                doc_default_font = Self::parse_run_properties(rpr, theme);
                if let Some(lang) = rpr.child("lang") {
                    let latin = lang
                        .attr("val")
                        .map(str::trim)
                        .filter(|s| Self::is_well_formed_bcp47(s))
                        .map(str::to_owned);
                    let ea = lang
                        .attr("eastAsia")
                        .map(str::trim)
                        .filter(|s| Self::is_well_formed_bcp47(s))
                        .map(str::to_owned);
                    if latin.is_some() || ea.is_some() {
                        doc_default_langs = Some((latin, ea));
                    }
                }
            }
            if let Some(ppr) = defaults.child("pPrDefault").and_then(|e| e.child("pPr")) {
                doc_default_ppr = self.parse_paragraph_properties(ppr);
            }
        }

        let mut raw_styles: IndexMap<String, RawStyle> = IndexMap::new();
        for elem in root.children_named("style") {
            let Some(style_id) = elem.attr("styleId") else {
                continue;
            };
            let kind = elem.attr("type").unwrap_or("paragraph").to_owned();
            let name = elem
                .child("name")
                .and_then(XmlElement::val_attr)
                .unwrap_or(style_id)
                .to_owned();
            let based_on = elem
                .child("basedOn")
                .and_then(XmlElement::val_attr)
                .map(str::to_owned);
            let is_default = elem
                .attr("default")
                .is_some_and(|v| matches!(v.to_ascii_lowercase().as_str(), "1" | "true"));
            let font = elem
                .child("rPr")
                .map(|rpr| Self::parse_run_properties(rpr, theme))
                .unwrap_or_default();
            let paragraph = elem
                .child("pPr")
                .map(|ppr| self.parse_paragraph_properties(ppr))
                .unwrap_or_default();

            raw_styles.insert(
                style_id.to_owned(),
                RawStyle {
                    style_id: style_id.to_owned(),
                    kind,
                    name,
                    based_on,
                    is_default,
                    font,
                    paragraph,
                },
            );
        }

        // Identify Normal and built-in Heading1..9 / TOC1..9 style IDs.
        let mut normal_id: Option<String> = None;
        for (id, raw) in &raw_styles {
            if raw.kind != "paragraph" {
                continue;
            }
            if let Some(target) = Self::classify_builtin_paragraph_style(raw) {
                if target == BuiltinStyleTarget::Normal && normal_id.is_none() {
                    normal_id = Some(id.clone());
                }
                style_id_to_builtin.insert(id.clone(), target);
            }
        }
        // Fallback: default paragraph style is Normal.
        if normal_id.is_none() {
            for (id, raw) in &raw_styles {
                if raw.kind == "paragraph" && raw.is_default {
                    normal_id = Some(id.clone());
                    style_id_to_builtin.insert(id.clone(), BuiltinStyleTarget::Normal);
                    break;
                }
            }
        }

        // Build Normal by merging docDefaults beneath the Normal style itself.
        let mut normal_style = ExtractedParagraphStyle {
            font: doc_default_font,
            paragraph: doc_default_ppr,
        };
        if let Some(nid) = &normal_id
            && let Some(raw) = raw_styles.get(nid)
        {
            normal_style.font.overlay(&raw.font);
            normal_style.paragraph.overlay(&raw.paragraph);
        }
        let normal = (!normal_style.is_empty()).then_some(normal_style);

        // Extract built-in Headings and TOCs (flattening any non-Normal parent chain).
        for (id, target) in &style_id_to_builtin {
            let Some(raw) = raw_styles.get(id) else {
                continue;
            };
            match *target {
                BuiltinStyleTarget::Normal => {}
                BuiltinStyleTarget::Heading(idx) => {
                    let mut resolved =
                        Self::resolve_paragraph_style_chain(raw, &raw_styles, normal_id.as_deref());
                    // Omit redundant outline_level when it already matches the built-in heading level.
                    if resolved.paragraph.outline_level == Some((idx + 1) as u8) {
                        resolved.paragraph.outline_level = None;
                    }
                    if !resolved.is_empty() && headings[idx].is_none() {
                        headings[idx] = Some(resolved);
                    }
                }
                BuiltinStyleTarget::Toc(idx) => {
                    let resolved =
                        Self::resolve_paragraph_style_chain(raw, &raw_styles, normal_id.as_deref());
                    if !resolved.is_empty() && tocs[idx].is_none() {
                        tocs[idx] = Some(resolved);
                    }
                }
            }
        }

        // Extract custom paragraph & character styles.
        let mut used_dsl_names: HashSet<String> = HashSet::new();
        let mut custom_paragraphs = Vec::new();
        let mut custom_characters = Vec::new();
        let mut omitted_unused = 0usize;

        for (id, raw) in &raw_styles {
            if style_id_to_builtin.contains_key(id) {
                continue;
            }
            if raw.kind == "paragraph" {
                let count = usage.paragraphs.get(id).copied().unwrap_or(0);
                let is_core_role = Self::is_notable_paragraph_style(&raw.name);
                if !self.options.all_styles && count == 0 && !is_core_role {
                    omitted_unused += 1;
                    continue;
                }
                let resolved =
                    Self::resolve_paragraph_style_chain(raw, &raw_styles, normal_id.as_deref());
                if resolved.is_empty() && count == 0 {
                    omitted_unused += 1;
                    continue;
                }
                let dsl_name =
                    Self::allocate_dsl_style_name(&raw.name, &raw.style_id, &mut used_dsl_names);
                style_id_to_dsl.insert(id.clone(), dsl_name.clone());
                custom_paragraphs.push(ExtractedCustomParagraphStyle {
                    dsl_name,
                    word_name: raw.name.clone(),
                    usage_count: count,
                    style: resolved,
                });
            } else if raw.kind == "character" {
                if raw.is_default || raw.name.eq_ignore_ascii_case("Default Paragraph Font") {
                    continue;
                }
                let count = usage.characters.get(id).copied().unwrap_or(0);
                if !self.options.all_styles && count == 0 {
                    omitted_unused += 1;
                    continue;
                }
                let resolved_font = Self::resolve_character_style_chain(raw, &raw_styles);
                if resolved_font.is_empty() {
                    if count == 0 {
                        omitted_unused += 1;
                    }
                    continue;
                }
                let dsl_name =
                    Self::allocate_dsl_style_name(&raw.name, &raw.style_id, &mut used_dsl_names);
                custom_characters.push(ExtractedCustomCharacterStyle {
                    dsl_name,
                    word_name: raw.name.clone(),
                    usage_count: count,
                    font: resolved_font,
                });
            }
        }

        if omitted_unused > 0 {
            self.notes.push(ExtractNote::new(
                "styles",
                format!(
                    "omitted {omitted_unused} unused style(s) from styles.xml (pass `--all-styles` to include all)"
                ),
            ));
        }

        // Order custom paragraph styles by usage descending (keeping declaration order on ties)
        // so the most important body/header/footer styles appear near the top.
        custom_paragraphs.sort_by_key(|style| std::cmp::Reverse(style.usage_count));
        custom_characters.sort_by_key(|style| std::cmp::Reverse(style.usage_count));

        Ok((
            doc_default_langs,
            normal,
            headings,
            tocs,
            custom_paragraphs,
            custom_characters,
            style_id_to_dsl,
            style_id_to_builtin,
            omitted_unused,
        ))
    }

    fn classify_builtin_paragraph_style(raw: &RawStyle) -> Option<BuiltinStyleTarget> {
        let lower_name = raw.name.trim().to_ascii_lowercase();
        let lower_id = raw.style_id.trim().to_ascii_lowercase();
        if lower_name == "normal" || lower_id == "normal" {
            return Some(BuiltinStyleTarget::Normal);
        }
        for candidate in [lower_name.as_str(), lower_id.as_str()] {
            if let Some(rest) = candidate
                .strip_prefix("heading ")
                .or_else(|| candidate.strip_prefix("heading"))
                && rest.len() == 1
                && (b'1'..=b'9').contains(&rest.as_bytes()[0])
            {
                return Some(BuiltinStyleTarget::Heading(
                    (rest.as_bytes()[0] - b'1') as usize,
                ));
            }
            if let Some(rest) = candidate
                .strip_prefix("toc ")
                .or_else(|| candidate.strip_prefix("toc"))
                && rest.len() == 1
                && (b'1'..=b'9').contains(&rest.as_bytes()[0])
            {
                return Some(BuiltinStyleTarget::Toc(
                    (rest.as_bytes()[0] - b'1') as usize,
                ));
            }
        }
        None
    }

    fn is_notable_paragraph_style(name: &str) -> bool {
        let lower = name.trim().to_ascii_lowercase();
        matches!(
            lower.as_str(),
            "header" | "footer" | "caption" | "body text" | "title" | "subtitle"
        ) || matches!(name.trim(), "页眉" | "页脚" | "题注" | "正文")
    }

    fn resolve_paragraph_style_chain(
        style: &RawStyle,
        all: &IndexMap<String, RawStyle>,
        normal_id: Option<&str>,
    ) -> ExtractedParagraphStyle {
        let mut chain: Vec<&RawStyle> = Vec::new();
        let mut visited: HashSet<&str> = HashSet::new();
        let mut current = Some(style);
        while let Some(item) = current {
            if normal_id == Some(item.style_id.as_str()) {
                break;
            }
            if !visited.insert(item.style_id.as_str()) {
                break;
            }
            chain.push(item);
            current = item
                .based_on
                .as_deref()
                .and_then(|parent_id| all.get(parent_id))
                .filter(|parent| parent.kind == "paragraph");
        }
        chain.reverse();
        let mut combined = ExtractedParagraphStyle::default();
        for item in chain {
            combined.font.overlay(&item.font);
            combined.paragraph.overlay(&item.paragraph);
        }
        combined
    }

    fn resolve_character_style_chain(
        style: &RawStyle,
        all: &IndexMap<String, RawStyle>,
    ) -> ExtractedFont {
        let mut chain: Vec<&RawStyle> = Vec::new();
        let mut visited: HashSet<&str> = HashSet::new();
        let mut current = Some(style);
        while let Some(item) = current {
            if item.is_default || item.name.eq_ignore_ascii_case("Default Paragraph Font") {
                break;
            }
            if !visited.insert(item.style_id.as_str()) {
                break;
            }
            chain.push(item);
            current = item
                .based_on
                .as_deref()
                .and_then(|parent_id| all.get(parent_id))
                .filter(|parent| parent.kind == "character");
        }
        chain.reverse();
        let mut combined = ExtractedFont::default();
        for item in chain {
            combined.overlay(&item.font);
        }
        combined
    }

    fn allocate_dsl_style_name(
        word_name: &str,
        style_id: &str,
        used: &mut HashSet<String>,
    ) -> String {
        let base = Self::semantic_style_slug(word_name)
            .or_else(|| Self::ascii_slug(word_name))
            .or_else(|| Self::ascii_slug(style_id))
            .unwrap_or_else(|| "custom_style".to_owned());

        let safe = if Self::is_reserved_identifier(&base) {
            format!("s_{base}")
        } else if base.as_bytes().first().is_some_and(u8::is_ascii_digit) {
            format!("style_{base}")
        } else {
            base
        };

        if used.insert(safe.clone()) {
            return safe;
        }
        let mut suffix = 2usize;
        loop {
            let candidate = format!("{safe}_{suffix}");
            if used.insert(candidate.clone()) {
                return candidate;
            }
            suffix += 1;
        }
    }

    fn semantic_style_slug(word_name: &str) -> Option<String> {
        let trimmed = word_name.trim();
        let mapped = match trimmed {
            "页眉" => "header_bar",
            "页脚" => "footer_bar",
            "题注" => "caption_text",
            "正文" => "body_cn",
            "论文正文" => "body_thesis",
            "正正文" => "body_main",
            "正文文本" => "body_text",
            "正文文本缩进" | "正文缩进" => "body_indent",
            "表格内容" => "table_cell",
            "表头" => "table_header",
            "参考文献" => "ref_item",
            "脚注文本" => "footnote_text",
            "摘要" => "abstract_body",
            "目录" => "toc_item",
            "标题" => "doc_title",
            "副标题" => "doc_subtitle",
            "引用" => "quote_block",
            _ => match trimmed.to_ascii_lowercase().as_str() {
                "header" => "header_bar",
                "footer" => "footer_bar",
                "caption" => "caption_text",
                "title" => "doc_title",
                "subtitle" => "doc_subtitle",
                "normal" => "normal_custom",
                _ => return None,
            },
        };
        Some(mapped.to_owned())
    }

    fn ascii_slug(input: &str) -> Option<String> {
        let mut out = String::new();
        let mut prev_underscore = true;
        for ch in input.chars() {
            if ch.is_ascii_alphanumeric() {
                out.push(ch.to_ascii_lowercase());
                prev_underscore = false;
            } else if !prev_underscore && !out.is_empty() {
                out.push('_');
                prev_underscore = true;
            }
        }
        while out.ends_with('_') {
            out.pop();
        }
        if out.is_empty() { None } else { Some(out) }
    }

    fn is_reserved_identifier(name: &str) -> bool {
        matches!(
            name,
            "import"
                | "as"
                | "bibliography"
                | "metadata"
                | "settings"
                | "theme"
                | "style"
                | "preset"
                | "numbering"
                | "data_store"
                | "params"
                | "enum"
                | "let"
                | "fn"
                | "component"
                | "blocks"
                | "inline"
                | "if"
                | "else"
                | "for"
                | "in"
                | "match"
                | "true"
                | "false"
                | "none"
                | "normal"
                | "paragraph"
                | "character"
                | "table"
                | "page"
                | "doc_grid"
                | "styles"
                | "presets"
                | "word"
        )
    }

    fn parse_run_properties(rpr: &XmlElement, theme: Option<&ExtractedTheme>) -> ExtractedFont {
        let mut font = ExtractedFont::default();

        if let Some(rfonts) = rpr.child("rFonts") {
            let ascii = Self::resolve_font_slot(rfonts, "ascii", "asciiTheme", theme);
            let high_ansi = Self::resolve_font_slot(rfonts, "hAnsi", "hAnsiTheme", theme);
            let east_asia = Self::resolve_font_slot(rfonts, "eastAsia", "eastAsiaTheme", theme);
            let complex_script = Self::resolve_font_slot(rfonts, "cs", "cstheme", theme);
            let family = ExtractedFontFamily {
                ascii,
                high_ansi,
                east_asia,
                complex_script,
            };
            if !family.is_empty() {
                font.family = Some(family);
            }
        }

        if let Some(sz) = rpr
            .child("sz")
            .and_then(|e| e.u16_attr("val"))
            .or_else(|| rpr.child("szCs").and_then(|e| e.u16_attr("val")))
            && (2..=3_277).contains(&sz)
        {
            font.size_half_points = Some(sz);
        }

        font.bold = rpr.child_on_off("b");
        font.italic = rpr.child_on_off("i");
        font.all_caps = rpr.child_on_off("caps");
        font.small_caps = rpr.child_on_off("smallCaps");
        font.strikethrough = rpr.child_on_off("strike");
        font.double_strikethrough = rpr.child_on_off("dstrike");
        font.outline = rpr.child_on_off("outline");
        font.shadow = rpr.child_on_off("shadow");
        font.emboss = rpr.child_on_off("emboss");
        font.imprint = rpr.child_on_off("imprint");
        font.hidden = rpr.child_on_off("vanish");

        if let Some(color) = rpr.child("color") {
            if let Some(val) = color.val_attr() {
                font.color_rgb = Self::parse_rgb_hex(val);
            }
            if font.color_rgb.is_none()
                && color.attr("themeColor") == Some("accent1")
                && let Some(primary) = theme.and_then(|t| t.primary_color.as_ref())
            {
                font.color_rgb = Some(primary.clone());
            }
        }

        if let Some(spacing) = rpr.child("spacing").and_then(|e| e.i32_attr("val"))
            && (-31_680..=31_680).contains(&spacing)
        {
            font.spacing_twips = i16::try_from(spacing).ok();
        }
        if let Some(scale) = rpr.child("w").and_then(|e| e.u16_attr("val"))
            && (1..=600).contains(&scale)
        {
            font.scale_percent = Some(scale);
        }
        if let Some(kern) = rpr.child("kern").and_then(|e| e.u16_attr("val"))
            && kern <= 3_277
        {
            font.kerning_half_points = Some(kern);
        }
        if let Some(pos) = rpr.child("position").and_then(|e| e.i32_attr("val"))
            && let Ok(pos16) = i16::try_from(pos)
        {
            font.position_half_points = Some(pos16);
        }
        if let Some(fit) = rpr.child("fitText").and_then(|e| e.u32_attr("val"))
            && (1..=31_680).contains(&fit)
        {
            font.fit_width_twips = Some(fit);
        }
        if let Some(highlight) = rpr.child("highlight").and_then(XmlElement::val_attr) {
            font.highlight = Self::map_highlight(highlight);
        }
        if let Some(u_elem) = rpr.child("u")
            && let Some(val) = u_elem.val_attr()
            && let Some(mapped) = Self::map_underline(val)
        {
            font.underline = Some(mapped);
            if let Some(c) = u_elem.attr("color") {
                font.underline_color = Self::parse_auto_or_rgb(c);
            }
        }
        if let Some(va) = rpr.child("vertAlign").and_then(XmlElement::val_attr) {
            font.baseline = match va {
                "baseline" => Some("normal"),
                "superscript" => Some("superscript"),
                "subscript" => Some("subscript"),
                _ => None,
            };
        }
        if let Some(em) = rpr.child("em").and_then(XmlElement::val_attr) {
            font.emphasis_mark = match em {
                "none" => Some("none"),
                "dot" => Some("dot"),
                "comma" => Some("comma"),
                "circle" => Some("circle"),
                "underDot" => Some("under_dot"),
                _ => None,
            };
        }

        font.enforce_invariants();
        font
    }

    fn resolve_font_slot(
        rfonts: &XmlElement,
        literal_attr: &str,
        theme_attr: &str,
        theme: Option<&ExtractedTheme>,
    ) -> Option<String> {
        if let Some(raw) = rfonts.attr(literal_attr)
            && let Some(valid) = Self::validate_font_name(raw.trim())
        {
            return Some(valid);
        }
        if let Some(theme_key) = rfonts.attr(theme_attr)
            && let Some(resolved) = theme.and_then(|t| t.resolve_theme_font(theme_key))
        {
            return Self::validate_font_name(resolved);
        }
        None
    }

    fn parse_paragraph_properties(&mut self, ppr: &XmlElement) -> ExtractedParagraphFormat {
        let mut fmt = ExtractedParagraphFormat {
            keep_with_next: ppr.child_on_off("keepNext"),
            keep_together: ppr.child_on_off("keepLines"),
            page_break_before: ppr.child_on_off("pageBreakBefore"),
            widow_control: ppr.child_on_off("widowControl"),
            snap_to_grid: ppr.child_on_off("snapToGrid"),
            kinsoku: ppr.child_on_off("kinsoku"),
            word_wrap: ppr.child_on_off("wordWrap"),
            overflow_punctuation: ppr.child_on_off("overflowPunct"),
            top_line_punctuation: ppr.child_on_off("topLinePunct"),
            auto_space_latin_asian: ppr.child_on_off("autoSpaceDE"),
            auto_space_asian_numbers: ppr.child_on_off("autoSpaceDN"),
            adjust_right_indent: ppr.child_on_off("adjustRightInd"),
            contextual_spacing: ppr.child_on_off("contextualSpacing"),
            ..ExtractedParagraphFormat::default()
        };

        if let Some(suppress_ln) = ppr.child_on_off("suppressLineNumbers") {
            fmt.line_numbering = Some(if suppress_ln { "suppress" } else { "include" });
        }
        if let Some(suppress_hy) = ppr.child_on_off("suppressAutoHyphens") {
            fmt.hyphenation = Some(if suppress_hy { "none" } else { "auto" });
        }
        if let Some(bidi) = ppr.child_on_off("bidi") {
            fmt.direction = Some(if bidi { "rtl" } else { "ltr" });
        }
        if let Some(jc) = ppr.child("jc").and_then(XmlElement::val_attr) {
            fmt.alignment = match jc {
                "left" | "start" => Some("left"),
                "center" => Some("center"),
                "right" | "end" => Some("right"),
                "both" => Some("justified"),
                "distribute" => Some("distributed"),
                _ => None,
            };
        }
        if let Some(td) = ppr.child("textDirection").and_then(XmlElement::val_attr) {
            fmt.text_direction = match td {
                "lrTb" => Some("horizontal"),
                "tbRl" => Some("vertical"),
                "btLr" => Some("bottom_to_top"),
                "lrTbV" => Some("horizontal_rotated"),
                "tbRlV" => Some("vertical_rotated"),
                "tbLrV" => Some("vertical_left_to_right_rotated"),
                _ => None,
            };
        }
        if let Some(ta) = ppr.child("textAlignment").and_then(XmlElement::val_attr) {
            fmt.text_alignment = match ta {
                "auto" => Some("auto"),
                "top" => Some("top"),
                "center" => Some("center"),
                "baseline" => Some("baseline"),
                "bottom" => Some("bottom"),
                _ => None,
            };
        }
        if let Some(lvl) = ppr.child("outlineLvl").and_then(|e| e.u16_attr("val")) {
            fmt.outline_level = match lvl {
                0..=8 => Some((lvl + 1) as u8),
                9 => Some(0), // .body
                _ => None,
            };
        }

        if let Some(ind) = ppr.child("ind") {
            let mut indent = ExtractedIndentation::default();
            if let Some(v) = ind.i32_attr("start").or_else(|| ind.i32_attr("left"))
                && (-31_680..=31_680).contains(&v)
            {
                indent.start_twips = Some(v);
            }
            if let Some(v) = ind
                .u32_attr("startChars")
                .or_else(|| ind.u32_attr("leftChars"))
            {
                indent.start_chars_hundredths = Some(v);
            }
            if let Some(v) = ind.i32_attr("end").or_else(|| ind.i32_attr("right"))
                && (-31_680..=31_680).contains(&v)
            {
                indent.end_twips = Some(v);
            }
            if let Some(v) = ind
                .u32_attr("endChars")
                .or_else(|| ind.u32_attr("rightChars"))
            {
                indent.end_chars_hundredths = Some(v);
            }
            if let Some(v) = ind.u32_attr("firstLine")
                && v <= 31_680
            {
                indent.first_line_twips = Some(v);
            }
            if let Some(v) = ind.u32_attr("firstLineChars") {
                indent.first_line_chars_hundredths = Some(v);
            }
            if let Some(v) = ind.u32_attr("hanging")
                && v <= 31_680
            {
                indent.hanging_twips = Some(v);
            }
            if let Some(v) = ind.u32_attr("hangingChars") {
                indent.hanging_chars_hundredths = Some(v);
            }
            indent.enforce_invariants();
            fmt.indentation = indent;
        }

        if let Some(sp) = ppr.child("spacing") {
            let mut spacing = ExtractedSpacing::default();
            if let Some(v) = sp.u32_attr("before")
                && v <= 31_680
            {
                spacing.before_twips = Some(v);
            }
            if let Some(v) = sp.u32_attr("beforeLines")
                && v <= 31_680
            {
                spacing.before_lines_hundredths = Some(v);
            }
            if let Some(v) = sp.u32_attr("after")
                && v <= 31_680
            {
                spacing.after_twips = Some(v);
            }
            if let Some(v) = sp.u32_attr("afterLines")
                && v <= 31_680
            {
                spacing.after_lines_hundredths = Some(v);
            }
            if let Some(line_val) = sp.u32_attr("line")
                && line_val > 0
            {
                let rule = sp.attr("lineRule").unwrap_or("auto");
                spacing.line = match rule {
                    "exact" if line_val <= 31_680 => {
                        Some(ExtractedLineSpacing::ExactTwips(line_val))
                    }
                    "atLeast" if line_val <= 31_680 => {
                        Some(ExtractedLineSpacing::AtLeastTwips(line_val))
                    }
                    "auto" => Some(ExtractedLineSpacing::Multiple240ths(line_val)),
                    _ => None,
                };
            }
            fmt.spacing = spacing;
        }

        if let Some(pbdr) = ppr.child("pBdr") {
            fmt.borders = ExtractedBorders {
                top: pbdr.child("top").and_then(|e| self.parse_border(e)),
                left: pbdr
                    .child("left")
                    .or_else(|| pbdr.child("start"))
                    .and_then(|e| self.parse_border(e)),
                bottom: pbdr.child("bottom").and_then(|e| self.parse_border(e)),
                right: pbdr
                    .child("right")
                    .or_else(|| pbdr.child("end"))
                    .and_then(|e| self.parse_border(e)),
                between: pbdr.child("between").and_then(|e| self.parse_border(e)),
                bar: pbdr.child("bar").and_then(|e| self.parse_border(e)),
            };
        }

        if let Some(shd) = ppr.child("shd")
            && let Some(val) = shd.val_attr()
            && val != "nil"
            && let Some(pattern) = Self::map_shading_pattern(val)
        {
            let fill = shd.attr("fill").and_then(Self::parse_auto_or_rgb);
            let color = shd.attr("color").and_then(Self::parse_auto_or_rgb);
            fmt.shading = Some(ExtractedShading {
                pattern,
                fill,
                color,
            });
        }

        if let Some(tabs_elem) = ppr.child("tabs") {
            let mut dedup: BTreeMap<u32, ExtractedTabStop> = BTreeMap::new();
            for tab in tabs_elem.children_named("tab") {
                let Some(pos) = tab
                    .i32_attr("pos")
                    .and_then(|v| (v > 0 && v <= 31_680).then_some(v as u32))
                else {
                    continue;
                };
                let Some(val) = tab.val_attr() else {
                    continue;
                };
                let Some(alignment) = Self::map_tab_alignment(val) else {
                    continue;
                };
                let leader = tab.attr("leader").and_then(Self::map_tab_leader);
                dedup.insert(
                    pos,
                    ExtractedTabStop {
                        position_twips: pos,
                        alignment,
                        leader,
                    },
                );
            }
            fmt.tabs = dedup.into_values().collect();
        }

        fmt
    }

    fn parse_border(&mut self, elem: &XmlElement) -> Option<ExtractedBorder> {
        let raw_val = elem.val_attr()?;
        if raw_val == "nil" {
            return None;
        }
        let Some(style) = Self::map_border_style(raw_val) else {
            self.notes.push(ExtractNote::new(
                "borders",
                format!("skipped unsupported OOXML border style `{raw_val}`"),
            ));
            return None;
        };
        let size_eighth_pts = if style == "none" {
            None
        } else {
            elem.u32_attr("sz")
                .filter(|sz| (2..=96).contains(sz))
                .map(|sz| sz as u8)
        };
        let space_pts = elem
            .u32_attr("space")
            .filter(|sp| *sp <= 31)
            .map(|sp| sp as u8);
        let color = elem.attr("color").and_then(Self::parse_auto_or_rgb);
        Some(ExtractedBorder {
            style,
            size_eighth_pts,
            space_pts,
            color,
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn parse_sections(
        &mut self,
        doc_root: &XmlElement,
        rels: &HashMap<String, String>,
        hf_xmls: &HashMap<String, XmlElement>,
        theme: Option<&ExtractedTheme>,
        style_id_to_dsl: &HashMap<String, String>,
        style_id_to_builtin: &HashMap<String, BuiltinStyleTarget>,
        even_and_odd_headers: bool,
    ) -> (Vec<ExtractedSection>, usize, bool) {
        let Some(body) = doc_root.child("body") else {
            return (Vec::new(), 0, false);
        };

        let mut raw_sections: Vec<(&XmlElement, Option<String>)> = Vec::new();
        let mut current_heading: Option<String> = None;
        let mut has_toc_field = false;

        for child in body.child_elements() {
            match child.local_name() {
                "p" => {
                    if !has_toc_field && Self::element_contains_toc_field(child) {
                        has_toc_field = true;
                    }
                    if current_heading.is_none()
                        && let Some(ppr) = child.child("pPr")
                        && let Some(pstyle) = ppr.child("pStyle").and_then(XmlElement::val_attr)
                        && matches!(
                            style_id_to_builtin.get(pstyle),
                            Some(BuiltinStyleTarget::Heading(0..=2))
                        )
                    {
                        let text = Self::paragraph_plain_text(child);
                        let trimmed = text.trim();
                        if !trimmed.is_empty() {
                            current_heading = Some(Self::truncate_label(trimmed, 24));
                        }
                    }
                    if let Some(sect_pr) = child.child("pPr").and_then(|ppr| ppr.child("sectPr")) {
                        raw_sections.push((sect_pr, current_heading.take()));
                    }
                }
                "sdt" => {
                    if !has_toc_field && Self::element_contains_toc_field(child) {
                        has_toc_field = true;
                    }
                }
                "sectPr" => {
                    raw_sections.push((child, current_heading.take()));
                }
                _ => {}
            }
        }

        let total_original = raw_sections.len();
        let mut parsed_sections: Vec<ExtractedSection> = Vec::with_capacity(total_original);
        // Track active linked headers/footers across sections for link-to-previous resolution.
        let mut prev_headers: [Option<ExtractedHeaderFooter>; 3] = [None, None, None];
        let mut prev_footers: [Option<ExtractedHeaderFooter>; 3] = [None, None, None];

        for (idx, (sect_pr, sample_heading)) in raw_sections.into_iter().enumerate() {
            let section_num = idx + 1;
            let break_type = sect_pr
                .child("type")
                .and_then(XmlElement::val_attr)
                .and_then(|val| match val {
                    "nextPage" => Some("next_page"),
                    "continuous" => Some("continuous"),
                    "evenPage" => Some("even_page"),
                    "oddPage" => Some("odd_page"),
                    _ => None,
                });

            let page = Self::parse_page_setup(sect_pr);
            let doc_grid = Self::parse_doc_grid(sect_pr);
            let columns = Self::parse_columns(sect_pr);
            let line_numbering = Self::parse_line_numbering(sect_pr);
            let page_numbering = Self::parse_page_numbering(sect_pr);
            let title_pg = sect_pr.child_on_off("titlePg");

            let mut cur_headers: [Option<ExtractedHeaderFooter>; 3] = [None, None, None];
            for href in sect_pr.children_named("headerReference") {
                let Some(slot) = href.attr("type").and_then(HeaderFooterSlot::from_ooxml) else {
                    continue;
                };
                let Some(rid) = href.attr("id") else {
                    continue;
                };
                let Some(part_path) = rels.get(rid) else {
                    continue;
                };
                let Some(xml_root) = hf_xmls.get(part_path) else {
                    continue;
                };
                let paragraphs = self.parse_header_footer_part(
                    xml_root,
                    theme,
                    style_id_to_dsl,
                    style_id_to_builtin,
                );
                cur_headers[Self::slot_idx(slot)] =
                    Some(ExtractedHeaderFooter { slot, paragraphs });
            }

            let mut cur_footers: [Option<ExtractedHeaderFooter>; 3] = [None, None, None];
            for fref in sect_pr.children_named("footerReference") {
                let Some(slot) = fref.attr("type").and_then(HeaderFooterSlot::from_ooxml) else {
                    continue;
                };
                let Some(rid) = fref.attr("id") else {
                    continue;
                };
                let Some(part_path) = rels.get(rid) else {
                    continue;
                };
                let Some(xml_root) = hf_xmls.get(part_path) else {
                    continue;
                };
                let paragraphs = self.parse_header_footer_part(
                    xml_root,
                    theme,
                    style_id_to_dsl,
                    style_id_to_builtin,
                );
                cur_footers[Self::slot_idx(slot)] =
                    Some(ExtractedHeaderFooter { slot, paragraphs });
            }

            // Inherit omitted header/footer slots from previous section (Word "Link to Previous"),
            // but only emit `.first` when titlePg (or an explicit `.first` reference) is active,
            // and only emit `.even` when evenAndOddHeaders (or an explicit `.even` reference) is active.
            let explicit_first = cur_headers[0].is_some() || cur_footers[0].is_some();
            let explicit_even = cur_headers[2].is_some() || cur_footers[2].is_some();
            let first_active = title_pg == Some(true) || explicit_first;
            let even_active = even_and_odd_headers || explicit_even;

            for slot_i in 0..3 {
                if cur_headers[slot_i].is_none() && prev_headers[slot_i].is_some() {
                    cur_headers[slot_i] = prev_headers[slot_i].clone();
                } else if cur_headers[slot_i].is_some() {
                    prev_headers[slot_i] = cur_headers[slot_i].clone();
                }
                if cur_footers[slot_i].is_none() && prev_footers[slot_i].is_some() {
                    cur_footers[slot_i] = prev_footers[slot_i].clone();
                } else if cur_footers[slot_i].is_some() {
                    prev_footers[slot_i] = cur_footers[slot_i].clone();
                }
            }

            if !first_active {
                cur_headers[0] = None;
                cur_footers[0] = None;
            }
            if !even_active {
                cur_headers[2] = None;
                cur_footers[2] = None;
            }

            let headers: Vec<ExtractedHeaderFooter> = cur_headers.into_iter().flatten().collect();
            let footers: Vec<ExtractedHeaderFooter> = cur_footers.into_iter().flatten().collect();

            // Enforce Word DSL rule: different_first_page cannot be false if a `.first` region exists.
            let has_first = headers.iter().any(|h| h.slot == HeaderFooterSlot::First)
                || footers.iter().any(|f| f.slot == HeaderFooterSlot::First);
            let different_first_page = if has_first {
                Some(true)
            } else {
                title_pg.filter(|enabled| *enabled)
            };

            parsed_sections.push(ExtractedSection {
                index_range: (section_num, section_num),
                sample_heading,
                break_type,
                page,
                doc_grid,
                columns,
                line_numbering,
                page_numbering,
                different_first_page,
                headers,
                footers,
            });
        }

        if self.options.all_sections || parsed_sections.len() <= 1 {
            return (parsed_sections, total_original, has_toc_field);
        }

        // Collapse consecutive sections with identical layout & headers/footers.
        let mut merged: Vec<ExtractedSection> = Vec::new();
        for section in parsed_sections {
            if let Some(last) = merged.last_mut()
                && last.layout_equivalent(&section)
            {
                last.index_range.1 = section.index_range.1;
                if last.sample_heading.is_none() {
                    last.sample_heading = section.sample_heading;
                }
                continue;
            }
            merged.push(section);
        }

        if merged.len() < total_original {
            self.notes.push(ExtractNote::new(
                "sections",
                format!(
                    "collapsed {total_original} Word sections into {} distinct layout section(s) (pass `--all-sections` to keep every section)",
                    merged.len()
                ),
            ));
        }

        (merged, total_original, has_toc_field)
    }

    fn slot_idx(slot: HeaderFooterSlot) -> usize {
        match slot {
            HeaderFooterSlot::First => 0,
            HeaderFooterSlot::Default => 1,
            HeaderFooterSlot::Even => 2,
        }
    }

    fn parse_page_setup(sect_pr: &XmlElement) -> Option<ExtractedPageSetup> {
        let pg_sz = sect_pr.child("pgSz");
        let pg_mar = sect_pr.child("pgMar");
        if pg_sz.is_none() && pg_mar.is_none() {
            return None;
        }
        // Default to A4 (11906 x 16838 twips) and 1in (1440 twips) margins if one element is absent.
        let width_twips = pg_sz
            .and_then(|e| e.u32_attr("w"))
            .filter(|v| (1..=31_680).contains(v))
            .unwrap_or(11_906);
        let height_twips = pg_sz
            .and_then(|e| e.u32_attr("h"))
            .filter(|v| (1..=31_680).contains(v))
            .unwrap_or(16_838);
        // Portrait is the default orientation in OOXML and Word DSL; only record explicit landscape
        // so sections with explicit `orient="portrait"` and omitted `orient` share one page preset.
        let orientation = pg_sz
            .and_then(|e| e.attr("orient"))
            .filter(|v| *v == "landscape" && width_twips >= height_twips)
            .map(|_| "landscape");

        let margin_top_twips = pg_mar
            .and_then(|e| e.u32_attr("top"))
            .filter(|v| *v <= 31_680)
            .unwrap_or(1_440);
        let margin_right_twips = pg_mar
            .and_then(|e| e.u32_attr("right"))
            .filter(|v| *v <= 31_680)
            .unwrap_or(1_440);
        let margin_bottom_twips = pg_mar
            .and_then(|e| e.u32_attr("bottom"))
            .filter(|v| *v <= 31_680)
            .unwrap_or(1_440);
        let margin_left_twips = pg_mar
            .and_then(|e| e.u32_attr("left"))
            .filter(|v| *v <= 31_680)
            .unwrap_or(1_440);
        let header_distance_twips = pg_mar
            .and_then(|e| e.u32_attr("header"))
            .filter(|v| *v <= 31_680)
            .unwrap_or(720);
        let footer_distance_twips = pg_mar
            .and_then(|e| e.u32_attr("footer"))
            .filter(|v| *v <= 31_680)
            .unwrap_or(720);
        let gutter_twips = pg_mar
            .and_then(|e| e.u32_attr("gutter"))
            .filter(|v| *v <= 31_680)
            .unwrap_or(0);
        let mirror_margins = sect_pr.child_on_off("mirrorMargins");

        Some(ExtractedPageSetup {
            width_twips,
            height_twips,
            orientation,
            margin_top_twips,
            margin_right_twips,
            margin_bottom_twips,
            margin_left_twips,
            header_distance_twips,
            footer_distance_twips,
            gutter_twips,
            mirror_margins,
        })
    }

    fn parse_doc_grid(sect_pr: &XmlElement) -> Option<ExtractedDocGrid> {
        let elem = sect_pr.child("docGrid")?;
        let grid_type = elem.attr("type").and_then(|v| match v {
            "default" => Some("default"),
            "lines" => Some("lines"),
            "linesAndChars" => Some("lines_and_chars"),
            "snapToChars" => Some("snap_to_chars"),
            _ => None,
        });
        let line_pitch_twips = elem
            .u32_attr("linePitch")
            .filter(|v| (1..=31_680).contains(v));
        let char_space = elem.i32_attr("charSpace");
        let grid = ExtractedDocGrid {
            grid_type,
            line_pitch_twips,
            char_space,
        };
        (!grid.is_empty()).then_some(grid)
    }

    fn parse_columns(sect_pr: &XmlElement) -> Option<ExtractedColumns> {
        let cols = sect_pr.child("cols")?;
        let count = cols.u16_attr("num").unwrap_or(1);
        if count <= 1 {
            return None;
        }
        let spacing_twips = cols.u32_attr("space").filter(|v| *v <= 31_680);
        let separator = cols
            .attr("sep")
            .map(|v| !matches!(v.to_ascii_lowercase().as_str(), "0" | "false" | "off"));
        Some(ExtractedColumns {
            count: count.min(45),
            spacing_twips,
            separator,
        })
    }

    fn parse_line_numbering(sect_pr: &XmlElement) -> Option<ExtractedLineNumbering> {
        let ln = sect_pr.child("lnNumType")?;
        let count_by = ln.u16_attr("countBy").filter(|v| (1..=100).contains(v));
        let start = ln.u16_attr("start").filter(|v| *v >= 1);
        let restart = ln.attr("restart").and_then(|v| match v {
            "continuous" => Some("continuous"),
            "newPage" => Some("page"),
            "newSection" => Some("section"),
            _ => None,
        });
        let distance_twips = ln.u32_attr("distance").filter(|v| *v <= 31_680);
        if count_by.is_none() && start.is_none() && restart.is_none() && distance_twips.is_none() {
            return None;
        }
        Some(ExtractedLineNumbering {
            count_by,
            start,
            restart,
            distance_twips,
        })
    }

    fn parse_page_numbering(sect_pr: &XmlElement) -> Option<ExtractedPageNumbering> {
        let elem = sect_pr.child("pgNumType")?;
        let format = elem.attr("fmt").and_then(|v| match v {
            "decimal" => Some("decimal"),
            "upperRoman" => Some("upper_roman"),
            "lowerRoman" => Some("lower_roman"),
            "upperLetter" => Some("upper_letter"),
            "lowerLetter" => Some("lower_letter"),
            _ => None,
        });
        let start = elem.u16_attr("start").filter(|v| *v <= 32_767);
        let pn = ExtractedPageNumbering { format, start };
        (!pn.is_empty()).then_some(pn)
    }

    fn parse_header_footer_part(
        &mut self,
        root: &XmlElement,
        theme: Option<&ExtractedTheme>,
        style_id_to_dsl: &HashMap<String, String>,
        style_id_to_builtin: &HashMap<String, BuiltinStyleTarget>,
    ) -> Vec<ExtractedHeaderParagraph> {
        let mut paragraphs = Vec::new();
        for p in root.children_named("p") {
            let parsed =
                self.parse_header_paragraph(p, theme, style_id_to_dsl, style_id_to_builtin);
            paragraphs.push(parsed);
        }
        // If every direct paragraph is visually empty, also check for Word page-number textboxes
        // (`txbxContent`) inside the header/footer part before treating it as empty.
        if paragraphs
            .iter()
            .all(ExtractedHeaderParagraph::is_visually_empty)
        {
            let mut txbx_paragraphs = Vec::new();
            Self::collect_txbx_paragraphs(root, &mut txbx_paragraphs);
            if !txbx_paragraphs.is_empty() {
                let mut extracted = Vec::new();
                for p in txbx_paragraphs {
                    let parsed =
                        self.parse_header_paragraph(p, theme, style_id_to_dsl, style_id_to_builtin);
                    if !parsed.is_visually_empty() {
                        extracted.push(parsed);
                    }
                }
                if !extracted.is_empty() {
                    return extracted;
                }
            }
            return Vec::new();
        }
        paragraphs
    }

    fn collect_txbx_paragraphs<'b>(node: &'b XmlElement, out: &mut Vec<&'b XmlElement>) {
        // Avoid duplicating AlternateContent Fallback when Choice already exists.
        if node.local_name() == "Fallback" {
            return;
        }
        if node.local_name() == "txbxContent" {
            for p in node.children_named("p") {
                out.push(p);
            }
            return;
        }
        for child in node.child_elements() {
            Self::collect_txbx_paragraphs(child, out);
        }
    }

    fn parse_header_paragraph(
        &mut self,
        p: &XmlElement,
        theme: Option<&ExtractedTheme>,
        style_id_to_dsl: &HashMap<String, String>,
        style_id_to_builtin: &HashMap<String, BuiltinStyleTarget>,
    ) -> ExtractedHeaderParagraph {
        let mut style_dsl_name = None;
        let mut format = ExtractedParagraphFormat::default();

        if let Some(ppr) = p.child("pPr") {
            if let Some(sid) = ppr.child("pStyle").and_then(XmlElement::val_attr) {
                style_dsl_name = style_id_to_dsl.get(sid).cloned();
            }
            format = self.parse_paragraph_properties(ppr);
        }

        let mut inlines = Vec::new();
        let mut field_depth = 0usize;
        let mut in_field_result = false;
        let mut field_instr = String::new();
        let mut field_cached = String::new();

        for child in p.child_elements() {
            match child.local_name() {
                "fldSimple" => {
                    if let Some(instr) = child.attr("instr") {
                        let cached = Self::paragraph_plain_text(child);
                        self.push_decoded_field(
                            instr,
                            &cached,
                            style_id_to_dsl,
                            style_id_to_builtin,
                            &mut inlines,
                        );
                    }
                }
                "r" => {
                    let run_font = child
                        .child("rPr")
                        .map(|rpr| Self::parse_run_properties(rpr, theme))
                        .unwrap_or_default();
                    for sub in child.child_elements() {
                        match sub.local_name() {
                            "fldChar" => match sub.attr("fldCharType") {
                                Some("begin") => {
                                    field_depth += 1;
                                    if field_depth == 1 {
                                        in_field_result = false;
                                        field_instr.clear();
                                        field_cached.clear();
                                    }
                                }
                                Some("separate") if field_depth == 1 => {
                                    in_field_result = true;
                                }
                                Some("end") if field_depth > 0 => {
                                    if field_depth == 1 {
                                        self.push_decoded_field(
                                            &field_instr,
                                            &field_cached,
                                            style_id_to_dsl,
                                            style_id_to_builtin,
                                            &mut inlines,
                                        );
                                        field_instr.clear();
                                        field_cached.clear();
                                        in_field_result = false;
                                    }
                                    field_depth -= 1;
                                }
                                _ => {}
                            },
                            "instrText" if field_depth == 1 && !in_field_result => {
                                field_instr.push_str(&sub.text_content());
                            }
                            "t" => {
                                let text = sub.text_content();
                                if field_depth > 0 {
                                    if field_depth == 1 && in_field_result {
                                        field_cached.push_str(&text);
                                    }
                                } else if !text.is_empty() {
                                    Self::push_run_text(&mut inlines, text, &run_font);
                                }
                            }
                            "tab" if field_depth == 0 => {
                                inlines.push(ExtractedInline::Tab);
                            }
                            "br" if field_depth == 0 => {
                                if sub.attr("type").is_none() {
                                    inlines.push(ExtractedInline::LineBreak);
                                }
                            }
                            "sym" if field_depth == 0 => {
                                if let (Some(font_name), Some(code)) =
                                    (sub.attr("font"), sub.attr("char"))
                                    && let Some(valid_font) =
                                        Self::validate_font_name(font_name.trim())
                                    && Self::is_valid_symbol_hex(code.trim())
                                {
                                    inlines.push(ExtractedInline::Symbol {
                                        font: valid_font,
                                        char_hex: code.trim().to_ascii_uppercase(),
                                    });
                                }
                            }
                            _ => {}
                        }
                    }
                }
                "sdt" => {
                    // Unwrap SDTs inside headers/footers (e.g. Word built-in Page Number gallery).
                    if let Some(content) = child.child("sdtContent") {
                        for inner_p in content.children_named("p") {
                            let nested = self.parse_header_paragraph(
                                inner_p,
                                theme,
                                style_id_to_dsl,
                                style_id_to_builtin,
                            );
                            inlines.extend(nested.inlines);
                        }
                        // Also handle inline SDTs wrapping runs directly.
                        let synthetic = XmlElement::from_children_like(content);
                        if content.child("p").is_none() {
                            let nested = self.parse_header_paragraph(
                                &synthetic,
                                theme,
                                style_id_to_dsl,
                                style_id_to_builtin,
                            );
                            inlines.extend(nested.inlines);
                        }
                    }
                }
                _ => {}
            }
        }

        ExtractedHeaderParagraph {
            style_dsl_name,
            format,
            inlines,
        }
    }

    fn push_run_text(inlines: &mut Vec<ExtractedInline>, text: String, font: &ExtractedFont) {
        if font.is_empty() {
            if let Some(ExtractedInline::Text(prev)) = inlines.last_mut() {
                prev.push_str(&text);
            } else {
                inlines.push(ExtractedInline::Text(text));
            }
        } else if let Some(ExtractedInline::StyledText {
            text: prev,
            font: prev_font,
        }) = inlines.last_mut()
            && prev_font.as_ref() == font
        {
            prev.push_str(&text);
        } else {
            inlines.push(ExtractedInline::StyledText {
                text,
                font: Box::new(font.clone()),
            });
        }
    }

    fn push_decoded_field(
        &mut self,
        instr: &str,
        cached: &str,
        style_id_to_dsl: &HashMap<String, String>,
        style_id_to_builtin: &HashMap<String, BuiltinStyleTarget>,
        inlines: &mut Vec<ExtractedInline>,
    ) {
        let trimmed = instr.trim();
        let upper = trimmed.to_ascii_uppercase();
        let keyword = upper.split_whitespace().next().unwrap_or("");
        match keyword {
            "PAGE" => {
                inlines.push(ExtractedInline::PageField);
            }
            "NUMPAGES" => {
                inlines.push(ExtractedInline::PagesField);
            }
            "STYLEREF" => {
                let rest = trimmed[keyword.len()..].trim();
                let include_number = rest.contains("\\n") || rest.contains("\\N");
                let arg = Self::extract_first_field_arg(rest);
                let target =
                    Self::resolve_style_ref_arg(&arg, style_id_to_dsl, style_id_to_builtin);
                inlines.push(ExtractedInline::StyleRef {
                    target,
                    number: include_number,
                });
            }
            _ => {
                if !cached.trim().is_empty() {
                    inlines.push(ExtractedInline::Text(cached.to_owned()));
                }
                if !keyword.is_empty() {
                    self.notes.push(ExtractNote::new(
                        "headers/footers",
                        format!("kept cached text for unsupported header/footer field `{keyword}`"),
                    ));
                }
            }
        }
    }

    fn extract_first_field_arg(rest: &str) -> String {
        let trimmed = rest.trim_start();
        if let Some(after_quote) = trimmed.strip_prefix('"') {
            if let Some(end) = after_quote.find('"') {
                return after_quote[..end].to_owned();
            }
            return after_quote.to_owned();
        }
        trimmed.split_whitespace().next().unwrap_or("").to_owned()
    }

    fn resolve_style_ref_arg(
        arg: &str,
        style_id_to_dsl: &HashMap<String, String>,
        style_id_to_builtin: &HashMap<String, BuiltinStyleTarget>,
    ) -> ExtractedStyleRefTarget {
        let trimmed = arg.trim();
        if trimmed.len() == 1 && (b'1'..=b'9').contains(&trimmed.as_bytes()[0]) {
            return ExtractedStyleRefTarget::Heading(trimmed.as_bytes()[0] - b'0');
        }
        let lower = trimmed.to_ascii_lowercase();
        if lower == "normal" || trimmed == "正文" {
            return ExtractedStyleRefTarget::Normal;
        }
        if let Some(rest) = lower
            .strip_prefix("heading ")
            .or_else(|| lower.strip_prefix("heading"))
            && rest.len() == 1
            && (b'1'..=b'9').contains(&rest.as_bytes()[0])
        {
            return ExtractedStyleRefTarget::Heading(rest.as_bytes()[0] - b'0');
        }
        if let Some(rest) = trimmed
            .strip_prefix("标题 ")
            .or_else(|| trimmed.strip_prefix("标题"))
            && rest.len() == 1
            && (b'1'..=b'9').contains(&rest.as_bytes()[0])
        {
            return ExtractedStyleRefTarget::Heading(rest.as_bytes()[0] - b'0');
        }
        if let Some(builtin) = style_id_to_builtin.get(trimmed) {
            return match builtin {
                BuiltinStyleTarget::Normal => ExtractedStyleRefTarget::Normal,
                BuiltinStyleTarget::Heading(idx) => {
                    ExtractedStyleRefTarget::Heading((*idx + 1) as u8)
                }
                BuiltinStyleTarget::Toc(_) => ExtractedStyleRefTarget::Heading(1),
            };
        }
        if let Some(dsl_name) = style_id_to_dsl.get(trimmed) {
            return ExtractedStyleRefTarget::Custom(dsl_name.clone());
        }
        ExtractedStyleRefTarget::Heading(1)
    }

    fn element_contains_toc_field(elem: &XmlElement) -> bool {
        if elem.local_name() == "instrText"
            && elem
                .text_content()
                .trim_start()
                .to_ascii_uppercase()
                .starts_with("TOC")
        {
            return true;
        }
        if elem.local_name() == "fldSimple"
            && elem
                .attr("instr")
                .is_some_and(|i| i.trim_start().to_ascii_uppercase().starts_with("TOC"))
        {
            return true;
        }
        elem.child_elements().any(Self::element_contains_toc_field)
    }

    fn paragraph_plain_text(elem: &XmlElement) -> String {
        let mut out = String::new();
        Self::collect_w_t(elem, &mut out);
        out
    }

    fn collect_w_t(elem: &XmlElement, out: &mut String) {
        if elem.local_name() == "t" {
            out.push_str(&elem.text_content());
            return;
        }
        for child in elem.child_elements() {
            Self::collect_w_t(child, out);
        }
    }

    fn detect_east_asia(
        settings: Option<&ExtractedSettings>,
        normal: Option<&ExtractedParagraphStyle>,
        headings: &[Option<ExtractedParagraphStyle>; 9],
        customs: &[ExtractedCustomParagraphStyle],
    ) -> bool {
        if let Some(s) = settings {
            if s.east_asia_layout == Some(true) {
                return true;
            }
            if s.east_asia_language
                .as_deref()
                .is_some_and(|lang| lang.to_ascii_lowercase().starts_with("zh"))
            {
                return true;
            }
        }
        let has_cjk_font = |font: &ExtractedFont| {
            font.family.as_ref().is_some_and(|fam| {
                fam.east_asia.as_deref().is_some_and(|name| {
                    name.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c))
                })
            })
        };
        if normal.is_some_and(|n| has_cjk_font(&n.font)) {
            return true;
        }
        if headings.iter().flatten().any(|h| has_cjk_font(&h.font)) {
            return true;
        }
        customs.iter().any(|c| has_cjk_font(&c.style.font))
    }

    fn truncate_label(text: &str, max_chars: usize) -> String {
        let mut chars = text.chars();
        let taken: String = chars.by_ref().take(max_chars).collect();
        if chars.next().is_some() {
            format!("{taken}…")
        } else {
            taken
        }
    }

    fn validate_font_name(name: &str) -> Option<String> {
        if name.is_empty() || name.chars().count() > 31 {
            None
        } else {
            Some(name.to_owned())
        }
    }

    fn parse_rgb_hex(raw: &str) -> Option<String> {
        let trimmed = raw.trim().trim_start_matches('#');
        if trimmed.len() == 6 && trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
            Some(trimmed.to_ascii_uppercase())
        } else {
            None
        }
    }

    fn parse_auto_or_rgb(raw: &str) -> Option<ExtractedColor> {
        let trimmed = raw.trim();
        if trimmed.eq_ignore_ascii_case("auto") {
            return Some(ExtractedColor::Auto);
        }
        Self::parse_rgb_hex(trimmed).map(ExtractedColor::Rgb)
    }

    fn is_valid_symbol_hex(raw: &str) -> bool {
        (1..=4).contains(&raw.len())
            && raw.bytes().all(|b| b.is_ascii_hexdigit())
            && u16::from_str_radix(raw, 16).is_ok_and(|v| v >= 1)
    }

    fn is_well_formed_bcp47(tag: &str) -> bool {
        if tag.is_empty() || tag.len() > 35 {
            return false;
        }
        let mut subtags = tag.split('-');
        let Some(primary) = subtags.next() else {
            return false;
        };
        if !(2..=3).contains(&primary.len()) || !primary.bytes().all(|b| b.is_ascii_alphabetic()) {
            return false;
        }
        subtags.all(|sub| {
            (1..=8).contains(&sub.len()) && sub.bytes().all(|b| b.is_ascii_alphanumeric())
        })
    }

    fn map_underline(val: &str) -> Option<&'static str> {
        match val {
            "none" => Some("none"),
            "single" => Some("single"),
            "words" => Some("words"),
            "double" => Some("double"),
            "thick" => Some("thick"),
            "dotted" => Some("dotted"),
            "dottedHeavy" => Some("dotted_heavy"),
            "dash" => Some("dash"),
            "dashedHeavy" => Some("dashed_heavy"),
            "dashLong" => Some("dash_long"),
            "dashLongHeavy" => Some("dash_long_heavy"),
            "dotDash" => Some("dot_dash"),
            "dashDotHeavy" => Some("dash_dot_heavy"),
            "dotDotDash" => Some("dot_dot_dash"),
            "dashDotDotHeavy" => Some("dash_dot_dot_heavy"),
            "wave" => Some("wave"),
            "wavyHeavy" => Some("wavy_heavy"),
            "wavyDouble" => Some("wavy_double"),
            _ => None,
        }
    }

    fn map_highlight(val: &str) -> Option<&'static str> {
        match val {
            "none" => Some("none"),
            "black" => Some("black"),
            "blue" => Some("blue"),
            "cyan" => Some("cyan"),
            "green" => Some("green"),
            "magenta" => Some("magenta"),
            "red" => Some("red"),
            "yellow" => Some("yellow"),
            "white" => Some("white"),
            "darkBlue" => Some("dark_blue"),
            "darkCyan" => Some("dark_cyan"),
            "darkGreen" => Some("dark_green"),
            "darkMagenta" => Some("dark_magenta"),
            "darkRed" => Some("dark_red"),
            "darkYellow" => Some("dark_yellow"),
            "darkGray" => Some("dark_gray"),
            "lightGray" => Some("light_gray"),
            _ => None,
        }
    }

    fn map_border_style(val: &str) -> Option<&'static str> {
        match val {
            "none" => Some("none"),
            "single" => Some("single"),
            "thick" => Some("thick"),
            "double" => Some("double"),
            "dotted" => Some("dotted"),
            "dashed" => Some("dashed"),
            "dotDash" => Some("dot_dash"),
            "dotDotDash" => Some("dot_dot_dash"),
            "triple" => Some("triple"),
            "thinThickSmallGap" => Some("thin_thick_small_gap"),
            "thickThinSmallGap" => Some("thick_thin_small_gap"),
            "thinThickThinSmallGap" => Some("thin_thick_thin_small_gap"),
            "thinThickMediumGap" => Some("thin_thick_medium_gap"),
            "thickThinMediumGap" => Some("thick_thin_medium_gap"),
            "thinThickThinMediumGap" => Some("thin_thick_thin_medium_gap"),
            "thinThickLargeGap" => Some("thin_thick_large_gap"),
            "thickThinLargeGap" => Some("thick_thin_large_gap"),
            "thinThickThinLargeGap" => Some("thin_thick_thin_large_gap"),
            "wave" => Some("wave"),
            "doubleWave" => Some("double_wave"),
            "dashSmallGap" => Some("dash_small_gap"),
            "dashDotStroked" => Some("dash_dot_stroked"),
            "threeDEmboss" => Some("three_d_emboss"),
            "threeDEngrave" => Some("three_d_engrave"),
            "outset" => Some("outset"),
            "inset" => Some("inset"),
            _ => None,
        }
    }

    fn map_shading_pattern(val: &str) -> Option<&'static str> {
        match val {
            "clear" => Some("clear"),
            "solid" => Some("solid"),
            "pct5" => Some("percent_5"),
            "pct10" => Some("percent_10"),
            "pct20" => Some("percent_20"),
            "pct25" => Some("percent_25"),
            "pct50" => Some("percent_50"),
            "pct75" => Some("percent_75"),
            _ => None,
        }
    }

    fn map_tab_alignment(val: &str) -> Option<&'static str> {
        match val {
            "start" | "left" => Some("start"),
            "center" => Some("center"),
            "end" | "right" => Some("end"),
            "decimal" => Some("decimal"),
            "bar" => Some("bar"),
            "clear" => Some("clear"),
            _ => None,
        }
    }

    fn map_tab_leader(val: &str) -> Option<&'static str> {
        match val {
            "none" => None,
            "dot" => Some("dot"),
            "hyphen" => Some("hyphen"),
            "underscore" => Some("underscore"),
            "heavy" => Some("heavy"),
            "middleDot" => Some("middle_dot"),
            _ => None,
        }
    }
}
