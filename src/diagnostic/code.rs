use super::*;
/// A stable machine-readable compiler diagnostic code.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum DiagnosticCode {
    /// A required grammar token was absent.
    ExpectedSyntax,
    /// A token was not valid in its grammar context.
    UnexpectedSyntax,
    /// The source cannot be represented by the compiler's 32-bit offsets.
    SourceTooLarge,
    /// Document text contains a character forbidden by XML 1.0.
    InvalidXmlCharacter,
    /// A heading level was outside Word's supported outline range.
    InvalidHeadingLevel,
    /// A list kind was neither ordered nor unordered.
    InvalidListKind,
    /// A list start was outside Word's supported numbering range.
    InvalidListStart,
    /// A required fixed-table argument was absent.
    MissingTableArgument,
    /// A fixed-table argument appeared more than once.
    DuplicateTableArgument,
    /// A table argument belongs to a later unsupported capability slice.
    UnsupportedTableArgument,
    /// A table argument had the wrong value shape.
    InvalidTableArgument,
    /// A fixed table used a zero, negative, unsupported, or overflowing width.
    InvalidTableWidth,
    /// A fixed table declared no columns.
    EmptyTableColumns,
    /// A header or body row did not match the declared column count.
    TableColumnMismatch,
    /// A table-cell record field appeared more than once.
    DuplicateTableCellField,
    /// Semantic table spans could not form a rectangular Word grid.
    InvalidTableSpan,
    /// A string literal contained an invalid escape.
    InvalidStringEscape,
    /// A required inline-image argument was absent.
    MissingImageArgument,
    /// An inline-image argument appeared more than once.
    DuplicateImageArgument,
    /// An inline-image argument belongs to a later unsupported capability slice.
    UnsupportedImageArgument,
    /// An inline-image argument had the wrong value shape.
    InvalidImageArgument,
    /// An inline image used a zero, negative, unsupported, or overflowing dimension.
    InvalidImageSize,
    /// An injected asset store could not load an image source.
    AssetLoadFailed,
    /// Loaded image bytes were neither a supported PNG nor JPEG.
    UnsupportedImageFormat,
    /// A required field argument was absent.
    MissingFieldArgument,
    /// A field argument appeared more than once.
    DuplicateFieldArgument,
    /// A field argument had the wrong value shape or value.
    InvalidFieldArgument,
    /// A field argument is not supported by the selected field constructor.
    UnsupportedFieldArgument,
    /// An inline interpolation named no supported field constructor.
    UnsupportedFieldCall,
    /// More than one top-level metadata declaration was provided.
    DuplicateMetadata,
    /// A metadata property appeared more than once.
    DuplicateMetadataProperty,
    /// A metadata property had the wrong value shape or value.
    InvalidMetadataProperty,
    /// A metadata property belongs to a later unsupported capability slice.
    UnsupportedMetadataProperty,
    /// More than one top-level theme declaration was provided.
    DuplicateTheme,
    /// A theme property appeared more than once.
    DuplicateThemeProperty,
    /// A theme property had the wrong value shape or value.
    InvalidThemeProperty,
    /// Two paragraph styles declared the same name.
    DuplicateStyle,
    /// A style property appeared more than once.
    DuplicateStyleProperty,
    /// A style property had the wrong value shape or value.
    InvalidStyleProperty,
    /// A direct paragraph-formatting argument appeared more than once.
    DuplicateParagraphArgument,
    /// A direct paragraph-formatting argument had the wrong value shape or value.
    InvalidParagraphArgument,
    /// A paragraph argument is not supported by the current formatting contract.
    UnsupportedParagraphArgument,
    /// A paragraph referenced no declared style.
    UnknownStyle,
    /// A style kind belongs to a later capability slice.
    UnsupportedStyleKind,
    /// A section argument appeared more than once.
    DuplicateSectionArgument,
    /// A section argument had the wrong value shape or value.
    InvalidSectionArgument,
    /// A section argument belongs to a later unsupported capability slice.
    UnsupportedSectionArgument,
    /// Explicit sections and unscoped document blocks were mixed.
    MixedSectionContent,
    /// A header/footer region omitted its required kind selector.
    MissingHeaderFooterArgument,
    /// A header/footer region argument appeared more than once.
    DuplicateHeaderFooterArgument,
    /// A header/footer region kind had the wrong value.
    InvalidHeaderFooterArgument,
    /// A section defined the same header/footer slot more than once.
    DuplicateHeaderFooter,
    /// A header/footer region contained no block content.
    EmptyHeaderFooter,
    /// A header/footer argument belongs to a later capability slice.
    UnsupportedHeaderFooterArgument,
    /// A note omitted its required kind selector.
    MissingNoteArgument,
    /// A note argument appeared more than once.
    DuplicateNoteArgument,
    /// A note argument had the wrong value.
    InvalidNoteArgument,
    /// A note body contained no block content.
    EmptyNote,
    /// A note argument is not supported by the current note contract.
    UnsupportedNoteArgument,
    /// A note reference appeared in a story where Word forbids notes.
    NoteInUnsupportedStory,
    /// A note body contained another note reference.
    NestedNote,
    /// A bookmark omitted its required logical name.
    MissingBookmarkArgument,
    /// A bookmark argument appeared more than once.
    DuplicateBookmarkArgument,
    /// A bookmark argument had the wrong value shape or value.
    InvalidBookmarkArgument,
    /// A bookmark range contained no inline content.
    EmptyBookmark,
    /// Two bookmark ranges declared the same logical name.
    DuplicateBookmark,
    /// A reference field named no declared bookmark.
    UndefinedBookmark,
    /// A bookmark argument is not supported by the current contract.
    UnsupportedBookmarkArgument,
    /// A bookmark range appeared in a footnote or endnote story.
    BookmarkInUnsupportedStory,
    /// A comment omitted a required author.
    MissingCommentArgument,
    /// A comment argument appeared more than once.
    DuplicateCommentArgument,
    /// A comment argument had the wrong value shape or value.
    InvalidCommentArgument,
    /// A comment anchor contained no inline content.
    EmptyCommentAnchor,
    /// A comment body contained no block content.
    EmptyCommentBody,
    /// A comment argument is not supported by the current contract.
    UnsupportedCommentArgument,
    /// A comment range appeared outside the main story.
    CommentInUnsupportedStory,
    /// A comment anchor or body contained another comment range.
    NestedComment,
    /// A revision omitted a required kind or author.
    MissingRevisionArgument,
    /// A revision argument appeared more than once.
    DuplicateRevisionArgument,
    /// A revision argument had the wrong value shape or value.
    InvalidRevisionArgument,
    /// A revision range contained no inline content.
    EmptyRevision,
    /// A revision argument is not supported by the current contract.
    UnsupportedRevisionArgument,
    /// A revision range appeared outside the main story.
    RevisionInUnsupportedStory,
    /// A revision contained another revision range.
    NestedRevision,
    /// A revision contained an inline construct outside the v0.16 contract.
    UnsupportedRevisionContent,
    /// A span omitted every supported formatting argument.
    MissingSpanStyleArgument,
    /// A span argument appeared more than once.
    DuplicateSpanArgument,
    /// A span argument had the wrong value shape or value.
    InvalidSpanArgument,
    /// A span argument is not supported by the span contract.
    UnsupportedSpanArgument,
    /// A span range contained no inline content.
    EmptySpan,
    /// A span named a style that is not declared as a character style.
    UnknownCharacterStyle,
    /// A table named a style that is not declared as a table style.
    UnknownTableStyle,
    /// A style reference named a style of the wrong kind.
    WrongStyleKind,
    /// A text box omitted a required argument.
    MissingTextboxArgument,
    /// A text box argument appeared more than once.
    DuplicateTextboxArgument,
    /// A text box argument had the wrong value shape or value.
    InvalidTextboxArgument,
    /// A text box argument is not supported by the current contract.
    UnsupportedTextboxArgument,
    /// A text box body contained no block content.
    EmptyTextboxBody,
    /// A text box appeared inside another text box body.
    NestedTextbox,
    /// A content control kind was not one of the supported kinds.
    InvalidContentControlKind,
    /// A content control property appeared more than once.
    DuplicateContentControlProperty,
    /// A content control property had the wrong value shape or value.
    InvalidContentControlProperty,
    /// A content control property is not supported by the selected kind.
    UnsupportedContentControlProperty,
    /// A content control omitted a required property.
    MissingContentControlArgument,
    /// Two content controls declared the same explicit id.
    DuplicateContentControlId,
    /// A content control binding named no declared data store.
    UnknownDataStore,
    /// A content control binding provided `store` without `xpath` or vice versa.
    MissingDataStoreBinding,
    /// A data store omitted a required argument.
    MissingDataStoreArgument,
    /// A data store argument appeared more than once.
    DuplicateDataStoreArgument,
    /// A data store argument had the wrong value shape or value.
    InvalidDataStoreArgument,
    /// A data store argument is not supported by the data store contract.
    UnsupportedDataStoreArgument,
    /// Two data stores declared the same name.
    DuplicateDataStore,
    /// Two data stores declared the same item id GUID.
    DuplicateDataStoreItemId,
    /// A custom XML payload was not a well-formed XML document.
    InvalidCustomXml,
    /// More than one top-level parameter declaration was provided.
    DuplicateParams,
    /// A parameter declaration used an unsupported or malformed type.
    InvalidParameter,
    /// Two parameters declared the same name.
    DuplicateParameter,
    /// A required host parameter was absent.
    MissingInput,
    /// The host supplied an undeclared parameter.
    UnknownInput,
    /// The host supplied the same parameter more than once.
    DuplicateInput,
    /// A host parameter value did not match its declared type.
    InputTypeMismatch,
    /// A parameter default did not match its declared type.
    DefaultTypeMismatch,
    /// A parameter default referenced runtime data.
    RuntimeDefaultReference,
    /// Two immutable bindings declared the same name.
    DuplicateBinding,
    /// An expression referenced no visible immutable binding.
    UndefinedName,
    /// A qualified expression used an unsupported member.
    UnknownMember,
    /// An operator received operands of the wrong type.
    InvalidExpressionType,
    /// Exact integer or decimal evaluation overflowed.
    ExpressionOverflow,
    /// A block condition did not evaluate to a boolean.
    NonBooleanCondition,
    /// An inline interpolation produced a non-textual value.
    InvalidInterpolationType,
    /// A runtime expression appeared in a constructor position not yet supported.
    UnsupportedRuntimeExpression,
    /// An expression exceeded the deterministic evaluation budget.
    ExpressionBudgetExceeded,
    /// A finite loop received a value that was not a list.
    NonIterableExpression,
    /// Host or evaluated collection data exceeded the deterministic item budget.
    CollectionBudgetExceeded,
    /// Front-end block expansion exceeded the deterministic output-node budget.
    ExpansionBudgetExceeded,
    /// A supplied record omitted one declared field.
    MissingInputField,
    /// A supplied record contained one undeclared field.
    UnknownInputField,
    /// A supplied record contained the same field more than once.
    DuplicateInputField,
    /// Two callable declarations used the same name.
    DuplicateCallable,
    /// A callable declared the same parameter more than once.
    DuplicateCallableParameter,
    /// A call referenced no declared function or component.
    UnknownCallable,
    /// A call omitted a required argument.
    MissingCallableArgument,
    /// A call supplied an undeclared named argument.
    UnknownCallableArgument,
    /// A call supplied one parameter more than once.
    DuplicateCallableArgument,
    /// A positional argument followed a named argument.
    InvalidCallableArgumentOrder,
    /// A call argument did not match its parameter type.
    CallableArgumentTypeMismatch,
    /// A function result did not match its declared return type.
    CallableReturnTypeMismatch,
    /// A function or component was called in the wrong content context.
    CallableKindMismatch,
    /// The static callable graph contained a cycle.
    RecursiveCallable,
    /// Callable analysis or execution exceeded a deterministic budget.
    CallableBudgetExceeded,
    /// A callable declaration was malformed or used an unsupported type.
    InvalidCallable,
    /// Two enum declarations used the same nominal type name.
    DuplicateEnum,
    /// An enum declaration repeated a variant.
    DuplicateEnumVariant,
    /// A type expression referenced no declared built-in or nominal type.
    UnknownType,
    /// A host string was not a variant of its declared enum type.
    InvalidEnumValue,
    /// A match scrutinee was neither an enum nor an option.
    InvalidMatchType,
    /// An enum match pattern referenced no variant of its scrutinee type.
    UnknownMatchVariant,
    /// A match repeated a semantic pattern.
    DuplicateMatchPattern,
    /// A match omitted one or more cases without a fallback.
    NonExhaustiveMatch,
    /// A match arm could never be selected because of an earlier fallback.
    UnreachableMatchPattern,
    /// A match pattern did not fit the scrutinee's nominal shape.
    InvalidMatchPattern,
    /// A break or tab directive argument appeared more than once.
    DuplicateBreakArgument,
    /// A break or tab directive argument had the wrong value shape or value.
    InvalidBreakArgument,
    /// A break or tab directive argument is not supported.
    UnsupportedBreakArgument,
    /// A link omitted its required `url` or `bookmark` target.
    MissingLinkArgument,
    /// A link argument appeared more than once.
    DuplicateLinkArgument,
    /// A link argument had the wrong value shape, scheme, or conflicting target.
    InvalidLinkArgument,
    /// A link argument is not supported.
    UnsupportedLinkArgument,
    /// A link contained no inline content.
    EmptyLink,
    /// A link appeared inside another link.
    NestedLink,
    /// Two numbering declarations used the same name.
    DuplicateNumbering,
    /// A numbering property appeared more than once.
    DuplicateNumberingProperty,
    /// A numbering property had the wrong value shape or value.
    InvalidNumberingProperty,
    /// A numbering property is not supported.
    UnsupportedNumberingProperty,
    /// A list referenced no declared numbering definition.
    UnknownNumbering,
    /// More than one numbering declaration enabled `apply_to_headings`.
    DuplicateHeadingNumbering,
    /// A list argument appeared more than once.
    DuplicateListArgument,
    /// A list argument had the wrong value shape or conflicting combination.
    InvalidListArgument,
    /// A list argument is not supported.
    UnsupportedListArgument,
    /// Two lists declared the same continuation id.
    DuplicateListId,
    /// A list `continue_from` referenced no earlier list id in the same story.
    UnknownListId,
    /// A nested list exceeded Word's 9-level limit or its numbering definition's levels.
    ListDepthExceeded,
    /// More than one top-level settings declaration was provided.
    DuplicateSettings,
    /// A settings property appeared more than once.
    DuplicateSettingsProperty,
    /// A settings property had the wrong value shape or value.
    InvalidSettingsProperty,
    /// A settings property is not supported.
    UnsupportedSettingsProperty,
    /// A symbol directive omitted a required `font` or `char` argument.
    MissingSymbolArgument,
    /// A symbol directive argument appeared more than once.
    DuplicateSymbolArgument,
    /// A symbol directive argument had the wrong value shape or value.
    InvalidSymbolArgument,
    /// A symbol directive argument is not supported.
    UnsupportedSymbolArgument,
    /// A math directive omitted its expression body or `expr` argument.
    MissingMathArgument,
    /// A math directive argument appeared more than once.
    DuplicateMathArgument,
    /// A math directive argument had the wrong value shape or value.
    InvalidMathArgument,
    /// A math expression contained invalid LaTeX math syntax.
    InvalidMathExpression,
    /// A math directive argument is not supported.
    UnsupportedMathArgument,
    /// Loading an imported or included module failed.
    ModuleLoadFailed,
    /// A circular `import` or `@include` dependency was detected.
    ModuleCycle,
    /// The same import alias was declared more than once in one file.
    DuplicateImportAlias,
    /// An import alias used a reserved built-in namespace name.
    InvalidImportAlias,
    /// Module graph exceeded the maximum unique module count.
    ModuleBudgetExceeded,
    /// Module graph exceeded the maximum nesting depth.
    ModuleDepthExceeded,
    /// Two sibling imported modules declared conflicting document-level singletons.
    ConflictingImportedDeclaration,
    /// Two presets in the same module declared the same name.
    DuplicatePreset,
    /// A preset declared an unsupported preset kind.
    InvalidPresetKind,
    /// A preset reference was unknown or had the wrong kind.
    UnknownPreset,
    /// An `@include` directive had an invalid path literal.
    InvalidIncludeArgument,
    /// `@children` appeared outside a `blocks` component body.
    ChildrenOutsideComponent,
    /// A `{ ... }` children body was passed to a callable that does not accept blocks.
    UnexpectedComponentBody,
    /// A qualified name referenced an unknown import alias.
    UnknownImportAlias,
    /// Loading a declared bibliography file (`.bib` / CSL-JSON) failed.
    BibliographyLoadFailed,
    /// A bibliography file contained invalid BibTeX or CSL-JSON syntax.
    InvalidBibliographySyntax,
    /// Two bibliography entries declared the same citation key.
    DuplicateBibliographyKey,
    /// `@cite` referenced a citation key not found in any declared bibliography.
    UnknownCitationKey,
    /// A bibliography property or argument appeared more than once.
    DuplicateBibliographyProperty,
    /// A bibliography property or argument had the wrong value shape or value.
    InvalidBibliographyProperty,
    /// A bibliography property or argument is not supported.
    UnsupportedBibliographyProperty,
    /// `@cite` omitted any citation key.
    MissingCiteArgument,
    /// A `@cite` argument appeared more than once.
    DuplicateCiteArgument,
    /// A `@cite` argument had the wrong value shape or value.
    InvalidCiteArgument,
    /// A `@cite` argument is not supported.
    UnsupportedCiteArgument,
    /// `@caption` omitted its required kind or sequence identifier.
    MissingCaptionArgument,
    /// A `@caption` argument appeared more than once.
    DuplicateCaptionArgument,
    /// A `@caption` argument had the wrong value shape or value.
    InvalidCaptionArgument,
    /// `@caption` argument is not supported.
    UnsupportedCaptionArgument,
    /// `@code` omitted both a `{ ... }` body and a `source:` argument.
    MissingCodeArgument,
    /// A `@code` argument appeared more than once.
    DuplicateCodeArgument,
    /// A `@code` argument had the wrong value shape or value.
    InvalidCodeArgument,
    /// A `@code` argument is not supported.
    UnsupportedCodeArgument,
    /// A compiler invariant failed without writing output.
    InternalInvariant,
}
impl DiagnosticCode {
    /// Returns the stable textual code used by CLI and JSON diagnostics.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ExpectedSyntax => "WD1001",
            Self::UnexpectedSyntax => "WD1002",
            Self::SourceTooLarge => "WD1003",
            Self::InvalidStringEscape => "WD1101",
            Self::InvalidHeadingLevel => "WD1102",
            Self::InvalidListKind => "WD1103",
            Self::InvalidListStart => "WD1104",
            Self::MissingTableArgument => "WD1110",
            Self::DuplicateTableArgument => "WD1111",
            Self::InvalidTableArgument => "WD1112",
            Self::InvalidTableWidth => "WD1113",
            Self::EmptyTableColumns => "WD1114",
            Self::TableColumnMismatch => "WD1115",
            Self::DuplicateTableCellField => "WD1116",
            Self::InvalidTableSpan => "WD1117",
            Self::UnsupportedTableArgument => "WD4001",
            Self::MissingImageArgument => "WD1120",
            Self::DuplicateImageArgument => "WD1121",
            Self::InvalidImageArgument => "WD1122",
            Self::InvalidImageSize => "WD1123",
            Self::AssetLoadFailed => "WD3001",
            Self::UnsupportedImageArgument => "WD4002",
            Self::UnsupportedImageFormat => "WD4003",
            Self::MissingFieldArgument => "WD1130",
            Self::DuplicateFieldArgument => "WD1131",
            Self::InvalidFieldArgument => "WD1132",
            Self::UnsupportedFieldArgument => "WD4004",
            Self::UnsupportedFieldCall => "WD4005",
            Self::DuplicateMetadata => "WD1140",
            Self::DuplicateMetadataProperty => "WD1141",
            Self::InvalidMetadataProperty => "WD1142",
            Self::UnsupportedMetadataProperty => "WD4006",
            Self::DuplicateTheme => "WD1160",
            Self::DuplicateThemeProperty => "WD1161",
            Self::InvalidThemeProperty => "WD1162",
            Self::DuplicateStyle => "WD1170",
            Self::DuplicateStyleProperty => "WD1171",
            Self::InvalidStyleProperty => "WD1172",
            Self::UnknownStyle => "WD1173",
            Self::DuplicateParagraphArgument => "WD1180",
            Self::InvalidParagraphArgument => "WD1181",
            Self::UnsupportedParagraphArgument => "WD4009",
            Self::UnsupportedStyleKind => "WD4008",
            Self::DuplicateSectionArgument => "WD1150",
            Self::InvalidSectionArgument => "WD1151",
            Self::MixedSectionContent => "WD1152",
            Self::UnsupportedSectionArgument => "WD4007",
            Self::MissingHeaderFooterArgument => "WD1190",
            Self::DuplicateHeaderFooterArgument => "WD1191",
            Self::InvalidHeaderFooterArgument => "WD1192",
            Self::DuplicateHeaderFooter => "WD1193",
            Self::EmptyHeaderFooter => "WD1194",
            Self::UnsupportedHeaderFooterArgument => "WD4010",
            Self::MissingNoteArgument => "WD1195",
            Self::DuplicateNoteArgument => "WD1196",
            Self::InvalidNoteArgument => "WD1197",
            Self::EmptyNote => "WD1198",
            Self::UnsupportedNoteArgument => "WD4011",
            Self::NoteInUnsupportedStory => "WD4012",
            Self::NestedNote => "WD4013",
            Self::MissingBookmarkArgument => "WD1200",
            Self::DuplicateBookmarkArgument => "WD1201",
            Self::InvalidBookmarkArgument => "WD1202",
            Self::EmptyBookmark => "WD1203",
            Self::DuplicateBookmark => "WD1204",
            Self::UndefinedBookmark => "WD1205",
            Self::UnsupportedBookmarkArgument => "WD4014",
            Self::BookmarkInUnsupportedStory => "WD4015",
            Self::MissingCommentArgument => "WD1210",
            Self::DuplicateCommentArgument => "WD1211",
            Self::InvalidCommentArgument => "WD1212",
            Self::EmptyCommentAnchor => "WD1213",
            Self::EmptyCommentBody => "WD1214",
            Self::UnsupportedCommentArgument => "WD4016",
            Self::CommentInUnsupportedStory => "WD4017",
            Self::NestedComment => "WD4018",
            Self::MissingRevisionArgument => "WD1220",
            Self::DuplicateRevisionArgument => "WD1221",
            Self::InvalidRevisionArgument => "WD1222",
            Self::EmptyRevision => "WD1223",
            Self::UnsupportedRevisionArgument => "WD4019",
            Self::RevisionInUnsupportedStory => "WD4020",
            Self::NestedRevision => "WD4021",
            Self::UnsupportedRevisionContent => "WD4022",
            Self::MissingSpanStyleArgument => "WD1230",
            Self::DuplicateSpanArgument => "WD1231",
            Self::InvalidSpanArgument => "WD1232",
            Self::UnsupportedSpanArgument => "WD1233",
            Self::EmptySpan => "WD1234",
            Self::UnknownCharacterStyle => "WD1235",
            Self::UnknownTableStyle => "WD1237",
            Self::WrongStyleKind => "WD1236",
            Self::MissingTextboxArgument => "WD1240",
            Self::DuplicateTextboxArgument => "WD1241",
            Self::InvalidTextboxArgument => "WD1242",
            Self::UnsupportedTextboxArgument => "WD1243",
            Self::EmptyTextboxBody => "WD1244",
            Self::NestedTextbox => "WD1245",
            Self::InvalidContentControlKind => "WD1250",
            Self::DuplicateContentControlProperty => "WD1251",
            Self::InvalidContentControlProperty => "WD1252",
            Self::UnsupportedContentControlProperty => "WD1253",
            Self::MissingContentControlArgument => "WD1254",
            Self::DuplicateContentControlId => "WD1255",
            Self::UnknownDataStore => "WD1256",
            Self::MissingDataStoreBinding => "WD1257",
            Self::MissingDataStoreArgument => "WD1258",
            Self::DuplicateDataStoreArgument => "WD1259",
            Self::InvalidDataStoreArgument => "WD1260",
            Self::UnsupportedDataStoreArgument => "WD1264",
            Self::DuplicateDataStore => "WD1261",
            Self::DuplicateDataStoreItemId => "WD1262",
            Self::InvalidCustomXml => "WD1263",
            Self::DuplicateParams => "WD1270",
            Self::InvalidParameter => "WD1271",
            Self::DuplicateParameter => "WD1272",
            Self::MissingInput => "WD1273",
            Self::UnknownInput => "WD1274",
            Self::DuplicateInput => "WD1275",
            Self::InputTypeMismatch => "WD1276",
            Self::DefaultTypeMismatch => "WD1277",
            Self::RuntimeDefaultReference => "WD1278",
            Self::DuplicateBinding => "WD1279",
            Self::UndefinedName => "WD1280",
            Self::UnknownMember => "WD1281",
            Self::InvalidExpressionType => "WD1282",
            Self::ExpressionOverflow => "WD1283",
            Self::NonBooleanCondition => "WD1284",
            Self::InvalidInterpolationType => "WD1285",
            Self::UnsupportedRuntimeExpression => "WD4023",
            Self::ExpressionBudgetExceeded => "WD1286",
            Self::NonIterableExpression => "WD1287",
            Self::CollectionBudgetExceeded => "WD1288",
            Self::ExpansionBudgetExceeded => "WD1289",
            Self::MissingInputField => "WD1290",
            Self::UnknownInputField => "WD1291",
            Self::DuplicateInputField => "WD1292",
            Self::DuplicateCallable => "WD1293",
            Self::DuplicateCallableParameter => "WD1294",
            Self::UnknownCallable => "WD1295",
            Self::MissingCallableArgument => "WD1296",
            Self::UnknownCallableArgument => "WD1297",
            Self::DuplicateCallableArgument => "WD1298",
            Self::InvalidCallableArgumentOrder => "WD1299",
            Self::CallableArgumentTypeMismatch => "WD1300",
            Self::CallableReturnTypeMismatch => "WD1301",
            Self::CallableKindMismatch => "WD1302",
            Self::RecursiveCallable => "WD1303",
            Self::CallableBudgetExceeded => "WD1304",
            Self::InvalidCallable => "WD1305",
            Self::DuplicateEnum => "WD1306",
            Self::DuplicateEnumVariant => "WD1307",
            Self::UnknownType => "WD1308",
            Self::InvalidEnumValue => "WD1309",
            Self::InvalidMatchType => "WD1310",
            Self::UnknownMatchVariant => "WD1311",
            Self::DuplicateMatchPattern => "WD1312",
            Self::NonExhaustiveMatch => "WD1313",
            Self::UnreachableMatchPattern => "WD1314",
            Self::InvalidMatchPattern => "WD1315",
            Self::DuplicateBreakArgument => "WD1320",
            Self::InvalidBreakArgument => "WD1321",
            Self::UnsupportedBreakArgument => "WD4024",
            Self::MissingLinkArgument => "WD1322",
            Self::DuplicateLinkArgument => "WD1323",
            Self::InvalidLinkArgument => "WD1324",
            Self::EmptyLink => "WD1325",
            Self::UnsupportedLinkArgument => "WD4025",
            Self::NestedLink => "WD4026",
            Self::DuplicateNumbering => "WD1330",
            Self::DuplicateNumberingProperty => "WD1331",
            Self::InvalidNumberingProperty => "WD1332",
            Self::UnsupportedNumberingProperty => "WD4027",
            Self::UnknownNumbering => "WD1333",
            Self::DuplicateHeadingNumbering => "WD1334",
            Self::DuplicateListArgument => "WD1335",
            Self::InvalidListArgument => "WD1336",
            Self::UnsupportedListArgument => "WD4028",
            Self::DuplicateListId => "WD1337",
            Self::UnknownListId => "WD1338",
            Self::ListDepthExceeded => "WD1339",
            Self::DuplicateSettings => "WD1340",
            Self::DuplicateSettingsProperty => "WD1341",
            Self::InvalidSettingsProperty => "WD1342",
            Self::UnsupportedSettingsProperty => "WD4029",
            Self::MissingSymbolArgument => "WD1343",
            Self::DuplicateSymbolArgument => "WD1344",
            Self::InvalidSymbolArgument => "WD1345",
            Self::UnsupportedSymbolArgument => "WD4030",
            Self::MissingMathArgument => "WD1346",
            Self::DuplicateMathArgument => "WD1347",
            Self::InvalidMathArgument => "WD1348",
            Self::InvalidMathExpression => "WD1349",
            Self::UnsupportedMathArgument => "WD4031",
            Self::ModuleLoadFailed => "WD2001",
            Self::ModuleCycle => "WD2002",
            Self::DuplicateImportAlias => "WD2003",
            Self::InvalidImportAlias => "WD2004",
            Self::ModuleBudgetExceeded => "WD2005",
            Self::ModuleDepthExceeded => "WD2006",
            Self::ConflictingImportedDeclaration => "WD2007",
            Self::DuplicatePreset => "WD2008",
            Self::InvalidPresetKind => "WD2009",
            Self::UnknownPreset => "WD2010",
            Self::InvalidIncludeArgument => "WD2011",
            Self::ChildrenOutsideComponent => "WD2012",
            Self::UnexpectedComponentBody => "WD2013",
            Self::UnknownImportAlias => "WD2015",
            Self::BibliographyLoadFailed => "WD2101",
            Self::InvalidBibliographySyntax => "WD2102",
            Self::DuplicateBibliographyKey => "WD2103",
            Self::UnknownCitationKey => "WD2104",
            Self::DuplicateBibliographyProperty => "WD2106",
            Self::InvalidBibliographyProperty => "WD2107",
            Self::UnsupportedBibliographyProperty => "WD4032",
            Self::MissingCiteArgument => "WD2108",
            Self::DuplicateCiteArgument => "WD2109",
            Self::InvalidCiteArgument => "WD2110",
            Self::UnsupportedCiteArgument => "WD4033",
            Self::MissingCaptionArgument => "WD2113",
            Self::DuplicateCaptionArgument => "WD2111",
            Self::InvalidCaptionArgument => "WD2112",
            Self::UnsupportedCaptionArgument => "WD4034",
            Self::MissingCodeArgument => "WD2120",
            Self::DuplicateCodeArgument => "WD2121",
            Self::InvalidCodeArgument => "WD2122",
            Self::UnsupportedCodeArgument => "WD4035",
            Self::InvalidXmlCharacter => "WD5001",
            Self::InternalInvariant => "WD6001",
        }
    }
}
impl fmt::Display for DiagnosticCode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}
