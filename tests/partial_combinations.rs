use std::fs;
use std::fs::File;
use std::path::Path;
use std::time::{Duration, UNIX_EPOCH};

use handlebars::testing::TestHandlebars;
use handlebars::{
    Context, Handlebars, Helper, HelperDef, RenderContext, RenderError, RenderErrorReason,
    ScopedJson,
};
use serde_json::json;

const CRLF_CARD: &[u8] = include_bytes!("fixtures/partial_combinations/crlf_card.hbs");

struct SafeHtml;

impl HelperDef for SafeHtml {
    fn call_inner<'reg: 'rc, 'rc>(
        &self,
        _: &Helper<'rc>,
        _: &'reg Handlebars<'reg>,
        _: &'rc Context,
        _: &mut RenderContext<'reg, 'rc>,
    ) -> Result<ScopedJson<'rc>, RenderError> {
        Ok(ScopedJson::Derived(json!("<em>safe</em>")))
    }
}

fn set_mtime(path: &Path, seconds: u64) {
    File::open(path)
        .unwrap()
        .set_modified(UNIX_EPOCH + Duration::from_secs(1_700_000_000 + seconds))
        .unwrap();
}

#[test]
fn partial_indent_lf_propagates_to_every_line() {
    let mut hbs = Handlebars::new();
    hbs.register("card", "title: {{title}}\nbody: {{body}}\n");

    hbs.assert_render_template(
        "  {{> card title=\"A\" body=\"B\"}}\npost\n",
        &json!({}),
        "  title: A\n  body: B\npost\n",
    );
}

#[test]
fn partial_indent_crlf_preserves_line_endings_and_indent() {
    assert_eq!(CRLF_CARD, b"title: {{title}}\r\nbody: {{body}}\r\n");
    assert!(CRLF_CARD.windows(2).any(|bytes| bytes == b"\r\n"));
    assert!(
        CRLF_CARD
            .windows(2)
            .all(|bytes| bytes[1] != b'\n' || bytes[0] == b'\r')
    );

    let mut hbs = Handlebars::new();
    hbs.register_template_file("card", "tests/fixtures/partial_combinations/crlf_card.hbs")
        .unwrap();

    hbs.assert_render_template(
        "  {{> card title=\"A\" body=\"B\"}}\r\npost\r\n",
        &json!({}),
        "  title: A\r\n  body: B\r\npost\r\n",
    );
}

#[test]
fn nested_partial_restores_outer_indent_after_return() {
    let mut hbs = Handlebars::new();
    hbs.register("card", "title: {{title}}\nbody: {{body}}\n");
    hbs.register("wrapper", "[{{> card title=\"W\" body=\"X\"}}]");
    hbs.register("line", "line\n");

    hbs.assert_render_template(
        "  {{> wrapper}}\n  {{>line}}after\n",
        &json!({}),
        "  [title: W\n  body: X\n  ]  line\nafter\n",
    );
}

#[test]
fn inline_partial_shadows_registry_partial_inside_block() {
    let mut hbs = Handlebars::new();
    hbs.register("note", "GLOBAL");

    hbs.assert_render_template(
        "{{#with item}}{{#*inline \"note\"}}LOCAL {{this}}{{/inline}}{{>note}}{{/with}}|{{>note}}",
        &json!({ "item": "I" }),
        "LOCAL I|GLOBAL",
    );
}

#[test]
fn inline_partial_is_removed_when_partial_scope_pops() {
    let mut hbs = Handlebars::new();
    hbs.register("slot", "GLOBAL:{{value}}");
    hbs.register(
        "scope",
        "{{#*inline \"slot\"}}INNER:{{value}}{{/inline}}{{>slot}}",
    );

    hbs.assert_render_template(
        "{{>scope value=\"X\"}}|{{>slot value=\"Y\"}}",
        &json!({}),
        "INNER:X|GLOBAL:Y",
    );
}

#[test]
fn nested_inline_partials_restore_each_enclosing_definition() {
    let mut hbs = Handlebars::new();
    hbs.register("slot", "G");

    hbs.assert_render_template(
        "{{#with a}}{{#*inline \"slot\"}}A{{/inline}}{{#with b}}{{#*inline \"slot\"}}B{{/inline}}{{>slot}}{{/with}}|{{>slot}}{{/with}}|{{>slot}}",
        &json!({ "a": { "b": { "ok": true } } }),
        "B|A|G",
    );
}

#[test]
fn partial_blocks_thread_content_through_three_layers() {
    let mut hbs = Handlebars::new();
    hbs.register("layer3", "(3{{> @partial-block}}3)");
    hbs.register(
        "layer2",
        "(2{{#> layer3}}[{{> @partial-block}}]{{/layer3}}2)",
    );

    hbs.assert_render_template("{{#> layer2}}BODY{{/layer2}}", &json!({}), "(2(3[BODY]3)2)");
}

#[test]
fn partial_blocks_keep_crlf_content_through_three_layers() {
    let mut hbs = Handlebars::new();
    hbs.register("layer3", "(3{{> @partial-block}}3)");
    hbs.register(
        "layer2",
        "(2{{#> layer3}}[{{> @partial-block}}]{{/layer3}}2)",
    );

    hbs.assert_render_template(
        ">{{#> layer2}}\r\nBODY\r\n{{/layer2}}<",
        &json!({}),
        ">(2(3[\r\nBODY\r\n]3)2)<",
    );
}

#[test]
fn partial_block_stack_is_cleared_before_later_include() {
    let mut hbs = Handlebars::new();
    hbs.register("wrap", "({{> @partial-block}})");

    let err = hbs.assert_render_template_err(
        "{{#>wrap}}A{{/wrap}}|{{>wrap}}",
        &json!({}),
        Some("Partial block cound not be found"),
    );
    assert!(matches!(
        err.reason(),
        RenderErrorReason::PartialBlockNotFound
    ));
}

#[test]
fn strict_partial_reports_missing_context_field() {
    let mut hbs = Handlebars::new();
    hbs.set_strict_mode(true);
    hbs.register("partial", "[{{missing}}]");

    let err = hbs.assert_render_err(
        "partial",
        &json!({}),
        Some("Failed to access variable in strict mode Some(\"missing\")"),
    );
    assert!(matches!(
        err.reason(),
        RenderErrorReason::MissingVariable(Some(path)) if path == "missing"
    ));
}

#[test]
fn strict_partial_hash_does_not_mask_another_missing_field() {
    let mut hbs = Handlebars::new();
    hbs.set_strict_mode(true);
    hbs.register("partial", "{{present}}-{{missing}}");

    let err = hbs.assert_render_template_err(
        "{{>partial present=\"P\"}}",
        &json!({}),
        Some("Failed to access variable in strict mode Some(\"missing\")"),
    );
    assert!(matches!(
        err.reason(),
        RenderErrorReason::MissingVariable(Some(path)) if path == "missing"
    ));
}

#[test]
fn strict_partial_block_reports_missing_field_in_content() {
    let mut hbs = Handlebars::new();
    hbs.set_strict_mode(true);
    hbs.register("wrap", "[{{> @partial-block}}]");

    let err = hbs.assert_render_template_err(
        "{{#>wrap}}{{missing}}{{/wrap}}",
        &json!({}),
        Some("Failed to access variable in strict mode Some(\"missing\")"),
    );
    assert!(matches!(
        err.reason(),
        RenderErrorReason::MissingVariable(Some(path)) if path == "missing"
    ));
}

#[test]
fn helper_safe_output_remains_unescaped_inside_partial() {
    let mut hbs = Handlebars::new();
    hbs.register_helper("safe_html", Box::new(SafeHtml));
    hbs.register("partial", "[{{{safe_html}}}]");

    hbs.assert_render("partial", &json!({}), "[<em>safe</em>]");
}

#[test]
fn helper_safe_output_passes_through_partial_block_unescaped() {
    let mut hbs = Handlebars::new();
    hbs.register_helper("safe_html", Box::new(SafeHtml));
    hbs.register("wrap", "[{{> @partial-block}}]");

    hbs.assert_render_template(
        "{{#>wrap}}{{{safe_html}}}{{/wrap}}",
        &json!({}),
        "[<em>safe</em>]",
    );
}

#[test]
fn dev_mode_reloads_updated_partial_source_without_sleep() {
    let dir = tempfile::tempdir().unwrap();
    let partial_path = dir.path().join("reload.hbs");
    fs::write(&partial_path, "old {{n}}").unwrap();
    set_mtime(&partial_path, 100);

    let mut hbs = Handlebars::new();
    hbs.set_dev_mode(true);
    hbs.register_template_file("reload", &partial_path).unwrap();

    hbs.assert_render_template("{{>reload}}", &json!({ "n": "A" }), "old A");

    fs::write(&partial_path, "new {{n}}").unwrap();
    set_mtime(&partial_path, 200);

    hbs.assert_render_template("{{>reload}}", &json!({ "n": "B" }), "new B");
}

#[test]
fn dev_mode_unregister_removes_reloaded_partial_source() {
    let dir = tempfile::tempdir().unwrap();
    let partial_path = dir.path().join("removed.hbs");
    fs::write(&partial_path, "still here").unwrap();
    set_mtime(&partial_path, 100);

    let mut hbs = Handlebars::new();
    hbs.set_dev_mode(true);
    hbs.register_template_file("removed", &partial_path)
        .unwrap();

    hbs.assert_render_template("{{>removed}}", &json!({}), "still here");
    hbs.unregister_template("removed");
    fs::remove_file(&partial_path).unwrap();

    let err = hbs.assert_render_template_err(
        "{{>removed}}",
        &json!({}),
        Some("Partial not found removed"),
    );
    assert!(matches!(
        err.reason(),
        RenderErrorReason::PartialNotFound(name) if name == "removed"
    ));
}
