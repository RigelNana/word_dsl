use super::*;

#[derive(Clone, Copy)]
struct NoAssets;

impl AssetStore for NoAssets {
    type Error = &'static str;

    fn load(&self, _key: &str) -> Result<Vec<u8>, Self::Error> {
        Err("asset not found")
    }
}

fn compile_with_inputs(source: &str, inputs: &InputValues) -> Result<Vec<u8>, Box<dyn Error>> {
    Ok(Compiler::new()
        .build_with_inputs(source, inputs, &NoAssets, Cursor::new(Vec::new()))?
        .into_output()
        .into_inner())
}

fn invalid_codes(
    source: &str,
    inputs: &InputValues,
) -> Result<Vec<DiagnosticCode>, Box<dyn Error>> {
    let sentinel = b"destination must remain untouched".to_vec();
    let failure = match Compiler::new().build_with_inputs(
        source,
        inputs,
        &NoAssets,
        Cursor::new(sentinel.clone()),
    ) {
        Err(BuildError::InvalidSource(failure)) => failure,
        Err(BuildError::Emit(error)) => return Err(Box::new(error)),
        Ok(_) => return Err(io::Error::other("invalid parameter source compiled").into()),
    };
    let codes = failure
        .diagnostics()
        .iter()
        .map(|diagnostic| diagnostic.code())
        .collect();
    assert_eq!(failure.into_output().get_ref(), &sentinel);
    Ok(codes)
}

#[test]
fn params_bindings_operators_interpolation_and_if_are_deterministic_and_schema_valid()
-> Result<(), Box<dyn Error>> {
    let source = concat!(
        "---\n",
        "params {\n",
        "  customer: string,\n",
        "  approved: bool = false,\n",
        "  count: int = 2,\n",
        "  amount: decimal = 1.50\n",
        "}\n",
        "let title = \"Customer: \" + params.customer\n",
        "let eligible = params.approved && params.count >= 2\n",
        "---\n",
        "@document {\n",
        "  @if eligible {\n",
        "    @p [@title]\n",
        "  } @else {\n",
        "    @p [Rejected]\n",
        "  }\n",
        "  @p [Amount @params.amount]\n",
        "  @sdt.checkbox(checked: eligible) {\n",
        "    @p [Signed]\n",
        "  }\n",
        "}\n",
    );
    let inputs = InputValues::from_json_str(concat!(
        "{",
        r#""customer":"Acme & Sons","approved":true,"count":3,"amount":12.3400"#,
        "}",
    ))?;

    let first = compile_with_inputs(source, &inputs)?;
    let second = compile_with_inputs(source, &inputs)?;
    assert_eq!(first, second);
    let xml = zip_entry_text(&first, "word/document.xml")?;
    assert!(xml.contains("<w:t>Customer: Acme &amp; Sons</w:t>"));
    assert!(!xml.contains("Rejected"));
    assert!(xml.contains("<w:t>Amount 12.34</w:t>"));
    assert!(xml.contains(r#"<w14:checked w14:val="1"/>"#));
    let rejected_inputs = InputValues::from_json_str(concat!(
        "{",
        r#""customer":"Acme & Sons","approved":false,"count":3,"amount":12.3400"#,
        "}",
    ))?;
    let rejected = compile_with_inputs(source, &rejected_inputs)?;
    assert_ne!(first, rejected);
    let rejected_xml = zip_entry_text(&rejected, "word/document.xml")?;
    assert!(rejected_xml.contains("<w:t>Rejected</w:t>"));
    assert!(!rejected_xml.contains("Customer:"));
    assert!(rejected_xml.contains(r#"<w14:checked w14:val="0"/>"#));

    let mut document = WordprocessingDocument::new(Cursor::new(first))?;
    let validation_errors = document.validate()?;
    assert!(
        validation_errors.is_empty(),
        "OOXML validation errors: {validation_errors:#?}"
    );
    Ok(())
}

#[test]
fn defaults_overrides_and_every_v019_operator_share_one_exact_evaluator()
-> Result<(), Box<dyn Error>> {
    let source = concat!(
        "---\n",
        "params {\n",
        "  name: string = \"Default\",\n",
        "  count: int = 2,\n",
        "  price: decimal = 1.25,\n",
        "  active: bool = true\n",
        "}\n",
        "let valid = !false && params.active && (params.count + 1 == 3)",
        " && params.count != 0 && params.count < 3 && params.count <= 2",
        " && params.count > 1 && params.count >= 2",
        " && (params.price + 0.75 == 2.00)\n",
        "let label = \"Name \" + params.name\n",
        "---\n",
        "@document {\n",
        "  @if valid || false { @p [@label] } @else { @p [invalid] }\n",
        "  @p [@{ -5 } @{ -1.25 }]\n",
        "}\n",
    );

    let defaults = compile_with_inputs(source, &InputValues::new())?;
    let defaults_xml = zip_entry_text(&defaults, "word/document.xml")?;
    assert!(defaults_xml.contains("<w:t>Name Default</w:t>"));
    assert!(defaults_xml.contains("<w:t>-5 -1.25</w:t>"));
    assert!(!defaults_xml.contains("invalid"));

    let mut override_name = InputValues::new();
    override_name.insert("name", "Override");
    let overridden = compile_with_inputs(source, &override_name)?;
    let overridden_xml = zip_entry_text(&overridden, "word/document.xml")?;
    assert!(overridden_xml.contains("<w:t>Name Override</w:t>"));
    assert_ne!(defaults, overridden);
    Ok(())
}

#[test]
fn nested_if_expands_inside_content_control_and_textbox_before_core_lowering()
-> Result<(), Box<dyn Error>> {
    let source = concat!(
        "---\n",
        "params { show: bool }\n",
        "---\n",
        "@document {\n",
        "  @sdt.rich_text {\n",
        "    @if params.show { @p [Control yes] } @else { @p [Control no] }\n",
        "  }\n",
        "  @textbox(width: 100pt, height: 50pt) {\n",
        "    @if !params.show { @p [Textbox no] } @else { @p [Textbox yes] }\n",
        "  }\n",
        "  @if params.show {\n",
        "    @table(columns: [1in]) { @row { @cell [Table yes] } }\n",
        "  } @else {\n",
        "    @image(source: \"must-not-be-loaded.png\")\n",
        "  }\n",
        "}\n",
    );
    let mut inputs = InputValues::new();
    inputs.insert("show", true);

    let bytes = compile_with_inputs(source, &inputs)?;
    let xml = zip_entry_text(&bytes, "word/document.xml")?;
    assert!(xml.contains("Control yes"));
    assert!(!xml.contains("Control no"));
    assert!(xml.contains("Textbox yes"));
    assert!(!xml.contains("Textbox no"));
    assert!(xml.contains("Table yes"));
    assert!(!xml.contains("Table no"));
    Ok(())
}
#[test]
fn expression_diagnostic_points_at_the_failing_source_name() -> Result<(), Box<dyn Error>> {
    let source =
        "---\nparams { present: string = \"ok\" }\nlet value = params.missing\n---\n@p [x]";
    let failure = match Compiler::new().build_with_inputs(
        source,
        &InputValues::new(),
        &NoAssets,
        Cursor::new(Vec::new()),
    ) {
        Err(BuildError::InvalidSource(failure)) => failure,
        Err(BuildError::Emit(error)) => return Err(Box::new(error)),
        Ok(_) => return Err(io::Error::other("unknown member compiled").into()),
    };
    assert_eq!(failure.diagnostics().len(), 1);
    let diagnostic = &failure.diagnostics()[0];
    assert_eq!(diagnostic.code(), DiagnosticCode::UnknownMember);
    let span = diagnostic.primary_span();
    assert_eq!(
        &source[span.start() as usize..span.end() as usize],
        "missing"
    );
    Ok(())
}

#[test]
fn input_json_and_decimal_boundaries_are_explicit() -> Result<(), Box<dyn Error>> {
    assert_eq!(DecimalValue::new(1_200, 3)?.to_string(), "1.2");
    let normalized_boundary = DecimalValue::new(10, 39)?;
    assert_eq!(normalized_boundary.coefficient(), 1);
    assert_eq!(normalized_boundary.scale(), 38);
    assert_eq!(normalized_boundary.to_string().len(), 40);
    assert!(DecimalValue::new(1, 39).is_err());
    assert!("1e-39".parse::<DecimalValue>().is_err());
    assert!(matches!(
        InputValues::from_json_str("[]"),
        Err(InputJsonError::NotObject)
    ));
    let nulls = InputValues::from_json_str(r#"{"nested":null}"#)?;
    let mut expected_nulls = InputValues::new();
    expected_nulls.insert("nested", InputValue::Option(None));
    assert_eq!(nulls, expected_nulls);
    assert!(matches!(
        InputValues::from_json_str(r#"{"too_precise":1e-39}"#),
        Err(InputJsonError::NumberOutOfRange { name }) if name == "too_precise"
    ));
    Ok(())
}

#[test]
fn parameter_and_expression_failures_have_stable_codes_and_never_write()
-> Result<(), Box<dyn Error>> {
    let mut named_string = InputValues::new();
    named_string.insert("name", "value");
    let mut duplicate_name = InputValues::new();
    duplicate_name
        .insert("name", "first")
        .insert("name", "second");
    let mut wrong_name_type = InputValues::new();
    wrong_name_type.insert("name", "not an integer");
    let mut unknown = InputValues::new();
    unknown.insert("unknown", "value");
    let duplicate_json = InputValues::from_json_str(r#"{"name":"first","name":"second"}"#)?;
    let long_condition = format!("@document {{ @if {}true {{ @p [yes] }} }}", "!".repeat(513));
    let empty = InputValues::new();
    let cases: Vec<(&str, &InputValues, Vec<DiagnosticCode>)> = vec![
        (
            "---\nparams { name: string }\nparams { other: string }\n---\n@p [x]",
            &named_string,
            vec![DiagnosticCode::DuplicateParams],
        ),
        (
            "---\nparams { name: unsupported }\n---\n@p [x]",
            &empty,
            vec![DiagnosticCode::UnknownType],
        ),
        (
            "---\nparams { name: string, name: string }\n---\n@p [x]",
            &named_string,
            vec![DiagnosticCode::DuplicateParameter],
        ),
        (
            "---\nparams { name: string }\n---\n@p [x]",
            &empty,
            vec![DiagnosticCode::MissingInput],
        ),
        ("@p [x]", &unknown, vec![DiagnosticCode::UnknownInput]),
        (
            "---\nparams { name: string }\n---\n@p [x]",
            &duplicate_name,
            vec![DiagnosticCode::DuplicateInput],
        ),
        (
            "---\nparams { name: string }\n---\n@p [x]",
            &duplicate_json,
            vec![DiagnosticCode::DuplicateInput],
        ),
        (
            "---\nparams { name: int }\n---\n@p [x]",
            &wrong_name_type,
            vec![DiagnosticCode::InputTypeMismatch],
        ),
        (
            "---\nparams { name: int = \"wrong\" }\n---\n@p [x]",
            &empty,
            vec![DiagnosticCode::DefaultTypeMismatch],
        ),
        (
            "---\nparams { name: string = params.name }\n---\n@p [x]",
            &empty,
            vec![DiagnosticCode::RuntimeDefaultReference],
        ),
        (
            "---\nlet value = 1\nlet value = 2\n---\n@p [x]",
            &empty,
            vec![DiagnosticCode::DuplicateBinding],
        ),
        (
            "---\nlet value = missing\n---\n@p [x]",
            &empty,
            vec![DiagnosticCode::UndefinedName],
        ),
        (
            "---\nparams { name: string = \"ok\" }\nlet value = params.missing\n---\n@p [x]",
            &empty,
            vec![DiagnosticCode::UnknownMember],
        ),
        (
            "---\nlet value = 1 + \"wrong\"\n---\n@p [x]",
            &empty,
            vec![DiagnosticCode::InvalidExpressionType],
        ),
        (
            "---\nlet value = 9223372036854775807 + 1\n---\n@p [x]",
            &empty,
            vec![DiagnosticCode::ExpressionOverflow],
        ),
        (
            "@document { @if 1 { @p [x] } }",
            &empty,
            vec![DiagnosticCode::NonBooleanCondition],
        ),
        (
            "@p [@{ true }]",
            &empty,
            vec![DiagnosticCode::InvalidInterpolationType],
        ),
        (
            concat!(
                "---\n",
                "params { name: string = \"alias\" }\n",
                "---\n",
                "@sdt.rich_text(alias: params.name) { @p [x] }",
            ),
            &empty,
            vec![DiagnosticCode::UnsupportedRuntimeExpression],
        ),
        (
            long_condition.as_str(),
            &empty,
            vec![DiagnosticCode::ExpressionBudgetExceeded],
        ),
    ];

    for (source, inputs, expected) in cases {
        assert_eq!(invalid_codes(source, inputs)?, expected, "source: {source}");
    }
    Ok(())
}

#[test]
fn recursive_inputs_nested_for_and_loop_local_expressions_are_deterministic()
-> Result<(), Box<dyn Error>> {
    let source = concat!(
        "---\n",
        "params {\n",
        "  groups: list<{\n",
        "    name: string,\n",
        "    enabled: bool,\n",
        "    items: list<{ label: string, values: list<decimal> }>,\n",
        "  }>\n",
        "}\n",
        "let marks = [\"!\", \"?\"]\n",
        "---\n",
        "@document {\n",
        "  @for group in params.groups {\n",
        "    @sdt.checkbox(checked: group.enabled) {\n",
        "      @p [Group @group.name]\n",
        "    }\n",
        "    @if group.enabled {\n",
        "      @for item in group.items {\n",
        "        @p [Item @item.label]\n",
        "        @for item in item.values { @p [Value @item] }\n",
        "        @p [After @item.label]\n",
        "      }\n",
        "    } @else { @p [Disabled @group.name] }\n",
        "  }\n",
        "  @textbox(width: 100pt, height: 50pt) {\n",
        "    @for mark in marks { @p [Mark @mark] }\n",
        "  }\n",
        "}\n",
    );
    let first_inputs = InputValues::from_json_str(concat!(
        r#"{"groups":[{"items":[{"values":[2.500,3.0],"label":"A"}],"enabled":true,"name":"First"},"#,
        r#"{"name":"Second","items":[],"enabled":false}]}"#,
    ))?;
    let reordered_inputs = InputValues::from_json_str(concat!(
        r#"{"groups":[{"name":"First","enabled":true,"items":[{"label":"A","values":[2.5,3.0]}]},"#,
        r#"{"enabled":false,"items":[],"name":"Second"}]}"#,
    ))?;

    let first = compile_with_inputs(source, &first_inputs)?;
    let repeated = compile_with_inputs(source, &first_inputs)?;
    let reordered = compile_with_inputs(source, &reordered_inputs)?;
    assert_eq!(first, repeated);
    assert_eq!(first, reordered);

    let xml = zip_entry_text(&first, "word/document.xml")?;
    let expected = [
        "Group First",
        "Item A",
        "Value 2.5",
        "Value 3",
        "After A",
        "Group Second",
        "Disabled Second",
        "Mark !",
        "Mark ?",
    ];
    let positions =
        expected.map(|text| xml.find(text).unwrap_or_else(|| panic!("missing `{text}`")));
    assert!(positions.windows(2).all(|pair| pair[0] < pair[1]));
    assert_eq!(xml.matches(r#"<w14:checked w14:val="1"/>"#).count(), 1);
    assert_eq!(xml.matches(r#"<w14:checked w14:val="0"/>"#).count(), 1);

    let mut document = WordprocessingDocument::new(Cursor::new(first))?;
    let validation_errors = document.validate()?;
    assert!(
        validation_errors.is_empty(),
        "OOXML validation errors: {validation_errors:#?}"
    );
    Ok(())
}

#[test]
fn for_expands_in_every_block_story_before_core_lowering() -> Result<(), Box<dyn Error>> {
    let source = concat!(
        "---\n",
        "params { labels: list<string> }\n",
        "---\n",
        "@section {\n",
        "  @header {\n",
        "    @for label in params.labels { @p [Header @label] }\n",
        "  }\n",
        "  @footer {\n",
        "    @for label in params.labels { @p [Footer @label] }\n",
        "  }\n",
        "  @for label in params.labels { @p [Body @label] }\n",
        "  @sdt.rich_text {\n",
        "    @for label in params.labels { @p [Control @label] }\n",
        "  }\n",
        "  @textbox(width: 100pt, height: 50pt) {\n",
        "    @for label in params.labels { @p [Textbox @label] }\n",
        "  }\n",
        "  @p [Note @footnote {\n",
        "    @for label in params.labels { @p [Footnote @label] }\n",
        "  }]\n",
        "  @p [Note @endnote {\n",
        "    @for label in params.labels { @p [Endnote @label] }\n",
        "  }]\n",
        "  @p [@comment(author: \"A\") [anchor] {\n",
        "    @for label in params.labels { @p [Comment @label] }\n",
        "  }]\n",
        "}\n",
    );
    let inputs = InputValues::from_json_str(r#"{"labels":["A","B"]}"#)?;
    let bytes = compile_with_inputs(source, &inputs)?;
    let expected = [
        ("Header", "word/header1.xml"),
        ("Footer", "word/footer1.xml"),
        ("Body", "word/document.xml"),
        ("Control", "word/document.xml"),
        ("Textbox", "word/document.xml"),
        ("Footnote", "word/footnotes.xml"),
        ("Endnote", "word/endnotes.xml"),
        ("Comment", "word/comments.xml"),
    ];
    for (label, part) in expected {
        let xml = zip_entry_text(&bytes, part)?;
        assert!(
            xml.contains(&format!("{label} A")),
            "missing {label} A in {part}"
        );
        assert!(
            xml.contains(&format!("{label} B")),
            "missing {label} B in {part}"
        );
    }

    let mut document = WordprocessingDocument::new(Cursor::new(bytes))?;
    let validation_errors = document.validate()?;
    assert!(
        validation_errors.is_empty(),
        "OOXML validation errors: {validation_errors:#?}"
    );
    Ok(())
}

#[test]
fn recursive_input_for_and_expansion_budget_failures_have_stable_codes()
-> Result<(), Box<dyn Error>> {
    let schema = concat!(
        "---\n",
        "params {\n",
        "  groups: list<{ name: string, enabled: bool, items: list<int> }>\n",
        "}\n",
        "---\n",
        "@for group in params.groups { @p [@group.name] }\n",
    );
    let malformed = InputValues::from_json_str(
        r#"{"groups":[{"enabled":"yes","items":[],"items":[],"extra":1}]}"#,
    )?;
    assert_eq!(
        invalid_codes(schema, &malformed)?,
        [
            DiagnosticCode::InputTypeMismatch,
            DiagnosticCode::MissingInputField,
            DiagnosticCode::UnknownInputField,
            DiagnosticCode::DuplicateInputField,
        ]
    );

    assert_eq!(
        invalid_codes("@for item in 1 { @p [x] }", &InputValues::new())?,
        [DiagnosticCode::NonIterableExpression]
    );

    let local_member_inputs = InputValues::from_json_str(r#"{"rows":[{"name":"only"}]}"#)?;
    assert_eq!(
        invalid_codes(
            concat!(
                "---\n",
                "params { rows: list<{ name: string }> }\n",
                "---\n",
                "@for row in params.rows { @p [@row.missing] }\n",
            ),
            &local_member_inputs,
        )?,
        [DiagnosticCode::UnknownMember]
    );

    let nested_for = format!(
        "---\nparams {{ items: list<int> }}\n---\n{}@p [x]\n{}",
        "@for item in params.items {\n".repeat(129),
        "}\n".repeat(129),
    );
    let mut nested_inputs = InputValues::new();
    nested_inputs.insert("items", InputValue::List(vec![InputValue::from(1_i64)]));
    assert_eq!(
        invalid_codes(&nested_for, &nested_inputs)?,
        [DiagnosticCode::ExpansionBudgetExceeded]
    );

    let mut oversized = InputValues::new();
    oversized.insert(
        "items",
        InputValue::List((0_i64..=100_000).map(InputValue::from).collect()),
    );
    assert_eq!(
        invalid_codes(
            "---\nparams { items: list<int> }\n---\n@for item in params.items { @p [x] }",
            &oversized,
        )?,
        [DiagnosticCode::CollectionBudgetExceeded]
    );

    let values = InputValue::List((0_i64..224).map(InputValue::from).collect());
    let mut expansion = InputValues::new();
    expansion
        .insert("rows", values.clone())
        .insert("columns", values);
    assert_eq!(
        invalid_codes(
            concat!(
                "---\n",
                "params { rows: list<int>, columns: list<int> }\n",
                "---\n",
                "@for row in params.rows {\n",
                "  @for column in params.columns { @p [x] }\n",
                "}\n",
            ),
            &expansion,
        )?,
        [DiagnosticCode::ExpansionBudgetExceeded]
    );
    Ok(())
}

#[test]
fn comprehensions_ranges_callables_and_shadowing_are_deterministic_and_schema_valid()
-> Result<(), Box<dyn Error>> {
    let source = concat!(
        "---\n",
        "params {\n",
        "  offices: list<{ name: string, active: bool, seats: int }>\n",
        "}\n",
        "fn double(value: int) -> int = value * 2\n",
        "fn keep(value: bool) -> bool = value\n",
        "fn empty() -> list<int> = [item for item in []]\n",
        "component badge(label: string, amount: int) -> inline [**@label**=@amount]\n",
        "let item = \"outer\"\n",
        "let active = [office for office in params.offices if keep(office.active)]\n",
        "let doubled = [double(item) for item in 1..=3]\n",
        "let empty_values = empty()\n",
        "---\n",
        "@document {\n",
        "  @p [Scope @item]\n",
        "  @for office in active {\n",
        "    @p [@badge(label: office.name, amount: double(office.seats))]\n",
        "  }\n",
        "  @for item in doubled { @p [Number @item] }\n",
        "  @for item in empty_values { @p [Never @item] }\n",
        "}\n",
    );
    let inputs = InputValues::from_json_str(concat!(
        r#"{"offices":[{"name":"Alpha","active":true,"seats":7},"#,
        r#"{"name":"Beta","active":false,"seats":11},"#,
        r#"{"name":"Gamma","active":true,"seats":13}]}"#,
    ))?;

    let first = compile_with_inputs(source, &inputs)?;
    let second = compile_with_inputs(source, &inputs)?;
    assert_eq!(first, second);
    let xml = zip_entry_text(&first, "word/document.xml")?;
    let expected = [
        "Scope outer",
        "Alpha",
        "=14",
        "Gamma",
        "=26",
        "Number 2",
        "Number 4",
        "Number 6",
    ];
    let positions =
        expected.map(|text| xml.find(text).unwrap_or_else(|| panic!("missing `{text}`")));
    assert!(positions.windows(2).all(|pair| pair[0] < pair[1]));
    assert!(!xml.contains("Beta"));
    assert!(!xml.contains("=22"));
    assert!(!xml.contains("Never"));

    let mut document = WordprocessingDocument::new(Cursor::new(first))?;
    let validation_errors = document.validate()?;
    assert!(
        validation_errors.is_empty(),
        "OOXML validation errors: {validation_errors:#?}"
    );
    Ok(())
}

#[test]
fn comprehension_type_and_budget_failures_have_stable_codes_and_never_write()
-> Result<(), Box<dyn Error>> {
    let cases = [
        (
            "---\nlet bad = [item for item in 1]\n---\n@p [x]",
            DiagnosticCode::NonIterableExpression,
        ),
        (
            "---\nlet bad = [item for item in [1] if item]\n---\n@p [x]",
            DiagnosticCode::NonBooleanCondition,
        ),
        (
            "---\nfn bad(values: list<int>) -> list<int> = [\"x\" for item in values]\n---\n@p [x]",
            DiagnosticCode::CallableReturnTypeMismatch,
        ),
        (
            "---\nlet too_many = [item for item in 1..=100000]\n---\n@p [x]",
            DiagnosticCode::CollectionBudgetExceeded,
        ),
    ];
    for (source, expected) in cases {
        assert_eq!(
            invalid_codes(source, &InputValues::new())?,
            [expected],
            "source: {source}"
        );
    }
    Ok(())
}

#[test]
fn enums_options_match_and_optional_access_are_deterministic_and_schema_valid()
-> Result<(), Box<dyn Error>> {
    let source = concat!(
        "---\n",
        "enum Trend { up, flat, down }\n",
        "params {\n",
        "  trend: Trend,\n",
        "  nickname: option<string>,\n",
        "  profile: option<{ name: option<string> }>,\n",
        "  salutation: option<string> = \"friend\",\n",
        "  default_trend: Trend = .flat,\n",
        "  lazy_value: option<int> = 1\n",
        "}\n",
        "fn present_or(value: option<string>, fallback: string) -> string =\n",
        "  match value {\n",
        "    none => fallback\n",
        "    present => present\n",
        "  }\n",
        "fn overflow(value: int) -> int = 9223372036854775807 + value\n",
        "let shown_name = present_or(params.nickname, \"anonymous\")\n",
        "let profile_name = params.profile?.name ?? \"unknown\"\n",
        "let shown_salutation = params.salutation ?? \"none\"\n",
        "let lazy_probe = params.lazy_value ?? overflow(1)\n",
        "let is_rising = params.trend == .up && .up == params.trend && params.default_trend != .down\n",
        "let default_state = match params.default_trend {\n",
        "  .flat => \"D-flat\"\n",
        "  _ => \"D-other\"\n",
        "}\n",
        "---\n",
        "@document {\n",
        "  @match params.trend {\n",
        "    .up => {\n",
        "      @if is_rising {\n",
        "        @p [Rising: @shown_name / @profile_name / @shown_salutation / @default_state / @lazy_probe]\n",
        "      }\n",
        "    }\n",
        "    Trend.flat => { @p [Steady] }\n",
        "    .down => {\n",
        "      @p [Falling: @shown_name / @profile_name / @shown_salutation / @default_state / @lazy_probe]\n",
        "    }\n",
        "  }\n",
        "}\n",
    );

    let omitted = InputValues::from_json_str(r#"{"trend":"up","profile":{}}"#)?;
    let first = compile_with_inputs(source, &omitted)?;
    let second = compile_with_inputs(source, &omitted)?;
    assert_eq!(first, second);
    let first_xml = zip_entry_text(&first, "word/document.xml")?;
    assert!(first_xml.contains("Rising: anonymous / unknown / friend / D-flat / 1"));
    assert!(!first_xml.contains("Steady"));
    assert!(!first_xml.contains("Falling"));

    let present = InputValues::from_json_str(
        r#"{"trend":"down","nickname":"Ada","profile":{"name":"Core"},"salutation":null}"#,
    )?;
    let present_bytes = compile_with_inputs(source, &present)?;
    let present_xml = zip_entry_text(&present_bytes, "word/document.xml")?;
    assert!(present_xml.contains("Falling: Ada / Core / none / D-flat / 1"));
    assert!(!present_xml.contains("Rising"));
    assert!(!present_xml.contains("Steady"));

    for bytes in [first, present_bytes] {
        let mut document = WordprocessingDocument::new(Cursor::new(bytes))?;
        let validation_errors = document.validate()?;
        assert!(
            validation_errors.is_empty(),
            "OOXML validation errors: {validation_errors:#?}"
        );
    }
    Ok(())
}

#[test]
fn block_match_expands_only_the_selected_arm_in_every_existing_story() -> Result<(), Box<dyn Error>>
{
    let source = concat!(
        "---\n",
        "enum Flag { on, off }\n",
        "params { flag: Flag }\n",
        "---\n",
        "@section {\n",
        "  @header {\n",
        "    @match params.flag {\n",
        "      .on => { @p [Header on] }\n",
        "      _ => { @p [Header off] }\n",
        "    }\n",
        "  }\n",
        "  @footer {\n",
        "    @match params.flag {\n",
        "      Flag.on => { @p [Footer on] }\n",
        "      _ => { @p [Footer off] }\n",
        "    }\n",
        "  }\n",
        "  @match params.flag {\n",
        "    .on => { @p [Body on] }\n",
        "    _ => { @p [Body off] }\n",
        "  }\n",
        "  @sdt.rich_text {\n",
        "    @match params.flag {\n",
        "      .on => { @p [Control on] }\n",
        "      _ => { @p [Control off] }\n",
        "    }\n",
        "  }\n",
        "  @textbox(width: 100pt, height: 50pt) {\n",
        "    @match params.flag {\n",
        "      .on => { @p [Textbox on] }\n",
        "      _ => { @p [Textbox off] }\n",
        "    }\n",
        "  }\n",
        "  @p [Foot @footnote {\n",
        "    @match params.flag {\n",
        "      .on => { @p [Footnote on] }\n",
        "      _ => { @p [Footnote off] }\n",
        "    }\n",
        "  } End @endnote {\n",
        "    @match params.flag {\n",
        "      .on => { @p [Endnote on] }\n",
        "      _ => { @p [Endnote off] }\n",
        "    }\n",
        "  }]\n",
        "  @p [@comment(author: \"A\") [anchor] {\n",
        "    @match params.flag {\n",
        "      .on => { @p [Comment on] }\n",
        "      _ => { @p [Comment off] }\n",
        "    }\n",
        "  }]\n",
        "}\n",
    );
    let inputs = InputValues::from_json_str(r#"{"flag":"on"}"#)?;
    let first = compile_with_inputs(source, &inputs)?;
    let second = compile_with_inputs(source, &inputs)?;
    assert_eq!(first, second);

    let stories = [
        (
            zip_entry_text(&first, "word/document.xml")?,
            ["Body on", "Control on", "Textbox on"],
        ),
        (
            zip_entry_text(&first, "word/header1.xml")?,
            ["Header on", "", ""],
        ),
        (
            zip_entry_text(&first, "word/footer1.xml")?,
            ["Footer on", "", ""],
        ),
        (
            zip_entry_text(&first, "word/footnotes.xml")?,
            ["Footnote on", "", ""],
        ),
        (
            zip_entry_text(&first, "word/endnotes.xml")?,
            ["Endnote on", "", ""],
        ),
        (
            zip_entry_text(&first, "word/comments.xml")?,
            ["Comment on", "", ""],
        ),
    ];
    for (xml, selected) in stories {
        for text in selected.into_iter().filter(|text| !text.is_empty()) {
            assert!(xml.contains(text), "missing selected story text `{text}`");
        }
        assert!(!xml.contains(" off"), "unselected arm leaked into `{xml}`");
    }

    let mut document = WordprocessingDocument::new(Cursor::new(first))?;
    let validation_errors = document.validate()?;
    assert!(
        validation_errors.is_empty(),
        "OOXML validation errors: {validation_errors:#?}"
    );
    Ok(())
}

#[test]
fn enum_option_and_match_failures_have_stable_codes_and_never_write() -> Result<(), Box<dyn Error>>
{
    let mut trend_up = InputValues::new();
    trend_up.insert("trend", InputValue::from("up"));
    let mut trend_missing = InputValues::new();
    trend_missing.insert("trend", InputValue::from("missing"));
    let mut count = InputValues::new();
    count.insert("count", InputValue::from(1_i64));
    let null_count = InputValues::from_json_str(r#"{"count":null}"#)?;

    let cases = [
        (
            concat!(
                "---\n",
                "enum Trend { up }\n",
                "enum Trend { down }\n",
                "params { trend: Trend }\n",
                "---\n",
                "@p [x]\n",
            ),
            &trend_up,
            DiagnosticCode::DuplicateEnum,
        ),
        (
            concat!(
                "---\n",
                "enum Trend { up, up }\n",
                "params { trend: Trend }\n",
                "---\n",
                "@p [x]\n",
            ),
            &trend_up,
            DiagnosticCode::DuplicateEnumVariant,
        ),
        (
            "---\nparams { value: option<option<string>> }\n---\n@p [x]\n",
            &InputValues::new(),
            DiagnosticCode::InvalidParameter,
        ),
        (
            "---\nparams { value: Missing }\n---\n@p [x]\n",
            &InputValues::new(),
            DiagnosticCode::UnknownType,
        ),
        (
            concat!(
                "---\n",
                "enum Trend { up }\n",
                "params { trend: Trend }\n",
                "---\n",
                "@p [x]\n",
            ),
            &trend_missing,
            DiagnosticCode::InvalidEnumValue,
        ),
        (
            "---\nparams { count: int }\n---\n@p [x]\n",
            &null_count,
            DiagnosticCode::InputTypeMismatch,
        ),
        (
            concat!(
                "---\n",
                "enum Trend { up, down }\n",
                "params { trend: Trend }\n",
                "---\n",
                "@match params.trend {\n",
                "  .up => { @p [x] }\n",
                "}\n",
            ),
            &trend_up,
            DiagnosticCode::NonExhaustiveMatch,
        ),
        (
            concat!(
                "---\n",
                "params { name: option<string> }\n",
                "---\n",
                "@match params.name {\n",
                "  none => { @p [x] }\n",
                "}\n",
            ),
            &InputValues::new(),
            DiagnosticCode::NonExhaustiveMatch,
        ),
        (
            concat!(
                "---\n",
                "enum Trend { up, down }\n",
                "params { trend: Trend }\n",
                "---\n",
                "@match params.trend {\n",
                "  Trend.up => { @p [x] }\n",
                "  .up => { @p [duplicate] }\n",
                "  _ => { @p [fallback] }\n",
                "}\n",
            ),
            &trend_up,
            DiagnosticCode::DuplicateMatchPattern,
        ),
        (
            concat!(
                "---\n",
                "enum Trend { up }\n",
                "params { trend: Trend }\n",
                "---\n",
                "@match params.trend {\n",
                "  up => { @p [x] }\n",
                "  _ => { @p [fallback] }\n",
                "}\n",
            ),
            &trend_up,
            DiagnosticCode::InvalidMatchPattern,
        ),
        (
            concat!(
                "---\n",
                "params { name: option<string> }\n",
                "---\n",
                "@match params.name {\n",
                "  .none => { @p [x] }\n",
                "  _ => { @p [fallback] }\n",
                "}\n",
            ),
            &InputValues::new(),
            DiagnosticCode::InvalidMatchPattern,
        ),
        (
            concat!(
                "---\n",
                "enum Trend { up }\n",
                "params { trend: Trend }\n",
                "---\n",
                "@match params.trend {\n",
                "  .missing => { @p [x] }\n",
                "  _ => { @p [fallback] }\n",
                "}\n",
            ),
            &trend_up,
            DiagnosticCode::UnknownMatchVariant,
        ),
        (
            concat!(
                "---\n",
                "enum Trend { up }\n",
                "params { trend: Trend }\n",
                "---\n",
                "@match params.trend {\n",
                "  _ => { @p [fallback] }\n",
                "  .up => { @p [unreachable] }\n",
                "}\n",
            ),
            &trend_up,
            DiagnosticCode::UnreachableMatchPattern,
        ),
        (
            concat!(
                "---\n",
                "params { name: option<string> }\n",
                "let label = match params.name {\n",
                "  none => \"none\"\n",
                "  value => value\n",
                "}\n",
                "let leaked = value\n",
                "---\n",
                "@p [@label]\n",
            ),
            &InputValues::new(),
            DiagnosticCode::UndefinedName,
        ),
        (
            concat!(
                "---\n",
                "params { count: int }\n",
                "---\n",
                "@match params.count {\n",
                "  _ => { @p [x] }\n",
                "}\n",
            ),
            &count,
            DiagnosticCode::InvalidMatchType,
        ),
        (
            concat!(
                "---\n",
                "enum Trend { up, down }\n",
                "params { trend: Trend, enabled: bool = false }\n",
                "---\n",
                "@if params.enabled {\n",
                "  @match params.trend {\n",
                "    .up => { @p [x] }\n",
                "  }\n",
                "}\n",
            ),
            &trend_up,
            DiagnosticCode::NonExhaustiveMatch,
        ),
    ];

    for (source, inputs, expected) in cases {
        assert_eq!(
            invalid_codes(source, inputs)?,
            [expected],
            "source: {source}"
        );
    }
    Ok(())
}
