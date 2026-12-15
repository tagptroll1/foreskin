# Review: node graph <-> segment templates

Severity: **bug fixed** (with a regression test), **gap** (not fixed, reason given), **fine**.

## 1. Beacon numbers from a template

- **bug fixed** `editors/recipe/mod.rs` (`RecipeCommand::Assembler`): the "Segment templates"
  list stayed open when the assembler changed, so a template made for the old machine could be
  applied to the new one. The list now closes. Test:
  `editors::tests::template_pick::changing_the_assembler_closes_the_list`.
- **fine** `template_pick.rs:44-50`: matching is by prototype name against `template.machine()`;
  templates with zero or mixed crafters have `None` and are not listed; quality is not part of
  the prototype name, so quality variants match.
- **fine** `template_pick.rs:30-40,70-95`: numbers are `reach_avg` (# Beacons) and
  `beacons_per_crafter` (/Assembler), the same fields the stats panel shows; both clamped to
  0..=`MAX_BEACONS`; a template without beacons sets 0/0 and no note; several beacon types set
  only numbers plus a note. Covered by the existing tests in `editors/tests.rs`.
- **fine** `recipe/mod.rs:171-184`: an unreadable or missing library dir logs and shows "No
  templates"; the candidates are a snapshot taken on open, so a library change while the window
  is open cannot break an apply (numbers are in the candidate).
- **gap** `recipe/mod.rs:195`: "available for the node" includes beacons the preset marks as
  not researched (`Mark::Issue`), same as the beacon list itself. Left as is: the user can pick
  those by hand, so refusing here would differ from the dropdown.

## 2. Template placed as a block

- **bug fixed** `template_tool.rs:112-118`: the status for a template without any machine (belts
  only) or with one machine type but different recipes said "machines differ". Now "it has no
  machines" / "machines or recipes differ". Test:
  `template_tool::tests::a_template_without_machines_says_so_instead_of_machines_differ` (and
  the updated `mixed_crafters_make_no_block`).
- **bug fixed** `template_tool.rs:69-80`: the copy offset used `u32 as i32`, which wraps for a
  period above `i32::MAX` and put copies on the wrong side; it now uses the saturating
  `foreskin_template::geometry::offset`, as the stats do. Test:
  `a_huge_period_does_not_wrap_to_the_other_side`.
- **fine** offsets for both axes, a template without repeat (one copy, field disabled), all or
  none on collision, direction/recipe/settings kept (they are copied from the template entity),
  grouping when the plan already holds blocks (new ids, so never `Taken`): checked in code and
  by the existing tests.
- **fine** `panel.rs:176`: the section is hidden in the template editor (`no_blocks`).

## 3. Block <-> graph node link

- **fine** `graph_link.rs`: a template-made block has `graph_node: None`, machine and recipe
  from its crafters, ports from `recipe_io`. Rates (`block_rates`) are one machine times members;
  "Create graph node" (`create_node`) sets the machine count to the member count; "needs X,
  placed Y" appears after linking. Nothing in these paths depends on how the block was made.
- **gap** a template block's rates and node ignore the template's beacons and modules
  (porting.md already states unlinked block rates are without modules/beacons). Using the
  template's beacons would be a new feature.
- **gap** with no preset loaded when a template is armed, the block gets no ports
  (`arm_template` falls back to an empty `RecipeIo`). Would need the data at placement time.

## 4. Template stats

- **fine** `stats.rs`: `reach_avg` and `beacons_per_crafter` divide by crafters and give 0 with
  none; overlapping or zero periods give `StatsError::Overlap`; the same stats feed the picker,
  the panel and the Build list, so numbers cannot differ between them. No panics found
  (`one_network` indexes `poles[0]` only for a non-empty list).

## 5. Docs

- **bug fixed** `docs/porting.md` "Foreskin-only features": neither feature was listed. Added
  rows "Template placed as a block" and "Beacon numbers from a template".
