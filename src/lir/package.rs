use super::*;

mod relationship;
pub(crate) use relationship::{Relationship, RelationshipSource, RelationshipTarget};
const MAIN_DOCUMENT_NAME: PartName = PartName::new("/word/document.xml", "word/document.xml");
const MAIN_DOCUMENT_CONTENT_TYPE: ContentType = ContentType::new(
    "application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml",
);
const STYLES_NAME: PartName = PartName::new("/word/styles.xml", "word/styles.xml");
const STYLES_CONTENT_TYPE: ContentType =
    ContentType::new("application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml");
const THEME_NAME: PartName = PartName::new("/word/theme/theme1.xml", "word/theme/theme1.xml");
const THEME_CONTENT_TYPE: ContentType =
    ContentType::new("application/vnd.openxmlformats-officedocument.theme+xml");
const NUMBERING_NAME: PartName = PartName::new("/word/numbering.xml", "word/numbering.xml");
const NUMBERING_CONTENT_TYPE: ContentType = ContentType::new(
    "application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml",
);
const SETTINGS_NAME: PartName = PartName::new("/word/settings.xml", "word/settings.xml");
const SETTINGS_CONTENT_TYPE: ContentType =
    ContentType::new("application/vnd.openxmlformats-officedocument.wordprocessingml.settings+xml");
const CORE_PROPERTIES_NAME: PartName = PartName::new("/docProps/core.xml", "docProps/core.xml");
const CORE_PROPERTIES_CONTENT_TYPE: ContentType =
    ContentType::new("application/vnd.openxmlformats-package.core-properties+xml");

pub(crate) struct SourcePackageParts {
    pub(crate) document: WordDocument,
    pub(crate) styles: Option<WordStyles>,
    pub(crate) theme: Option<WordTheme>,
    pub(crate) numbering: Option<WordNumbering>,
    pub(crate) settings: Option<WordSettings>,
    pub(crate) core_properties: Option<CoreProperties>,
    pub(crate) images: Vec<WordImage>,
}

/// A complete, validated plan for one minimal Word Transitional package.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PackagePlan {
    parts: Vec<Part>,
    relationships: Vec<Relationship>,
    image_relationship_ids: Vec<u32>,
    origin: Option<PackageSourceOrigin>,
}

impl PackagePlan {
    /// Creates a package with one main document part and its required root relationship.
    pub fn new(document: WordDocument) -> Self {
        let document_id = PartId::from_index(0);
        Self {
            parts: vec![Part::main_document(document)],
            relationships: vec![Relationship::office_document(document_id)],
            origin: None,
            image_relationship_ids: Vec::new(),
        }
    }

    pub(crate) fn from_source(
        source: SourcePackageParts,
        origin: SourceSpan,
        syntax: DocumentSyntaxOrigin,
    ) -> Self {
        let SourcePackageParts {
            document,
            styles,
            theme,
            numbering,
            settings,
            core_properties,
            images,
        } = source;
        let document_id = PartId::from_index(0);
        let mut parts = vec![Part::main_document(document)];
        let mut relationships = vec![Relationship::office_document(document_id)];
        let mut image_relationship_ids = Vec::with_capacity(images.len());
        if let Some(theme) = theme {
            let theme_id = PartId::from_index(parts.len() as u32);
            parts.push(Part::theme(theme));
            relationships.push(Relationship::theme(document_id, theme_id));
        }
        if let Some(styles) = styles {
            let styles_id = PartId::from_index(parts.len() as u32);
            parts.push(Part::styles(styles));
            relationships.push(Relationship::styles(document_id, styles_id));
        }
        if let Some(numbering) = numbering {
            let numbering_id = PartId::from_index(parts.len() as u32);
            parts.push(Part::numbering(numbering));
            relationships.push(Relationship::numbering(document_id, numbering_id));
        }
        if let Some(settings) = settings {
            let settings_id = PartId::from_index(parts.len() as u32);
            parts.push(Part::settings(settings));
            relationships.push(Relationship::settings(document_id, settings_id));
        }
        if let Some(core_properties) = core_properties {
            let core_properties_id = PartId::from_index(parts.len() as u32);
            parts.push(Part::core_properties(core_properties));
            relationships.push(Relationship::core_properties(core_properties_id));
        }
        for (index, image) in images.into_iter().enumerate() {
            let image_id = PartId::from_index(parts.len() as u32);
            parts.push(Part::image(index, image));
            let relationship_id = relationships
                .iter()
                .filter(|relationship| {
                    relationship.source() == RelationshipSource::Part(document_id)
                })
                .count() as u32
                + 1;
            relationships.push(Relationship::image(document_id, image_id));
            image_relationship_ids.push(relationship_id);
        }
        Self {
            parts,
            relationships,
            image_relationship_ids,
            origin: Some(PackageSourceOrigin {
                span: origin,
                syntax,
            }),
        }
    }

    /// Returns the originating DSL range for compiler-generated packages.
    pub const fn origin(&self) -> Option<SourceSpan> {
        match self.origin {
            Some(origin) => Some(origin.span),
            None => None,
        }
    }

    /// Returns whether the source omitted its outer `document` construct.
    pub const fn source_used_implicit_document(&self) -> bool {
        matches!(
            self.origin,
            Some(PackageSourceOrigin {
                syntax: DocumentSyntaxOrigin::Implicit,
                ..
            })
        )
    }

    pub(crate) fn parts(&self) -> &[Part] {
        &self.parts
    }

    pub(crate) fn relationships_from(
        &self,
        source: RelationshipSource,
    ) -> impl Iterator<Item = &Relationship> {
        self.relationships
            .iter()
            .filter(move |relationship| relationship.source() == source)
    }

    pub(crate) fn part(&self, id: PartId) -> &Part {
        &self.parts[id.index()]
    }

    pub(crate) fn image_relationship_id(&self, image: ImageHandle) -> u32 {
        self.image_relationship_ids[image.index()]
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct PackageSourceOrigin {
    span: SourceSpan,
    syntax: DocumentSyntaxOrigin,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) struct PartId(u32);

impl PartId {
    pub(crate) const fn from_index(index: u32) -> Self {
        Self(index)
    }

    const fn index(self) -> usize {
        self.0 as usize
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum PartKind {
    MainDocument,
    Styles,
    Theme,
    Numbering,
    Image,
    Settings,
    CoreProperties,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct PartName {
    opc_name: Cow<'static, str>,
    zip_name: Cow<'static, str>,
}

impl PartName {
    const fn new(opc_name: &'static str, zip_name: &'static str) -> Self {
        Self {
            opc_name: Cow::Borrowed(opc_name),
            zip_name: Cow::Borrowed(zip_name),
        }
    }

    fn image(index: usize, extension: &str) -> Self {
        let number = index + 1;
        Self {
            opc_name: Cow::Owned(format!("/word/media/image{number}.{extension}")),
            zip_name: Cow::Owned(format!("word/media/image{number}.{extension}")),
        }
    }

    pub(crate) fn as_str(&self) -> &str {
        self.opc_name.as_ref()
    }

    pub(crate) fn zip_name(&self) -> &str {
        self.zip_name.as_ref()
    }

    pub(crate) fn relationships_zip_name(&self) -> String {
        let (directory, file_name) = self
            .zip_name()
            .rsplit_once('/')
            .unwrap_or(("", self.zip_name()));
        if directory.is_empty() {
            format!("_rels/{file_name}.rels")
        } else {
            format!("{directory}/_rels/{file_name}.rels")
        }
    }

    pub(crate) fn relative_target_from(&self, source: &Self) -> String {
        let source_directory = source
            .zip_name()
            .rsplit_once('/')
            .map_or("", |(directory, _)| directory);
        let mut common_depth = 0;
        for (source_component, target_component) in source_directory
            .split('/')
            .filter(|component| !component.is_empty())
            .zip(
                self.zip_name()
                    .split('/')
                    .filter(|component| !component.is_empty()),
            )
        {
            if source_component != target_component {
                break;
            }
            common_depth += 1;
        }

        let source_depth = source_directory
            .split('/')
            .filter(|component| !component.is_empty())
            .count();
        let mut relative = String::new();
        for _ in common_depth..source_depth {
            relative.push_str("../");
        }
        for (index, component) in self
            .zip_name()
            .split('/')
            .filter(|component| !component.is_empty())
            .skip(common_depth)
            .enumerate()
        {
            if index > 0 {
                relative.push('/');
            }
            relative.push_str(component);
        }
        relative
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ContentType(&'static str);

impl ContentType {
    const fn new(value: &'static str) -> Self {
        Self(value)
    }

    pub(crate) const fn as_str(self) -> &'static str {
        self.0
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Part {
    kind: PartKind,
    name: PartName,
    content_type: ContentType,
    body: PartBody,
}

impl Part {
    fn main_document(document: WordDocument) -> Self {
        Self {
            kind: PartKind::MainDocument,
            name: MAIN_DOCUMENT_NAME,
            content_type: MAIN_DOCUMENT_CONTENT_TYPE,
            body: PartBody::MainDocument(document),
        }
    }

    fn styles(styles: WordStyles) -> Self {
        Self {
            kind: PartKind::Styles,
            name: STYLES_NAME,
            content_type: STYLES_CONTENT_TYPE,
            body: PartBody::Styles(styles),
        }
    }
    fn theme(theme: WordTheme) -> Self {
        Self {
            kind: PartKind::Theme,
            name: THEME_NAME,
            content_type: THEME_CONTENT_TYPE,
            body: PartBody::Theme(theme),
        }
    }

    fn numbering(numbering: WordNumbering) -> Self {
        Self {
            kind: PartKind::Numbering,
            name: NUMBERING_NAME,
            content_type: NUMBERING_CONTENT_TYPE,
            body: PartBody::Numbering(numbering),
        }
    }

    fn settings(settings: WordSettings) -> Self {
        Self {
            kind: PartKind::Settings,
            name: SETTINGS_NAME,
            content_type: SETTINGS_CONTENT_TYPE,
            body: PartBody::Settings(settings),
        }
    }
    fn core_properties(core_properties: CoreProperties) -> Self {
        Self {
            kind: PartKind::CoreProperties,
            name: CORE_PROPERTIES_NAME,
            content_type: CORE_PROPERTIES_CONTENT_TYPE,
            body: PartBody::CoreProperties(core_properties),
        }
    }

    fn image(index: usize, image: WordImage) -> Self {
        let extension = image.format().extension();
        Self {
            kind: PartKind::Image,
            name: PartName::image(index, extension),
            content_type: ContentType::new(image.format().content_type()),
            body: PartBody::Image(image),
        }
    }

    pub(crate) const fn kind(&self) -> PartKind {
        self.kind
    }

    pub(crate) const fn name(&self) -> &PartName {
        &self.name
    }

    pub(crate) const fn content_type(&self) -> ContentType {
        self.content_type
    }

    pub(crate) const fn body(&self) -> &PartBody {
        &self.body
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum PartBody {
    MainDocument(WordDocument),
    Styles(WordStyles),
    Theme(WordTheme),
    Numbering(WordNumbering),
    Image(WordImage),
    Settings(WordSettings),
    CoreProperties(CoreProperties),
}
