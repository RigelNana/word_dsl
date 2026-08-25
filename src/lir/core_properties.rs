use super::Text;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct CoreProperties {
    title: Option<Text>,
    authors: Vec<Text>,
    language: Option<LanguageTag>,
}

impl CoreProperties {
    pub(crate) const fn new(
        title: Option<Text>,
        authors: Vec<Text>,
        language: Option<LanguageTag>,
    ) -> Self {
        Self {
            title,
            authors,
            language,
        }
    }

    pub(crate) const fn title(&self) -> Option<&Text> {
        self.title.as_ref()
    }

    pub(crate) fn authors(&self) -> &[Text] {
        &self.authors
    }

    pub(crate) const fn language(&self) -> Option<&LanguageTag> {
        self.language.as_ref()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct LanguageTag(Text);

impl LanguageTag {
    pub(crate) const fn from_validated(value: Text) -> Self {
        Self(value)
    }

    pub(crate) const fn as_text(&self) -> &Text {
        &self.0
    }
}
