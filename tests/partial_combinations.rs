//! Combination tests for partials: indentation propagation (LF/CRLF),
//! inline-partial scoping, `@partial-block` nesting, recursion data frames,
//! strict mode, safe-string helpers and dev-mode reload/unregister.
//!
//! Every test uses a minimal template and asserts the complete output or a
//! precise error, so regressions in stack/state restoration at partial
//! boundaries are pinned down by behaviour, not just coverage.

use std::io::Write;
use std::time::{Duration, SystemTime};

use handlebars::testing::TestHandlebars;
use handlebars::{Context, Handlebars, Helper, Output, RenderContext, RenderError};
use handlebars::{RenderErrorReason, no_escape};
use serde_json::json;
use tempfile::tempdir;

// ---------------------------------------------------------------------------
// Partial indentation propagation: LF
// ---------------------------------------------------------------------------

#[test]
fn partial_indent_propagates_multiline_lf() {
    let mut hbs = Handlebars::new();
    hbs.register("inner", "alpha\nbeta\n");
    hbs.register("outer", "start\n    {{> inner}}end\n");

    // The 4-space indent in front of `{{> inner}}` is inherited by every
    // line the partial emits; the trailing `end` is not indented.
    hbs.assert_render("outer", &json!({}), "start\n    alpha\n    beta\nend\n");
}

#[test]
fn partial_indent_with_hash_does_not_leak_scope() {
    let mut hbs = Handlebars::new();
    hbs.register("p", "{{a}}\n{{b}}\n");

    // Hash values apply inside the indented partial only; the outer scope
    // keeps its own `a`/`b` after the partial returns.
    hbs.assert_render_template(
        "  {{> p a=1 b=2}}{{a}}{{b}}",
        &json!({"a": "A", "b": "B"}),
        "  1\n  2\nAB",
    );
}

#[test]
fn partial_indent_restored_after_nested_partials() {
    let mut hbs = Handlebars::new();
    hbs.register("inner", "i1\ni2\n");
    hbs.register("mid", "m1\n  {{> inner}}m2\n");

    // inner inherits outer(4) + mid(2) = 6 spaces; after inner exits the
    // indent falls back to 4 for `m2`, and to none for `tail`.
    hbs.assert_render_template(
        "    {{> mid}}tail\n",
        &json!({}),
        "    m1\n      i1\n      i2\n    m2\ntail\n",
    );
}

// ---------------------------------------------------------------------------
// Partial indentation propagation: CRLF
// ---------------------------------------------------------------------------

#[test]
fn partial_indent_propagates_multiline_crlf() {
    // CRLF sequences are written explicitly so this test does not depend on
    // git checkout settings.
    let mut hbs = Handlebars::new();
    hbs.register("inner", "alpha\r\nbeta\r\n");
    hbs.register("outer", "start\r\n    {{> inner}}end\r\n");

    hbs.assert_render(
        "outer",
        &json!({}),
        "start\r\n    alpha\r\n    beta\r\nend\r\n",
    );
}

#[test]
fn inline_partial_indent_propagates_crlf() {
    let hbs = Handlebars::new();
    hbs.assert_render_template(
        "{{#*inline \"row\"}}x\r\ny\r\n{{/inline}}  {{> row}}",
        &json!({}),
        "  x\r\n  y\r\n",
    );
}

#[test]
fn crlf_fixture_file_preserves_bytes_and_indent() {
    // The fixture on disk must keep its CRLF bytes (enforced by
    // `.gitattributes`); verify that first so a normalizing checkout fails
    // loudly here instead of silently changing the render assertion.
    let raw = std::fs::read("tests/templates/partial_crlf.hbs").unwrap();
    assert!(
        raw.windows(2).any(|w| w == b"\r\n"),
        "CRLF fixture lost its \\r\\n bytes: {raw:?}"
    );

    let mut hbs = Handlebars::new();
    hbs.register_template_file("crlf_inner", "tests/templates/partial_crlf.hbs")
        .unwrap();
    hbs.assert_render_template(
        "    {{> crlf_inner}}",
        &json!({}),
        "    alpha\r\n    beta\r\n",
    );
}

// ---------------------------------------------------------------------------
// Inline partials: block-level shadowing and scope restoration
// ---------------------------------------------------------------------------

#[test]
fn inline_partial_shadows_global_inside_each_and_restores_after() {
    let mut hbs = Handlebars::new();
    hbs.register("item", "G");

    // Inside `{{#each}}` the inline partial shadows the global one; once the
    // block's scope is popped the global partial is visible again.
    hbs.assert_render_template(
        "{{#each list}}{{#*inline \"item\"}}L{{this}}{{/inline}}{{> item}};{{/each}}|{{> item}}",
        &json!({"list": ["a", "b"]}),
        "La;Lb;|G",
    );
}

#[test]
fn inline_partial_visible_inside_with_block_only() {
    let hbs = Handlebars::new();

    hbs.assert_render_template(
        "{{#with x}}{{#*inline \"p\"}}P{{/inline}}{{> p}}{{/with}}",
        &json!({"x": 1}),
        "P",
    );

    // After the `with` block exits, its inline partial is out of scope.
    hbs.assert_render_template_err(
        "{{#with x}}{{#*inline \"p\"}}P{{/inline}}{{/with}}|{{> p}}",
        &json!({"x": 1}),
        Some("Partial not found"),
    );
}

#[test]
fn inline_partial_in_partial_block_does_not_escape_include_scope() {
    let mut hbs = Handlebars::new();
    hbs.register("layout", "<{{> @partial-block}}>");

    // The inline partial is visible while the partial block renders...
    hbs.assert_render_template(
        "{{#> layout}}{{#*inline \"nav\"}}NAV{{/inline}}{{> nav}}{{/layout}}",
        &json!({}),
        "<NAV>",
    );

    // ...but must not leak past the partial include: the include's block
    // scope is popped when `{{#> layout}}` returns.
    hbs.assert_render_template_err(
        "{{#> layout}}{{#*inline \"nav\"}}NAV{{/inline}}{{/layout}}|{{> nav}}",
        &json!({}),
        Some("Partial not found"),
    );
}

// ---------------------------------------------------------------------------
// @partial-block: multi-level nesting
// ---------------------------------------------------------------------------

#[test]
fn partial_block_three_level_nesting() {
    let mut hbs = Handlebars::new();
    hbs.register("l1", "<1>{{> @partial-block}}</1>");
    hbs.register("l2", "<2>{{> @partial-block}}</2>");
    hbs.register("l3", "<3>{{> @partial-block}}</3>");

    hbs.assert_render_template(
        "{{#> l1}}a{{#> l2}}b{{#> l3}}c{{/l3}}d{{/l2}}e{{/l1}}",
        &json!({}),
        "<1>a<2>b<3>c</3>d</2>e</1>",
    );
}

#[test]
fn partial_block_passes_through_three_layers() {
    let mut hbs = Handlebars::new();
    hbs.register("w1", "<w1>{{> @partial-block}}</w1>");
    hbs.register("w2", "{{#> w1}}<w2>{{> @partial-block}}</w2>{{/w1}}");
    hbs.register("w3", "{{#> w2}}<w3>{{> @partial-block}}</w3>{{/w2}}");

    // The innermost block content travels down three partial-block frames
    // and lands at the innermost `{{> @partial-block}}` site.
    hbs.assert_render_template(
        "{{#> w3}}X{{/w3}}",
        &json!({}),
        "<w1><w2><w3>X</w3></w2></w1>",
    );
}

#[test]
fn inline_partial_defined_in_partial_block_body_is_used_by_layout() {
    let mut hbs = Handlebars::new();
    hbs.register("layout2", "[{{> @partial-block}}]");

    hbs.assert_render_template(
        "{{#> layout2}}{{#*inline \"nav\"}}NAV{{/inline}}{{> nav}}{{/layout2}}",
        &json!({}),
        "[NAV]",
    );
}

// ---------------------------------------------------------------------------
// Recursive partials: data frames and the recursion boundary
// ---------------------------------------------------------------------------

#[test]
fn recursive_partial_preserves_data_frames() {
    let mut hbs = Handlebars::new();
    // `node` and `kids` recurse mutually; each frame must see its own
    // `name`/`children`, and `{{@index}}` from the enclosing `each` must
    // cross the partial boundary into `node`.
    hbs.register(
        "node",
        "{{@index}}:{{name}}{{#if children}}[{{> kids}}]{{/if}}",
    );
    hbs.register("kids", "{{#each children}}{{> node}};{{/each}}");

    let data = json!({
        "name": "r",
        "children": [
            {"name": "a", "children": [{"name": "a0"}]},
            {"name": "b"}
        ]
    });

    hbs.assert_render("node", &data, ":r[0:a[0:a0;];1:b;]");
}

#[test]
fn recursive_partial_fixed_depth_chain_renders_fully() {
    let mut hbs = Handlebars::new();
    hbs.register("node", "{{name}}{{#if child}}>{{> via child}}{{/if}}");
    hbs.register("via", "{{> node}}");

    // A linear chain of fixed depth 64: deep enough to prove recursion is
    // genuinely supported, bounded so it can never overflow the stack.
    const DEPTH: usize = 64;
    let mut data = json!({"name": DEPTH - 1});
    for i in (0..DEPTH - 1).rev() {
        data = json!({"name": i, "child": data});
    }

    let expected = (0..DEPTH)
        .map(|i| i.to_string())
        .collect::<Vec<_>>()
        .join(">");
    hbs.assert_render("node", &data, &expected);
}

#[test]
fn self_recursion_fails_stably_instead_of_overflowing() {
    // Direct self-inclusion is the recursion limit in handlebars-rust: it
    // must produce a stable RenderError, not a stack overflow.
    let mut hbs = Handlebars::new();
    hbs.register("inf", "x{{> inf}}");
    let err = hbs.assert_render_err("inf", &json!({}), Some("Can not include current template"));
    assert!(matches!(err.reason(), RenderErrorReason::CannotIncludeSelf));

    // The block form of self-inclusion hits the same guard.
    let mut hbs = Handlebars::new();
    hbs.register("inf2", "{{#> inf2}}body{{/inf2}}");
    let err = hbs.assert_render_err("inf2", &json!({}), Some("Can not include current template"));
    assert!(matches!(err.reason(), RenderErrorReason::CannotIncludeSelf));
}

// ---------------------------------------------------------------------------
// Strict mode: missing fields across the partial boundary
// ---------------------------------------------------------------------------

#[test]
fn strict_mode_missing_field_inside_partial() {
    let mut hbs = Handlebars::new();
    hbs.set_strict_mode(true);
    hbs.register("card", "{{user.name}}");

    // Missing nested field inside a partial errors in strict mode...
    hbs.assert_render_template_err(
        "{{> card}}",
        &json!({"user": {}}),
        Some("strict mode"),
    );
    // ...including when the whole context path is absent.
    hbs.assert_render_template_err("{{> card}}", &json!({}), Some("strict mode"));
    // Present fields render normally.
    hbs.assert_render("card", &json!({"user": {"name": "n"}}), "n");
}

#[test]
fn strict_mode_partial_hash_satisfies_missing_field() {
    let mut hbs = Handlebars::new();
    hbs.set_strict_mode(true);
    hbs.register("greet", "hi {{name}}");

    // Hash parameters become the partial's own context, so strict mode is
    // satisfied even though the outer data has no `name`.
    hbs.assert_render_template("{{> greet name=\"x\"}}", &json!({}), "hi x");
    // Without the hash, the same partial fails.
    hbs.assert_render_template_err("{{> greet}}", &json!({}), Some("strict mode"));
}

// ---------------------------------------------------------------------------
// Helpers returning safe strings inside indented partials
// ---------------------------------------------------------------------------

fn raw_tag(
    h: &Helper<'_>,
    _: &Handlebars<'_>,
    _: &Context,
    _: &mut RenderContext<'_, '_>,
    out: &mut dyn Output,
) -> Result<(), RenderError> {
    let s = h.param(0).and_then(|p| p.value().as_str()).unwrap_or("");
    // Writing to the output directly yields a safe (unescaped) string.
    out.write(&format!("<b>{s}</b>"))?;
    Ok(())
}

#[test]
fn helper_safe_string_stays_unescaped_in_indented_partial() {
    let mut hbs = Handlebars::new();
    hbs.register_helper("raw_tag", Box::new(raw_tag));
    hbs.register("row", "- {{raw_tag name}}|{{name}}\n");

    // The helper output is emitted raw while `{{name}}` is HTML-escaped;
    // both lines of the partial keep the inherited indent.
    hbs.assert_render_template(
        "  {{> row}}",
        &json!({"name": "a<b"}),
        "  - <b>a<b</b>|a&lt;b\n",
    );
}

#[test]
fn helper_safe_string_with_no_escape_still_unescaped() {
    let mut hbs = Handlebars::new();
    hbs.register_escape_fn(no_escape);
    hbs.register_helper("raw_tag", Box::new(raw_tag));
    hbs.register("row", "{{raw_tag name}}/{{name}}");

    hbs.assert_render("row", &json!({"name": "a<b"}), "<b>a<b</b>/a<b");
}

// ---------------------------------------------------------------------------
// Dev mode: source reload and unregister (tempdir + controlled mtime)
// ---------------------------------------------------------------------------

/// Write `content` to `path` and stamp it with a deterministic mtime.
/// Dev mode reloads on every render, so no sleeping or reliance on
/// filesystem timestamp granularity is needed.
fn write_with_mtime(path: &std::path::Path, content: &str, secs: u64) {
    let mut f = std::fs::File::create(path).unwrap();
    f.write_all(content.as_bytes()).unwrap();
    f.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(secs))
        .unwrap();
}

#[test]
fn dev_mode_partial_source_update_is_reloaded() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("row.hbs");
    write_with_mtime(&path, "v1 {{name}}\n", 1_000);

    let mut hbs = Handlebars::new();
    hbs.set_dev_mode(true);
    hbs.register_template_file("row", &path).unwrap();
    hbs.register("main", "A:{{> row}}");

    hbs.assert_render("main", &json!({"name": "n"}), "A:v1 n\n");

    // Update the source; the next render of the parent template must pick
    // up the new partial content without re-registering anything.
    write_with_mtime(&path, "v2 {{name}}\n", 2_000);
    hbs.assert_render("main", &json!({"name": "n"}), "A:v2 n\n");

    dir.close().unwrap();
}

#[test]
fn dev_mode_unregister_template_removes_source_and_template() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("gone.hbs");
    write_with_mtime(&path, "bye", 1_000);

    let mut hbs = Handlebars::new();
    hbs.set_dev_mode(true);
    hbs.register_template_file("gone", &path).unwrap();
    hbs.assert_render("gone", &json!({}), "bye");

    hbs.unregister_template("gone");
    hbs.assert_render_err("gone", &json!({}), Some("Template not found"));

    // Re-registering the same name works and reads the current file state.
    write_with_mtime(&path, "back", 2_000);
    hbs.register_template_file("gone", &path).unwrap();
    hbs.assert_render("gone", &json!({}), "back");

    dir.close().unwrap();
}
