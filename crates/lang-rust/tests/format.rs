//! Formatter tests: each one exercises a shared mechanism of core-format with Rust's data.

/// Formats with every check of the shared helper (round trip, meaning, idempotency).
#[track_caller]
fn fmt(input: &str) -> String {
    provider_api::format_testing::assert_formats(lang_rust::provider(), "a.rs", input)
}

/// shared: shapes::clause_lines, and seq::plain adding no blank after the clause's line break
#[test]
fn a_where_clause_takes_a_line_per_bound_and_the_brace_its_own_line() {
    assert_eq!(
        fmt("fn f<T>(x: T) -> T where T: Clone, T: Copy { x }\n"),
        "fn f<T>(x: T) -> T\nwhere\n    T: Clone,\n    T: Copy,\n{\n    x\n}\n"
    );
}

/// shared: assignment layout `below`
#[test]
fn a_value_that_does_not_fit_after_the_operator_moves_below_it() {
    assert_eq!(
        fmt(
            "fn f() { let a_rather_long_variable_name_for_a_value_xxxxxxx = a_function_name_with_a_long_name(first_argument_x, second_argument_y); }\n"
        ),
        "fn f() {\n    let a_rather_long_variable_name_for_a_value_xxxxxxx =\n        a_function_name_with_a_long_name(first_argument_x, second_argument_y);\n}\n"
    );
}

/// shared: shapes::braced_arrow
#[test]
fn an_arm_body_that_does_not_fit_goes_into_a_block() {
    let wide = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    assert_eq!(
        fmt(&format!(
            "fn f() {{ match x {{ Some(v) => v, None => {wide} + {wide} }} }}\n"
        )),
        format!(
            "fn f() {{\n    match x {{\n        Some(v) => v,\n        None => {{\n            {wide}\n                + {wide}\n        }}\n    }}\n}}\n"
        )
    );
}

/// shared: shapes::bracket_list (hugged last argument, no separator after `..`)
#[test]
fn a_list_hugs_its_last_closure_and_ends_a_pattern_at_the_dots() {
    assert_eq!(
        fmt(
            "fn f() { foo(arg_one, arg_two, |x| { do_something_long(x); do_other(x); }); let S { aaaaaaaaaaaaaaaaaaaa, bbbbbbbbbbbbbbbbbbbbbbbbb, cccccccccccccccccccccc, ddddddddddddddddddd, .. } = s; }\n"
        ),
        "fn f() {\n    foo(arg_one, arg_two, |x| {\n        do_something_long(x);\n        do_other(x);\n    });\n    let S {\n        aaaaaaaaaaaaaaaaaaaa,\n        bbbbbbbbbbbbbbbbbbbbbbbbb,\n        cccccccccccccccccccccc,\n        ddddddddddddddddddd,\n        ..\n    } = s;\n}\n"
    );
}

/// shared: call_chain_fitted, a last link with a block of its own hugs the links before it
#[test]
fn a_chain_ending_in_a_closure_block_stays_on_the_head_line() {
    assert_eq!(
        fmt(
            "fn f() { circles.iter().any(|other| { (other.center.x - circle.center.x).hypot(other.center.y - circle.center.y) < diameter * 0.45 }); }\n"
        ),
        "fn f() {\n    circles.iter().any(|other| {\n        (other.center.x - circle.center.x).hypot(other.center.y - circle.center.y) < diameter * 0.45\n    });\n}\n"
    );
}

/// A closure body that moves into a block is a statement: a short head keeps its first link.
#[test]
fn a_short_head_keeps_its_first_link_in_a_closure_block() {
    assert_eq!(
        fmt(
            "fn f() { let count = |s: &Session| s.doc.para(StoryRef::Body, &wordcraft_doc::Path::top(0)).unwrap().objects.len(); }\n"
        ),
        "fn f() {\n    let count = |s: &Session| {\n        s.doc\n            .para(StoryRef::Body, &wordcraft_doc::Path::top(0))\n            .unwrap()\n            .objects\n            .len()\n    };\n}\n"
    );
}

/// The `;` after `return` is not added in a block that is a match arm's body.
#[test]
fn a_return_at_the_end_of_an_arm_block_takes_no_semicolon() {
    assert_eq!(
        fmt("fn f() { match x { A => { return 1 } B => 2 } }\n"),
        "fn f() {\n    match x {\n        A => return 1,\n        B => 2,\n    }\n}\n"
    );
}

/// shared: shapes::terminator_when_broken
#[test]
fn a_return_ending_a_broken_block_gets_a_semicolon() {
    assert_eq!(
        fmt("fn f() { if a { b(); return 1 } if c { return 2 } }\n"),
        "fn f() {\n    if a {\n        b();\n        return 1;\n    }\n    if c {\n        return 2;\n    }\n}\n"
    );
}
/// shared: or_pat with the comment of its bar
#[test]
fn a_comment_after_the_bar_of_an_or_pattern_stays_there() {
    assert_eq!(
        fmt(
            "fn a() {\n    match t {\n        \"x\" | // c1\n        \"y\" => 1,\n        \"z\" => 2,\n    }\n}\n"
        ),
        "fn a() {\n    match t {\n        \"x\" | // c1\n        \"y\" => 1,\n        \"z\" => 2,\n    }\n}\n"
    );
}

/// shared: member-chain-fitted (`?` counts twice)
#[test]
fn a_chain_wider_than_its_width_puts_its_last_link_below_the_head() {
    assert_eq!(
        fmt(
            "fn a() {\n    self.inner.write_all(&(24 + self.data_bytes).to_le_bytes(xxxxxxxxxxxxx))?;\n    self.inner.write_all(&(24 + self.data_bytes).to_le_bytes(xxxxxxxxx))?;\n}\n"
        ),
        "fn a() {\n    self.inner\n        .write_all(&(24 + self.data_bytes).to_le_bytes(xxxxxxxxxxxxx))?;\n    self.inner\n        .write_all(&(24 + self.data_bytes).to_le_bytes(xxxxxxxxx))?;\n}\n"
    );
}

/// shared: member-chain-fitted (overflow of the last link)
#[test]
fn a_last_link_of_many_lines_stays_on_the_head_line() {
    assert_eq!(
        fmt(
            "fn a() {\n    if x {\n        if y {\n            if y {\n                self.renderer.draw_string(point, fg, bg, message_text.chars(), &size_info, glyph_cache);\n                self.scenes[i].render(graphics, &self.mouse, &self.held_keys, &self.controller);\n            }\n        }\n    }\n}\n"
        ),
        "fn a() {\n    if x {\n        if y {\n            if y {\n                self.renderer.draw_string(\n                    point,\n                    fg,\n                    bg,\n                    message_text.chars(),\n                    &size_info,\n                    glyph_cache,\n                );\n                self.scenes[i].render(graphics, &self.mouse, &self.held_keys, &self.controller);\n            }\n        }\n    }\n}\n"
    );
}

/// shared: member-chain-fitted (head width of the last link)
#[test]
fn a_hugged_closure_that_starts_too_wide_moves_the_links_below_the_head() {
    assert_eq!(
        fmt(
            "fn a() {\n    if x {\n        if y {\n            self.swarm.dial(addr.clone()).map_err(|e| CommandError::DialFailed {\n                addr: addr.to_string(),\n                reason: e.to_string(),\n            })?;\n        }\n    }\n}\n"
        ),
        "fn a() {\n    if x {\n        if y {\n            self.swarm\n                .dial(addr.clone())\n                .map_err(|e| CommandError::DialFailed {\n                    addr: addr.to_string(),\n                    reason: e.to_string(),\n                })?;\n        }\n    }\n}\n"
    );
}

/// shared: bracket_list hugging a closure at the end of a call keeps the braces of its body
#[test]
fn a_hugged_chain_closure_keeps_its_braces_so_the_second_format_agrees() {
    let src = "fn next() {\n    if a {\n        self.queue.extend(neighbors.iter().map(|(neighbor, edge)| {\n            (Some((current.clone(), edge.clone())), neighbor.clone())\n        }));\n    }\n}\n";
    assert_eq!(fmt(src), src);
}

/// shared: bracket_list hugging
#[test]
fn a_multi_line_string_is_no_hugged_argument_of_a_call() {
    assert_eq!(
        fmt("fn a() {\n    conn.execute(\"SELECT a\n         GROUP BY e.id\")?;\n}\n"),
        "fn a() {\n    conn.execute(\n        \"SELECT a\n         GROUP BY e.id\",\n    )?;\n}\n"
    );
}

/// shared: assignment layout for `let` in a condition
#[test]
fn a_let_condition_uses_the_assignment_layout() {
    assert_eq!(
        fmt(
            "fn a() {\n    if let (Some(item_num), Some(filter_num)) = (item_value.as_f64(), gte.as_f64(), aaaaaaaaaaaaaaaaaaaaaa) {\n        1\n    }\n    while let Some(x) = self.some_long_function_name(argument_number_one, argument_number_two_long) {\n        2\n    }\n}\n"
        ),
        "fn a() {\n    if let (Some(item_num), Some(filter_num)) =\n        (item_value.as_f64(), gte.as_f64(), aaaaaaaaaaaaaaaaaaaaaa)\n    {\n        1\n    }\n    while let Some(x) = self.some_long_function_name(argument_number_one, argument_number_two_long)\n    {\n        2\n    }\n}\n"
    );
}

/// shared: bracket_list comment_pads
#[test]
fn comments_after_the_items_of_a_list_line_up() {
    assert_eq!(
        fmt(
            "enum E {\n    Enviada, //solo lo puede modificar el vendedor\n    Recibida, //solo lo puede modificar el comprador\n    X,\n    Pendientexxxxx, // c\n\n    Y, // c\n    Zzzzzz, // d\n}\nstruct S {\n    width: usize, // w\n    height: usize, // h\n}\n"
        ),
        "enum E {\n    Enviada,  //solo lo puede modificar el vendedor\n    Recibida, //solo lo puede modificar el comprador\n    X,\n    Pendientexxxxx, // c\n\n    Y,      // c\n    Zzzzzz, // d\n}\nstruct S {\n    width: usize,  // w\n    height: usize, // h\n}\n"
    );
}

/// shared: bracket_list nested width (lang fact: rustfmt keeps `json!({..})` as written)
#[test]
fn an_object_macro_as_the_only_argument_has_no_width_of_its_own() {
    assert_eq!(
        fmt(
            "fn a() {\n    if x {\n        if y {\n            if y {\n                fields.push(json!({\"field\": name, \"status\": \"missing or schema differs\"}));\n            }\n        }\n    }\n}\n"
        ),
        "fn a() {\n    if x {\n        if y {\n            if y {\n                fields.push(json!({\"field\": name, \"status\": \"missing or schema differs\"}));\n            }\n        }\n    }\n}\n"
    );
}

/// shared: if_expr
#[test]
fn an_empty_if_block_with_a_comment_keeps_it() {
    assert_eq!(
        fmt("fn a() {\n    if x {\n        // c\n    } else {\n        1\n    }\n}\n"),
        "fn a() {\n    if x {\n        // c\n    } else {\n        1\n    }\n}\n"
    );
}

/// shared: seq comments of a statement (`unfitting` keeps leading comments)
#[test]
fn a_comment_in_front_of_an_expression_statement_stays_in_front() {
    assert_eq!(
        fmt("fn a() {\n    // c\n    unsafe { Error::construct(error, vtable, backtrace) }\n}\n"),
        "fn a() {\n    // c\n    unsafe { Error::construct(error, vtable, backtrace) }\n}\n"
    );
}

/// shared: braced_arrow (kinds that always keep the block)
#[test]
fn a_loop_in_a_closure_block_keeps_its_braces() {
    assert_eq!(
        fmt(
            "fn a() {\n    let h = f(\"w\", move || {\n        loop {\n            x();\n            y();\n        }\n    });\n    let g = move || {\n        loop {\n            x();\n        }\n    };\n}\n"
        ),
        "fn a() {\n    let h = f(\"w\", move || loop {\n        x();\n        y();\n    });\n    let g = move || loop {\n        x();\n    };\n}\n"
    );
}

/// shared: call args nesting and comments
#[test]
fn a_comment_in_front_of_a_call_with_nested_calls_is_kept() {
    assert_eq!(
        fmt(
            "fn a() {\n    if let Some(run_id) = run_id {\n        // dismiss\n        notify(\n            Notification::new(\n                format!(\n                    \"\\\"{job_name}\\\" was due.\"\n                ),\n            )\n        )\n    }\n}\n"
        ),
        "fn a() {\n    if let Some(run_id) = run_id {\n        // dismiss\n        notify(Notification::new(format!(\"\\\"{job_name}\\\" was due.\")))\n    }\n}\n"
    );
}

/// shared: bracket_list special layout of format macros
#[test]
fn a_format_macro_puts_the_values_after_its_string_on_lines_of_their_own() {
    assert_eq!(
        fmt(
            "fn a() {\n    // Print\n    println!(\n        \"{:<35} {:>12} {:>12} {:>10} {:>8}\",\n        \"Metric\", \"A\", \"B\", \"Delta\", \"Change\"\n    );\n}\n"
        ),
        "fn a() {\n    // Print\n    println!(\n        \"{:<35} {:>12} {:>12} {:>10} {:>8}\",\n        \"Metric\", \"A\", \"B\", \"Delta\", \"Change\"\n    );\n}\n"
    );
}

/// shared: closer_break of the `else` of a let
#[test]
fn a_let_else_goes_below_a_head_that_does_not_end_in_a_closer() {
    assert_eq!(
        fmt(
            "fn a() {\n    let Some(dir) = after.split_whitespace().next().and_then(|path| path.strip_suffix(\"/Cargo.toml\")) else {\n        return;\n    };\n    let Some(x) = y else { return };\n}\n"
        ),
        "fn a() {\n    let Some(dir) = after\n        .split_whitespace()\n        .next()\n        .and_then(|path| path.strip_suffix(\"/Cargo.toml\"))\n    else {\n        return;\n    };\n    let Some(x) = y else { return };\n}\n"
    );
}

/// shared: one_statement_or_block width of the if
#[test]
fn a_single_line_if_else_fits_its_own_width() {
    assert_eq!(
        fmt("fn b(e: bool) -> i32 {\n    if e { 1 } else { 2 }\n}\n"),
        "fn b(e: bool) -> i32 {\n    if e {\n        1\n    } else {\n        2\n    }\n}\n"
    );
}

/// shared: bracket_list nested width
#[test]
fn a_sole_nested_call_in_a_list_has_the_width_of_a_call() {
    assert_eq!(
        fmt(
            "fn a() {\n    let t = S { tool_descriptors: vec![ToolDescriptor::pinned(\"t\", \"noop\", \"\", serde_json::json!({}))] };\n    let u = foo(ToolDescriptor::pinned(\"t\", \"noop\", \"\", serde_json::json!({})));\n    let u = [ToolDescriptor::pinned(\"t\", \"noop\", \"\", serde_json::json!({}))];\n}\n"
        ),
        "fn a() {\n    let t = S {\n        tool_descriptors: vec![ToolDescriptor::pinned(\n            \"t\",\n            \"noop\",\n            \"\",\n            serde_json::json!({}),\n        )],\n    };\n    let u = foo(ToolDescriptor::pinned(\n        \"t\",\n        \"noop\",\n        \"\",\n        serde_json::json!({}),\n    ));\n    let u = [ToolDescriptor::pinned(\n        \"t\",\n        \"noop\",\n        \"\",\n        serde_json::json!({}),\n    )];\n}\n"
    );
}

/// shared: if_expr empty blocks
#[test]
fn an_empty_if_block_stays_on_the_line_of_its_head() {
    assert_eq!(
        fmt(
            "fn a() {\n    if self.is_fixed() {} else if self.end == 1 {\n        x();\n    }\n    if a {} else {}\n    if a {}\n    if a { b(); } else {}\n}\n"
        ),
        "fn a() {\n    if self.is_fixed() {\n    } else if self.end == 1 {\n        x();\n    }\n    if a {\n    } else {\n    }\n    if a {}\n    if a {\n        b();\n    } else {\n    }\n}\n"
    );
}

/// shared: or_pat and the arm head laid out alone (braced_arrow head_alone)
#[test]
fn an_or_pattern_goes_one_alternative_per_line_and_the_body_follows_the_last() {
    assert_eq!(
        fmt(
            "fn a() {\n    match x {\n        HirOp::LlamaDecoderBlock { .. } | HirOp::SwiGLU | HirOp::Attention { .. } | HirOp::GatedDeltaNet { .. } | HirOp::Qwen35MtpHead { .. } => block_labels.push(label),\n        HirOp::LlamaDecoderBlock { .. } | HirOp::SwiGLU | HirOp::Attention { .. } | HirOp::GatedDeltaNet { .. } | HirOp::Qwen35MtpHead { .. } => a(label),\n        HirOp::LlamaDecoderBlock { .. } | HirOp::SwiGLU | HirOp::Attention { .. } | HirOp::GatedDeltaNet { .. } | HirOp::Qwen35MtpHead { .. } => 1,\n        HirOp::SwiGLU => block_labels.push(label),\n    }\n}\n"
        ),
        "fn a() {\n    match x {\n        HirOp::LlamaDecoderBlock { .. }\n        | HirOp::SwiGLU\n        | HirOp::Attention { .. }\n        | HirOp::GatedDeltaNet { .. }\n        | HirOp::Qwen35MtpHead { .. } => block_labels.push(label),\n        HirOp::LlamaDecoderBlock { .. }\n        | HirOp::SwiGLU\n        | HirOp::Attention { .. }\n        | HirOp::GatedDeltaNet { .. }\n        | HirOp::Qwen35MtpHead { .. } => a(label),\n        HirOp::LlamaDecoderBlock { .. }\n        | HirOp::SwiGLU\n        | HirOp::Attention { .. }\n        | HirOp::GatedDeltaNet { .. }\n        | HirOp::Qwen35MtpHead { .. } => 1,\n        HirOp::SwiGLU => block_labels.push(label),\n    }\n}\n"
    );
}

/// shared: bracket_list special layout of format macros
#[test]
fn a_format_macro_with_a_long_string_breaks_one_argument_per_line() {
    assert_eq!(
        fmt(
            "fn a() {\n    if x {\n        // PropagateVersion is meaningless if there is no version\n        assert!(\n            !cmd.is_propagate_version_set(),\n            \"Command {}: No version information via Command::version or Command::long_version to propagate\",\n            cmd.get_name(),\n        );\n    }\n}\n"
        ),
        "fn a() {\n    if x {\n        // PropagateVersion is meaningless if there is no version\n        assert!(\n            !cmd.is_propagate_version_set(),\n            \"Command {}: No version information via Command::version or Command::long_version to propagate\",\n            cmd.get_name(),\n        );\n    }\n}\n"
    );
}

/// shared: braced_arrow, a comment after the `,` of an arm does not count in the arm's width (the file was refused)
#[test]
fn a_comment_after_an_arm_does_not_push_it_into_braces() {
    let src = "fn kind() {\n    match x {\n        aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa::bbbbbbbbbbbbbbbbbbbbbbbbbbbbbb::C => D, // Good enough?\n        E => F,\n    }\n}\n";
    assert_eq!(fmt(src), src);
}

/// shared: braced_arrow, an arm body that ends in `?` keeps its closure hugged on the arrow's line
#[test]
fn an_arm_body_with_a_question_mark_hugs_its_closure() {
    let src = "fn f() {\n    match e {\n        Cargo => canonicalize_crate_name(raw).map_err(|error| {\n            invalid_ecosystem_name(raw.to_owned(), ecosystem, error.to_string())\n        })?,\n    }\n}\n";
    assert_eq!(fmt(src), src);
}

/// shared: bracket_list_hugging, the one chain argument of a call hugs when its last call ends in a braced macro; a call as the one argument breaks only its own list when its head is wider than the cap
#[test]
fn a_one_link_chain_and_a_wide_nested_call_hug() {
    let chain = "fn f() {\n    a.respond_with(ResponseTemplate::new(200).set_body_json(json!({\n        \"requirements_toml\": {\n            \"allowed_approval_policies\": [\"never\"],\n            \"allowed_sandbox_modes\": [\"read-only\"],\n        },\n    })));\n}\n";
    assert_eq!(fmt(chain), chain);
    let nested = "fn f() {\n    Ok(JobPartialRequestAction::Respond(\n        EcdsaPartialSigningResponse {\n            request_id: partial_request.id,\n            partial_signature_s: partial_signature_s,\n        },\n    ))\n}\n";
    assert_eq!(fmt(nested), nested);
}

/// shared: bracket_list_hugging, a closure behind another closure argument does not hug
#[test]
fn a_closure_after_a_closure_does_not_hug() {
    let src = "fn f() {\n    let tolerance = first_edge.as_ref().map_or_else(\n        || BRepTool::edge_tolerance(&second_edge),\n        |first_edge| {\n            Ok(BRepTool::edge_tolerance(first_edge)?.max(BRepTool::edge_tolerance(&second_edge)?))\n        },\n    )?;\n}\n";
    assert_eq!(fmt(src), src);
}

/// shared: fill alternatives (`+`), bounds that do not fit the line break before each `+`
#[test]
fn bounds_that_do_not_fit_break_before_each_plus() {
    let src = "fn f<'a, T, I>()\nwhere\n    T: 'a,\n    I: DoubleEndedIterator<Item = &'a T>\n        + ExactSizeIterator<Item = &'a T>\n        + Clone\n        + TrivialDrop\n        + 'a,\n{\n}\n";
    assert_eq!(fmt(src), src);
}

/// shared: signature bounds_below, supertraits that do not fit the head's line stand below it and the brace starts a line
#[test]
fn supertraits_that_do_not_fit_stand_below_the_head() {
    let src = "trait IterMutTrait<'a, T: 'a>:\n    DoubleEndedIterator<Item = &'a mut T> + ExactSizeIterator<Item = &'a mut T>\n{\n}\n\n/// doc\npub trait Short: Default {\n    fn add(&mut self);\n}\n";
    assert_eq!(fmt(src), src);
}

/// shared: bracket_list rest_inline, fields of 18 columns stay on one line before `..`
#[test]
fn a_half_open_range_pattern_keeps_a_blank_before_the_arrow() {
    let out = fmt("fn f(x: u8) { match x { 0 => a(), 1.. => b(), } }\n");
    assert!(out.contains("1.. => b()"), "{out}");
    assert_eq!(fmt(&out), out);
}

#[test]
fn eighteen_columns_of_fields_stay_before_the_dots() {
    let src = "fn f() {\n    match edit {\n        SwatchEdit::Add {\n            group, name, color, ..\n        } => new_swatch(app, group, name, &color),\n    }\n}\n";
    assert_eq!(fmt(src), src);
}

/// shared: bracket_list hug, decided by the width the printer measures: the head of the hugged call
/// is wider than the line at this depth, whatever column the source has it on (a second format
/// must not hug where the first did not)
#[test]
fn a_hug_is_decided_by_the_printed_column() {
    fmt(r#"fn f() {
    if x {
        if x {
            if x {
                if x {
                    if x {
                        if x {
                            if x {
                                parse(
                                    Cow::Borrowed(key.as_str()),
                                    Some(
                                        decl.init.as_deref().map(Cow::Borrowed).unwrap_or_else(|| {
                                            Cow::Owned(*Expr::undefined(DUMMY_SP))
                                        }),
                                    ),
                                    span,
                                )
                                .await?
                            }
                        }
                    }
                }
            }
        }
    }
}
"#);
}

/// shared: bracket_list hug, a closure body of one struct literal has no braces to keep, so the
/// call does not hug it, with braces in the source or without
#[test]
fn a_closure_with_a_struct_body_does_not_make_its_call_hug() {
    fmt(r#"fn f() {
    if x {
        if y {
            old_edges.extend(task.iter_outdated_cell_dependencies().map(|cell| {
                OutdatedEdge::CellDependency {
                    dependent: task_id,
                    cell,
                }
            }));
        }
    }
}
"#);
    fmt(r#"fn f() {
    if x {
        if y {
            old_edges.extend(
                task.iter_outdated_cell_dependencies_keyed()
                    .map(|(cell, key)| OutdatedEdge::KeyedCellDependency {
                        dependent: task_id,
                        cell,
                        key,
                    }),
            );
        }
    }
}
"#);
}

/// shared: bracket_list hug layout of a list with one item and `single`: the tuple keeps its comma
#[test]
fn a_one_element_tuple_hugging_a_block_keeps_its_comma() {
    let out = fmt(
        "fn f() {\n    let t = (\n        {\n            foo();\n            bar();\n        },\n    );\n}\n",
    );
    assert!(out.contains("},);"), "{out}");
}

/// shared: member chain, a dot written after a token that ends in a dot keeps its blank
#[test]
fn a_method_call_on_an_open_range_keeps_the_blank_after_the_dots() {
    assert_eq!(
        fmt("fn foo() {\n    || 1.. .method();\n    || .. .field;\n    || .. .m();\n}\n"),
        "fn foo() {\n    || 1.. .method();\n    || .. .field;\n    || .. .m();\n}\n"
    );
}

/// An attribute on the right operand of a binary expression stays with its operand.
#[test]
fn an_attribute_on_a_right_operand_keeps_the_operand() {
    let out = fmt("fn f() {\n    (#[a] lhs? + #[b] rhs.await)\n}\n");
    assert!(out.contains("rhs.await"), "{out}");
}

/// Nested open ranges keep a blank between their dots.
#[test]
fn nested_open_ranges_keep_a_blank_between_the_dots() {
    assert_eq!(
        fmt("fn f() {\n    g(.. .. ..);\n}\n"),
        "fn f() {\n    g(.. .. ..);\n}\n"
    );
}

#[test]
fn a_broken_array_repeat_takes_no_trailing_comma() {
    let out = fmt(
        "fn f() {\n    let mut data_with_a_long_name = [0xffffffff; { 2 * SOME_VERY_LONG_CONSTANT_NAME + OTHER_LONG_CONSTANT }];\n}\n",
    );
    assert!(!out.contains(",\n"), "{out}");
}

#[test]
fn sorting_modules_keeps_docs_with_their_module_and_leaves_macro_use_runs() {
    assert_eq!(
        fmt("/// b\npub mod b;\n/// a\nmod a;\n"),
        "/// a\nmod a;\n/// b\npub mod b;\n"
    );
    let kept = "mod b;\n#[macro_use]\nmod macros;\nmod a;\n";
    assert_eq!(fmt(kept), kept);
}
