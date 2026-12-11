use super::*;

fn invalid_codes(source: &str) -> Result<Vec<DiagnosticCode>, Box<dyn Error>> {
    let sentinel = b"callable failure must not write".to_vec();
    let failure = match Compiler::new().build(source, Cursor::new(sentinel.clone())) {
        Err(BuildError::InvalidSource(failure)) => failure,
        Err(BuildError::Emit(error)) => return Err(Box::new(error)),
        Ok(_) => return Err(io::Error::other("invalid callable source compiled").into()),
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
fn functions_and_components_expand_with_typed_defaults_and_lexical_loop_scope()
-> Result<(), Box<dyn Error>> {
    let source = concat!(
        "---\n",
        "enum Status { draft, approved }\n",
        "fn double(value: int) -> int = value * 2\n",
        "fn quadruple(value: int) -> int = double(value) + double(value)\n",
        "fn repeat(value: int, other: int = value) -> int = value + other\n",
        "fn default_status(ok: bool) -> Status = if ok { .approved } else { .draft }\n",
        "fn status_label(status: Status = .draft) -> string = match status {\n",
        "  .draft => \"DRAFT\"\n",
        "  .approved => \"OK\"\n",
        "}\n",
        "component badge(label: string) -> inline [**@label**]\n",
        "component line(label: string, amount: int = 3) -> blocks {\n",
        "  @p [@badge(label: label) = @quadruple(amount) / @repeat(amount)]\n",
        "}\n",
        "component rows(items: list<{ label: string, amount: int }>) -> blocks {\n",
        "  @for item in items {\n",
        "    @line(item.label, amount: item.amount)\n",
        "  }\n",
        "}\n",
        "---\n",
        "@document {\n",
        "  @rows([{ label: \"A\", amount: 2 }, { label: \"B\", amount: 4 }])\n",
        "  @line(\"C\")\n",
        "  @p [@status_label(.approved) / @status_label(default_status(false))]\n",
        "}\n",
    );

    let first = CompiledDocx::compile(source)?;
    let repeated = CompiledDocx::compile(source)?;
    assert_eq!(first.bytes(), repeated.bytes());
    assert!(first.main_document_xml.contains(">A<"));
    assert!(first.main_document_xml.contains(" = 8 / 4"));
    assert!(first.main_document_xml.contains(">B<"));
    assert!(first.main_document_xml.contains(" = 16 / 8"));
    assert!(first.main_document_xml.contains(">C<"));
    assert!(first.main_document_xml.contains(" = 12 / 6"));
    assert!(first.main_document_xml.contains(">OK / DRAFT<"));
    assert_eq!(first.main_document_xml.matches("<w:b/>").count(), 3);
    Ok(())
}

#[test]
fn top_level_bindings_call_declared_functions_inside_comprehensions() -> Result<(), Box<dyn Error>>
{
    let source = concat!(
        "---\n",
        "fn double(value: int) -> int = value * 2\n",
        "let doubled = [double(value) for value in 1..=3]\n",
        "---\n",
        "@document {\n",
        "  @for value in doubled { @p [@value] }\n",
        "}\n",
    );

    let first = CompiledDocx::compile(source)?;
    let repeated = CompiledDocx::compile(source)?;
    assert_eq!(first.bytes(), repeated.bytes());
    for expected in [">2<", ">4<", ">6<"] {
        assert!(
            first.main_document_xml.contains(expected),
            "missing {expected}"
        );
    }
    Ok(())
}

#[test]
fn callable_declarations_and_calls_fail_statically_with_stable_codes() -> Result<(), Box<dyn Error>>
{
    let cases = [
        (
            concat!(
                "---\n",
                "fn bad(value: int) -> string = value * 2\n",
                "---\n",
                "@document { @p [unused] }\n",
            ),
            vec![DiagnosticCode::CallableReturnTypeMismatch],
        ),
        (
            concat!(
                "---\n",
                "component line(label: string) -> blocks { @p [@label] }\n",
                "---\n",
                "@document {\n",
                "  @line(3)\n",
                "}\n",
            ),
            vec![DiagnosticCode::CallableArgumentTypeMismatch],
        ),
        (
            concat!(
                "---\n",
                "component badge(label: string) -> inline [@label]\n",
                "---\n",
                "@document {\n",
                "  @badge(\"wrong context\")\n",
                "}\n",
            ),
            vec![DiagnosticCode::CallableKindMismatch],
        ),
        (
            concat!(
                "---\n",
                "component loop() -> blocks {\n",
                "  @loop()\n",
                "}\n",
                "---\n",
                "@document { @p [unused] }\n",
            ),
            vec![DiagnosticCode::RecursiveCallable],
        ),
        (
            concat!(
                "---\n",
                "fn invalid(first: int = second, second: int = 2) -> int = first\n",
                "---\n",
                "@document { @p [unused] }\n",
            ),
            vec![DiagnosticCode::UndefinedName],
        ),
        (
            "@document { @p [@missing(1)] }\n",
            vec![DiagnosticCode::UnknownCallable],
        ),
        (
            concat!(
                "---\n",
                "fn identity(value: int) -> int = value\n",
                "let invalid = identity(\"wrong\")\n",
                "---\n",
                "@document { @p [unused] }\n",
            ),
            vec![DiagnosticCode::CallableArgumentTypeMismatch],
        ),
        (
            concat!(
                "---\n",
                "fn cycle(value: int) -> int = cycle(value)\n",
                "let invalid = cycle(1)\n",
                "---\n",
                "@document { @p [unused] }\n",
            ),
            vec![DiagnosticCode::RecursiveCallable],
        ),
    ];
    for (source, expected) in cases {
        assert_eq!(invalid_codes(source)?, expected, "source: {source}");
    }
    Ok(())
}

#[test]
fn callable_argument_binding_rejects_missing_duplicate_and_unknown_names()
-> Result<(), Box<dyn Error>> {
    let declaration = concat!(
        "---\n",
        "component line(label: string, amount: int = 1) -> blocks {\n",
        "  @p [@label @amount]\n",
        "}\n",
        "---\n",
    );
    let missing = format!("{declaration}@document {{\n  @line()\n}}\n");
    assert_eq!(
        invalid_codes(&missing)?,
        vec![DiagnosticCode::MissingCallableArgument]
    );

    let duplicate =
        format!("{declaration}@document {{\n  @line(\"first\", label: \"second\")\n}}\n");
    assert_eq!(
        invalid_codes(&duplicate)?,
        vec![DiagnosticCode::DuplicateCallableArgument]
    );

    let unknown = format!("{declaration}@document {{\n  @line(label: \"ok\", extra: 3)\n}}\n");
    assert_eq!(
        invalid_codes(&unknown)?,
        vec![DiagnosticCode::UnknownCallableArgument]
    );
    Ok(())
}

#[test]
fn empty_collection_literals_remain_compatible_with_declared_callable_types()
-> Result<(), Box<dyn Error>> {
    let source = concat!(
        "---\n",
        "fn empty() -> list<int> = []\n",
        "component rows(items: list<int>) -> blocks {\n",
        "  @for item in items { @p [@item] }\n",
        "}\n",
        "---\n",
        "@document {\n",
        "  @rows([])\n",
        "  @rows(empty())\n",
        "  @p [after]\n",
        "}\n",
    );

    let document = CompiledDocx::compile(source)?;
    assert!(document.main_document_xml.contains(">after<"));
    assert_eq!(document.main_document_xml.matches("<w:p>").count(), 1);
    Ok(())
}

#[test]
fn block_and_inline_components_expand_in_every_existing_block_story() -> Result<(), Box<dyn Error>>
{
    let source = concat!(
        "---\n",
        "component badge(label: string) -> inline [**@label**]\n",
        "component line(label: string) -> blocks { @p [@badge(label)] }\n",
        "---\n",
        "@section {\n",
        "  @header {\n",
        "    @line(\"Header\")\n",
        "  }\n",
        "  @footer {\n",
        "    @line(\"Footer\")\n",
        "  }\n",
        "  @line(\"Body\")\n",
        "  @p [@comment(author: \"A\") [Anchor] {\n",
        "    @line(\"Comment\")\n",
        "  }]\n",
        "  @p [Note @footnote {\n",
        "    @line(\"Footnote\")\n",
        "  }]\n",
        "  @textbox(width: 100pt, height: 50pt) {\n",
        "    @line(\"Textbox\")\n",
        "  }\n",
        "  @sdt.rich_text {\n",
        "    @line(\"Control\")\n",
        "  }\n",
        "}\n",
    );

    let document = CompiledDocx::compile(source)?;
    for expected in ["Textbox", "Control"] {
        assert!(
            document
                .main_document_xml
                .contains(&format!(">{expected}<"))
        );
    }
    assert!(zip_entry_text(document.bytes(), "word/header1.xml")?.contains(">Header<"));
    assert!(zip_entry_text(document.bytes(), "word/footer1.xml")?.contains(">Footer<"));
    assert!(zip_entry_text(document.bytes(), "word/comments.xml")?.contains(">Comment<"));
    assert!(zip_entry_text(document.bytes(), "word/footnotes.xml")?.contains(">Footnote<"));
    let mut package = WordprocessingDocument::new(Cursor::new(document.bytes()))?;
    let validation_errors = package.validate()?;
    assert!(
        validation_errors.is_empty(),
        "OOXML validation errors: {validation_errors:#?}"
    );
    Ok(())
}

#[test]
fn callable_graph_rejects_mutual_recursion_and_runtime_depth_exhaustion()
-> Result<(), Box<dyn Error>> {
    let recursive = concat!(
        "---\n",
        "fn first() -> int = second()\n",
        "fn second() -> int = first()\n",
        "---\n",
        "@document { @p [unused] }\n",
    );
    assert_eq!(
        invalid_codes(recursive)?,
        vec![DiagnosticCode::RecursiveCallable]
    );

    let mut deep = String::from("---\n");
    for depth in 0..=128 {
        if depth == 128 {
            writeln!(deep, "fn f{depth}() -> int = 1")?;
        } else {
            writeln!(deep, "fn f{depth}() -> int = f{}()", depth + 1)?;
        }
    }
    deep.push_str("---\n@document { @p [@f0()] }\n");
    assert_eq!(
        invalid_codes(&deep)?,
        vec![DiagnosticCode::CallableBudgetExceeded]
    );
    Ok(())
}
