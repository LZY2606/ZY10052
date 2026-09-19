# Partial combination test validation

## Baseline

Preparation command, not part of the acceptance demonstration:

```sh
cargo build --all-targets
```

Acceptance command, run from the repository root:

```sh
cargo test --quiet
```

## Added tests

- `partial_indent_lf_propagates_to_every_line`
- `partial_indent_crlf_preserves_line_endings_and_indent`
- `nested_partial_restores_outer_indent_after_return`
- `inline_partial_shadows_registry_partial_inside_block`
- `inline_partial_is_removed_when_partial_scope_pops`
- `nested_inline_partials_restore_each_enclosing_definition`
- `partial_blocks_thread_content_through_three_layers`
- `partial_blocks_keep_crlf_content_through_three_layers`
- `partial_block_stack_is_cleared_before_later_include`
- `strict_partial_reports_missing_context_field`
- `strict_partial_hash_does_not_mask_another_missing_field`
- `strict_partial_block_reports_missing_field_in_content`
- `helper_safe_output_remains_unescaped_inside_partial`
- `helper_safe_output_passes_through_partial_block_unescaped`
- `dev_mode_reloads_updated_partial_source_without_sleep`
- `dev_mode_unregister_removes_reloaded_partial_source`
- `partial::test::test_recursive_partial_preserves_data_frame`
- `partial::test::test_recursive_partial_depth_limit_fails_cleanly`

The CRLF fixture is forced binary with `.gitattributes` and its bytes are asserted by `partial_indent_crlf_preserves_line_endings_and_indent`.

## Mutation checks

Indent mutation: replace `rc.set_indent_string(d.indent().cloned())` in `src/partial.rs` with `rc.set_indent_string(None)`.

Failed tests:

- `partial_indent_lf_propagates_to_every_line`
- `partial_indent_crlf_preserves_line_endings_and_indent`
- `nested_partial_restores_outer_indent_after_return`

Inline-partial scope mutation: remove the `rc.pop_block()` cleanup in `src/partial.rs`.

Failed tests:

- `inline_partial_is_removed_when_partial_scope_pops`
- `inline_partial_shadows_registry_partial_inside_block`
- `nested_inline_partials_restore_each_enclosing_definition`

Both mutations were temporary. Production code was restored before final acceptance; the fixed partial-depth guard and the added tests remain.
