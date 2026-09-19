# Testing: partial combination coverage

## What was added

- `tests/partial_combinations.rs` — 21 combination tests covering partial
  indentation propagation (LF and CRLF), inline-partial block shadowing and
  scope restoration, multi-level `@partial-block` nesting, recursive partial
  data frames, a fixed-depth (64) recursion boundary plus the stable
  self-inclusion failure (`CannotIncludeSelf`, no stack overflow), strict
  mode missing fields across the partial boundary, helpers returning safe
  strings inside indented partials, and dev-mode source reload/unregister.
- `tests/templates/partial_crlf.hbs` — CRLF fixture with explicit `\r\n`
  bytes. `.gitattributes` marks it `-text` so checkout never normalizes it;
  the test also re-reads the file and asserts the `\r\n` bytes survive.
- Dev-mode tests use `tempfile::tempdir` and stamp files with
  `File::set_modified` at fixed `SystemTime`s. No `sleep`, no dependence on
  filesystem timestamp granularity (dev mode reloads sources every render).

## How to verify

From the repository root:

```sh
cargo build --all-targets   # preparation, not part of the demo
cargo test --quiet          # acceptance: exit code 0
```

The new tests run in the `partial_combinations` integration binary
(`cargo test --quiet --test partial_combinations` lists all 21 names).

## Mutation checks

Both mutations were applied to `src/partial.rs`, the new tests were run,
and the production code was then restored (`git diff src/` is empty).

### Mutation A — break partial indent inheritance

In `expand_partial` (`src/partial.rs`), replace
`rc.set_indent_string(d.indent().cloned())` with
`rc.set_indent_string(None)`.

New tests that fail (7):

- `partial_indent_propagates_multiline_lf`
- `partial_indent_propagates_multiline_crlf`
- `inline_partial_indent_propagates_crlf`
- `crlf_fixture_file_preserves_bytes_and_indent`
- `partial_indent_restored_after_nested_partials`
- `partial_indent_with_hash_does_not_leak_scope`
- `helper_safe_string_stays_unescaped_in_indented_partial`

### Mutation B — break inline-partial scope pop

In `expand_partial` (`src/partial.rs`), delete the `rc.pop_block()` call
that removes the partial's context block after rendering.

New tests that fail (3):

- `inline_partial_in_partial_block_does_not_escape_include_scope`
- `inline_partial_shadows_global_inside_each_and_restores_after`
- `partial_indent_with_hash_does_not_leak_scope`

## Notes

- `recursive_partial_fixed_depth_chain_renders_fully` descends the context
  explicitly (`{{> via child}}`); without the descent the mutual recursion
  is unbounded and overflows the stack, which is exactly the failure mode
  the fixed-depth boundary guards against.
- `self_recursion_fails_stably_instead_of_overflowing` pins the direct
  self-inclusion guard: it must keep returning
  `RenderErrorReason::CannotIncludeSelf` rather than recursing.
