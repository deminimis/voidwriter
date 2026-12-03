use super::*;

#[test]
fn automatic_snapshots_keep_the_previous_draft_and_bound_disk_use() -> io::Result<()> {
    let temp = tempfile::tempdir()?;
    let mut store = Store::open(temp.path().to_path_buf())?;
    let id = store
        .create_document("Draft", Format::Text, "Original".into())?
        .summary
        .id;
    store.save_document(id, Some("Edit 1".into()), Cursor::default())?;
    store.save_document(id, Some("Edit 2".into()), Cursor::default())?;
    let history = store.snapshots(id)?;
    assert_eq!(history.len(), 1);
    assert_eq!(store.snapshot_text(id, history[0].id)?, "Original");
    let metadata_path = store.document_dir(id, false).join("meta.json");
    for version in 3..=16 {
        let mut metadata: Metadata = read_json(&metadata_path)?;
        metadata.checkpoint_at = 0;
        write_json(&metadata_path, &metadata)?;
        store.save_document(id, Some(format!("Edit {version}")), Cursor::default())?;
    }
    assert_eq!(store.snapshots(id)?.len(), 12);
    Ok(())
}

#[test]
fn project_folders_order_and_search_survive_moves_and_restart() -> io::Result<()> {
    let temp = tempfile::tempdir()?;
    let mut store = Store::open(temp.path().to_path_buf())?;
    let loose = store
        .create_document("First", Format::Markdown, "# Scene\n👻 Café noir\n".into())?
        .summary
        .id;
    let book = store.create_project("Book".into())?.id;
    let other = store.create_project("Other".into())?.id;
    assert_eq!(
        store.move_chapter(loose, Some(book))?.project_id,
        Some(book)
    );
    let second = store
        .create_draft("Café", Format::Markdown, "Café".into(), Some(book))?
        .summary
        .id;
    let third = store
        .create_draft("Third", Format::Text, "Postscript".into(), Some(book))?
        .summary
        .id;
    assert!(store
        .document_dir(loose, false)
        .starts_with(temp.path().join("projects").join(book.to_string())));
    store.archive_document(second, true)?;
    assert_eq!(
        store.reorder_chapter(book, third, -1)?.chapters,
        [third, second, loose]
    );
    let hits = search_manuscript(store.search_paths(Some(book))?, "CAFÉ", || false)?;
    assert_eq!(hits.len(), 1);
    let hit = serde_json::to_value(&hits[0])?;
    assert_eq!(hit["id"], loose.to_string());
    assert_eq!(hit["line"], 2);
    assert_eq!(
        hit["cursor"],
        serde_json::json!({"start":11,"end":15,"scrollTop":null,"formatted":null})
    );
    store.archive_document(second, false)?;
    store.move_chapter(loose, Some(other))?;
    drop(store);

    let mut reopened = Store::open(temp.path().to_path_buf())?;
    let projects = reopened.projects();
    assert_eq!(
        projects.iter().find(|p| p.id == book).unwrap().chapters,
        [third, second]
    );
    assert_eq!(
        projects.iter().find(|p| p.id == other).unwrap().chapters,
        [loose]
    );
    assert_eq!(
        reopened.read_document(loose)?.text,
        "# Scene\n👻 Café noir\n"
    );
    reopened.move_chapter(loose, None)?;
    assert!(reopened
        .document_dir(loose, false)
        .starts_with(temp.path().join("documents")));
    Ok(())
}

#[test]
fn backups_restore_order_history_and_trash_atomically_as_a_copy() -> io::Result<()> {
    let temp = tempfile::tempdir()?;
    let mut store = Store::open(temp.path().to_path_buf())?;
    let project = store.create_project("Book".into())?;
    let doc = store
        .create_draft(
            "First",
            Format::Markdown,
            "First draft".into(),
            Some(project.id),
        )?
        .summary
        .id;
    let archived = store
        .create_draft(
            "Second",
            Format::Text,
            "Recover me".into(),
            Some(project.id),
        )?
        .summary
        .id;
    let initial = store.make_snapshot(doc, Some("Opening".into()))?;
    store.save_document(doc, Some("Rewrite".into()), Cursor::default())?;
    store.save_document(doc, Some("Second rewrite".into()), Cursor::default())?;
    let automatic = store
        .snapshots(doc)?
        .into_iter()
        .filter(|item| item.kind == snapshots::SnapshotKind::Automatic)
        .count();
    assert!(automatic <= 1);
    assert_eq!(store.restore_snapshot(doc, initial.id)?.text, "First draft");
    let history = store.snapshots(doc)?;
    let previous = history
        .iter()
        .find(|entry| entry.kind == snapshots::SnapshotKind::BeforeRestore)
        .unwrap();
    assert_eq!(store.snapshot_text(doc, previous.id)?, "Second rewrite");
    store.archive_document(archived, true)?;

    let backup = serde_json::to_value(store.portable_project(project.id)?)?;
    let mut invalid = backup.clone();
    invalid["chapters"][1]["title"] = "".into();
    assert!(store
        .install_project(serde_json::from_value(invalid)?)
        .is_err());
    assert_eq!(store.projects().len(), 1);
    let imported = store.restore_project_backup(serde_json::from_value(backup)?)?;
    assert_ne!(project.id, imported.id);
    assert_eq!(imported.title, "Book (2)");
    assert_eq!(imported.chapters.len(), 2);
    assert_eq!(
        store.read_document(imported.chapters[0])?.text,
        "First draft"
    );
    assert_eq!(store.snapshots(imported.chapters[0])?.len(), history.len());
    assert_eq!(
        store
            .archive_document(imported.chapters[1], false)?
            .project_id,
        Some(imported.id)
    );
    assert_eq!(
        store.read_document(imported.chapters[1])?.text,
        "Recover me"
    );
    assert_eq!(
        store.read_document(doc)?.summary.project_id,
        Some(project.id)
    );
    Ok(())
}
