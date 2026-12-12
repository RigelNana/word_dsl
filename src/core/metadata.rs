use crate::math::{MathAlignment, MathBreakBinary, MathBreakBinarySub, MathLimitLocation};
use crate::source::{SourceSpan, TextProvenance};

use super::{Length, TextFragment};

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct MathSettings {
    pub(crate) font: Option<TextFragment>,
    pub(crate) break_binary: Option<MathBreakBinary>,
    pub(crate) break_binary_sub: Option<MathBreakBinarySub>,
    pub(crate) small_frac: Option<bool>,
    pub(crate) display_defaults: Option<bool>,
    pub(crate) left_margin: Option<Length>,
    pub(crate) right_margin: Option<Length>,
    pub(crate) default_alignment: Option<MathAlignment>,
    pub(crate) wrap_indent: Option<Length>,
    pub(crate) integral_limits: Option<MathLimitLocation>,
    pub(crate) nary_limits: Option<MathLimitLocation>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum PunctuationCompression {
    None,
    Compress,
    CompressAndKana,
}

pub(crate) struct DocumentSettings {
    punctuation_compression: Option<PunctuationCompression>,
    punctuation_kerning: Option<bool>,
    east_asia_layout: Option<bool>,
    default_tab_stop: Option<Length>,
    latin_language: Option<LanguageTag>,
    east_asia_language: Option<LanguageTag>,
    math: Option<MathSettings>,
    origin: SourceSpan,
}

impl DocumentSettings {
    #[allow(clippy::too_many_arguments)]
    pub(crate) const fn new(
        punctuation_compression: Option<PunctuationCompression>,
        punctuation_kerning: Option<bool>,
        east_asia_layout: Option<bool>,
        default_tab_stop: Option<Length>,
        latin_language: Option<LanguageTag>,
        east_asia_language: Option<LanguageTag>,
        math: Option<MathSettings>,
        origin: SourceSpan,
    ) -> Self {
        Self {
            punctuation_compression,
            punctuation_kerning,
            east_asia_layout,
            default_tab_stop,
            latin_language,
            east_asia_language,
            math,
            origin,
        }
    }

    #[allow(clippy::type_complexity)]
    pub(crate) fn into_parts(
        self,
    ) -> (
        Option<PunctuationCompression>,
        Option<bool>,
        Option<bool>,
        Option<Length>,
        Option<LanguageTag>,
        Option<LanguageTag>,
        Option<MathSettings>,
        SourceSpan,
    ) {
        (
            self.punctuation_compression,
            self.punctuation_kerning,
            self.east_asia_layout,
            self.default_tab_stop,
            self.latin_language,
            self.east_asia_language,
            self.math,
            self.origin,
        )
    }
}

pub(crate) struct Metadata {
    title: Option<TextFragment>,
    authors: Vec<TextFragment>,
    language: Option<LanguageTag>,
    origin: SourceSpan,
}

impl Metadata {
    pub(crate) const fn new(
        title: Option<TextFragment>,
        authors: Vec<TextFragment>,
        language: Option<LanguageTag>,
        origin: SourceSpan,
    ) -> Self {
        Self {
            title,
            authors,
            language,
            origin,
        }
    }

    pub(crate) fn into_parts(
        self,
    ) -> (
        Option<TextFragment>,
        Vec<TextFragment>,
        Option<LanguageTag>,
        SourceSpan,
    ) {
        (self.title, self.authors, self.language, self.origin)
    }
}

pub(crate) struct LanguageTag {
    value: TextFragment,
}

impl LanguageTag {
    pub(crate) const fn from_validated(
        value: String,
        provenance: TextProvenance,
        origin: SourceSpan,
    ) -> Self {
        Self {
            value: TextFragment::from_source(value, provenance, origin),
        }
    }

    pub(crate) fn into_value(self) -> TextFragment {
        self.value
    }

    pub(crate) fn is_well_formed(value: &str) -> bool {
        if value.is_empty()
            || value
                .bytes()
                .any(|byte| !byte.is_ascii_alphanumeric() && byte != b'-')
        {
            return false;
        }
        if Self::is_grandfathered(value) {
            return true;
        }

        let mut subtags = value.split('-').peekable();
        let Some(language) = subtags.next() else {
            return false;
        };
        if language.eq_ignore_ascii_case("x") {
            return Self::consume_private_use(&mut subtags);
        }
        if !Self::is_alpha(language) || !(2..=8).contains(&language.len()) {
            return false;
        }

        if language.len() <= 3 {
            for _ in 0..3 {
                if subtags
                    .peek()
                    .is_some_and(|subtag| subtag.len() == 3 && Self::is_alpha(subtag))
                {
                    subtags.next();
                } else {
                    break;
                }
            }
        }
        if subtags
            .peek()
            .is_some_and(|subtag| subtag.len() == 4 && Self::is_alpha(subtag))
        {
            subtags.next();
        }
        if subtags.peek().is_some_and(|subtag| {
            (subtag.len() == 2 && Self::is_alpha(subtag))
                || (subtag.len() == 3 && subtag.bytes().all(|byte| byte.is_ascii_digit()))
        }) {
            subtags.next();
        }
        while subtags
            .peek()
            .is_some_and(|subtag| Self::is_variant(subtag))
        {
            subtags.next();
        }

        let mut extension_singletons = 0_u64;
        while subtags.peek().is_some_and(|subtag| {
            subtag.len() == 1
                && subtag.as_bytes().first().is_some_and(|byte| {
                    byte.is_ascii_alphanumeric() && !byte.eq_ignore_ascii_case(&b'x')
                })
        }) {
            let singleton = subtags.next().expect("peeked extension singleton");
            let bit = Self::singleton_bit(singleton.as_bytes()[0]);
            if extension_singletons & bit != 0 {
                return false;
            }
            extension_singletons |= bit;
            let mut extension_subtag_count = 0;
            while subtags.peek().is_some_and(|subtag| {
                (2..=8).contains(&subtag.len())
                    && subtag.bytes().all(|byte| byte.is_ascii_alphanumeric())
            }) {
                subtags.next();
                extension_subtag_count += 1;
            }
            if extension_subtag_count == 0 {
                return false;
            }
        }

        if subtags
            .peek()
            .is_some_and(|subtag| subtag.eq_ignore_ascii_case("x"))
        {
            subtags.next();
            return Self::consume_private_use(&mut subtags);
        }
        subtags.next().is_none()
    }

    fn consume_private_use<'tag>(
        subtags: &mut std::iter::Peekable<impl Iterator<Item = &'tag str>>,
    ) -> bool {
        let mut count = 0;
        for subtag in subtags.by_ref() {
            if !(1..=8).contains(&subtag.len())
                || !subtag.bytes().all(|byte| byte.is_ascii_alphanumeric())
            {
                return false;
            }
            count += 1;
        }
        count > 0
    }

    fn is_variant(subtag: &str) -> bool {
        ((5..=8).contains(&subtag.len())
            || (subtag.len() == 4 && subtag.as_bytes().first().is_some_and(u8::is_ascii_digit)))
            && subtag.bytes().all(|byte| byte.is_ascii_alphanumeric())
    }

    fn is_alpha(subtag: &str) -> bool {
        subtag.bytes().all(|byte| byte.is_ascii_alphabetic())
    }

    fn singleton_bit(singleton: u8) -> u64 {
        let singleton = singleton.to_ascii_lowercase();
        let index = if singleton.is_ascii_digit() {
            singleton - b'0'
        } else {
            singleton - b'a' + 10
        };
        1_u64 << index
    }

    fn is_grandfathered(value: &str) -> bool {
        const TAGS: [&str; 26] = [
            "art-lojban",
            "cel-gaulish",
            "en-GB-oed",
            "i-ami",
            "i-bnn",
            "i-default",
            "i-enochian",
            "i-hak",
            "i-klingon",
            "i-lux",
            "i-mingo",
            "i-navajo",
            "i-pwn",
            "i-tao",
            "i-tay",
            "i-tsu",
            "no-bok",
            "no-nyn",
            "sgn-BE-FR",
            "sgn-BE-NL",
            "sgn-CH-DE",
            "zh-guoyu",
            "zh-hakka",
            "zh-min",
            "zh-min-nan",
            "zh-xiang",
        ];
        TAGS.iter().any(|tag| value.eq_ignore_ascii_case(tag))
    }
}
