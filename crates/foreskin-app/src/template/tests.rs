use foreskin_map::geometry::TilePosition;
use foreskin_map::plan::{PlanDirection, PlannedEntity};

use super::*;

fn beacon() -> PlannedEntity {
    PlannedEntity {
        id: PlanId(1),
        name: "beacon".into(),
        position: TilePosition::new(0, 0),
        direction: PlanDirection::North,
        recipe: None,
        size: (3, 3),
        settings: None,
    }
}

/// An open editor whose loaded template has been changed, with the close question waiting.
fn closing_dirty() -> TemplateEditor {
    let mut editor = TemplateEditor::default();
    let template = Template {
        name: "Cables".into(),
        entities: vec![beacon()],
        ..Template::default()
    };
    editor.session.load("cables", template);
    editor.toggle();
    editor.session.name = "Changed".into();
    editor.session.plan.surfaces.get_mut(SURFACE).unwrap().entities.clear();
    editor.toggle();
    assert!(editor.session.question().is_some());
    editor
}

#[test]
fn closing_with_yes_discards_the_changes() {
    let mut editor = closing_dirty();
    let change = editor.session.answer(true).unwrap();
    editor.apply(change);
    assert!(!editor.is_open());

    editor.toggle();
    assert!(editor.is_open());
    assert!(!editor.session.is_dirty());
    assert_eq!(editor.session.name, "Cables");
    assert_eq!(editor.session.entities(), [beacon()]);
    assert_eq!(editor.session.stem(), Some("cables"));
}

#[test]
fn closing_with_no_keeps_the_editor_and_the_changes() {
    let mut editor = closing_dirty();
    assert_eq!(editor.session.answer(false), None);
    assert!(editor.is_open());
    assert!(editor.session.is_dirty());
    assert_eq!(editor.session.name, "Changed");
    assert!(editor.session.entities().is_empty());
}
