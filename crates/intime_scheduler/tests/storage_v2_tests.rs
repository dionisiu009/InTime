use intime_core::{
    BufferOperation, BudgetNodeKind, EnergyKind, LinkStatus, ObjectType, PinnedEntityType,
    TaskStatus,
};
use intime_scheduler::storage::budget::{CreateBudgetNodeInput, CreateBudgetTxInput};
use intime_scheduler::storage::meta::CreateTagInput;
use intime_scheduler::storage::objects::{CreateObjectInput, ObjectQueryFilter, UpdateObjectInput};
use intime_scheduler::storage::projects::CreateProjectInput;
use intime_scheduler::storage::LocalStorage;

#[test]
fn test_demo_seed_covers_all_12_object_types_and_oplog() {
    let mut storage = LocalStorage::open_in_memory().unwrap();
    assert!(storage.is_empty().unwrap());

    let seeded = storage.seed_demo_if_empty().unwrap();
    assert!(seeded);
    assert!(!storage.is_empty().unwrap());
    // Idempotent second call
    assert!(!storage.seed_demo_if_empty().unwrap());

    let all_objects = storage.list_objects(&ObjectQueryFilter::default()).unwrap();
    for kind in [
        ObjectType::Task,
        ObjectType::Note,
        ObjectType::Habit,
        ObjectType::Person,
        ObjectType::Transaction,
        ObjectType::File,
        ObjectType::Meeting,
        ObjectType::VoiceNote,
        ObjectType::Link,
        ObjectType::SignificantDate,
        ObjectType::Book,
        ObjectType::Secret,
    ] {
        assert!(
            all_objects.iter().any(|o| o.object_type == kind),
            "Demo seed missing object type {:?}",
            kind
        );
    }

    // FTS5 search works
    let hits = storage.search_objects("CSP", None).unwrap();
    assert!(!hits.is_empty());

    // Tool configs & distinct DB colors + Bottom bar exclusion from Pinned
    let tools = storage.list_tool_configs().unwrap();
    let budget_cfg = tools.iter().find(|t| t.tool_id == "budget").unwrap();
    assert_eq!(budget_cfg.color, "#6BD968");

    let bottom = storage.list_bottom_bar().unwrap();
    assert_eq!(bottom.len(), 4);
    assert_eq!(bottom[3].entity_id, "budget");
    assert_eq!(bottom[3].color.as_deref(), Some("#6BD968"));

    let pinned = storage.list_pinned().unwrap();
    // Bottom-bar items (budget, focus, tasks, object_type:task) must NOT appear in Pinned
    assert!(!pinned.iter().any(|p| p.entity_id == "budget"));
    let trash_pin = pinned.iter().find(|p| p.entity_id == "trash").unwrap();
    assert_eq!(trash_pin.color.as_deref(), Some("#EF4444"));
    assert!(pinned.iter().any(|p| p.entity_type == PinnedEntityType::ObjectType && p.entity_id == "note"));

    // Reorder & swap pinned with bottom bar
    let search_pin_id = pinned.iter().find(|p| p.entity_id == "search").unwrap().id.clone();
    let swapped = storage.swap_pinned_with_bottom_bar(&search_pin_id, 3).unwrap();
    assert_eq!(swapped.bottom_bar[3].entity_id, "search");
    assert!(swapped.pinned.iter().any(|p| p.entity_id == "budget"));

    // sync_oplog populated by triggers
    let oplog = storage.fetch_unsynced_oplog(50).unwrap();
    assert!(!oplog.is_empty());
}

#[test]
fn test_mn_project_links_inbox_trash_and_delete_from_device() {
    let storage = LocalStorage::open_in_memory().unwrap();
    let p1 = storage
        .create_project(CreateProjectInput {
            parent_project_id: None,
            title: "Project A".into(),
            icon: None,
            color: None,
            card_view_mode: None,
        })
        .unwrap();
    let p2 = storage
        .create_project(CreateProjectInput {
            parent_project_id: None,
            title: "Project B".into(),
            icon: None,
            color: None,
            card_view_mode: None,
        })
        .unwrap();

    // Object without projects -> appears in Inbox
    let inbox_obj = storage
        .create_object(CreateObjectInput {
            object_type: ObjectType::Note,
            title: "Inbox Note".into(),
            description: Some("Unlinked".into()),
            priority: None,
            accent_color: None,
            custom_icon: None,
            progress_pct: None,
            reminders: None,
            project_ids: None,
            tag_ids: None,
            parent_object_id: None,
            allow_empty_title: None,
            metadata: None,
            status: None,
            deadline_ts: None,
            is_all_day: None,
            has_fixed_time: None,
            scheduled_start_ts: None,
            scheduled_end_ts: None,
            duration_min: None,
            energy_kind: None,
            energy_value: None,
            cost: None,
            rule_freq: None,
            target_duration_min: None,
            host_or_login: None,
            secret_payload: None,
            file_missing: None,
        })
        .unwrap();

    let inbox = storage
        .list_objects(&ObjectQueryFilter {
            inbox_only: Some(true),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(inbox.len(), 1);
    assert_eq!(inbox[0].id, inbox_obj.id);

    // Shared task across p1 and p2
    let shared_task = storage
        .create_object(CreateObjectInput {
            object_type: ObjectType::Task,
            title: "Shared Task".into(),
            description: None,
            priority: Some(2),
            accent_color: None,
            custom_icon: None,
            progress_pct: None,
            reminders: None,
            project_ids: Some(vec![p1.id.clone(), p2.id.clone()]),
            tag_ids: None,
            parent_object_id: None,
            allow_empty_title: None,
            metadata: None,
            status: Some(TaskStatus::Todo),
            deadline_ts: None,
            is_all_day: None,
            has_fixed_time: None,
            scheduled_start_ts: None,
            scheduled_end_ts: None,
            duration_min: Some(30),
            energy_kind: None,
            energy_value: None,
            cost: None,
            rule_freq: None,
            target_duration_min: None,
            host_or_login: None,
            secret_payload: None,
            file_missing: None,
        })
        .unwrap();

    // Trash only from p1 -> still active in p2, and 1 entry in Trash
    storage
        .trash_object_links(&shared_task.id, &[p1.id.clone()])
        .unwrap();

    let p1_items = storage
        .list_objects(&ObjectQueryFilter {
            project_id: Some(p1.id.clone()),
            ..Default::default()
        })
        .unwrap();
    let p2_items = storage
        .list_objects(&ObjectQueryFilter {
            project_id: Some(p2.id.clone()),
            ..Default::default()
        })
        .unwrap();
    assert!(p1_items.is_empty());
    assert_eq!(p2_items.len(), 1);

    let trashed = storage.list_archived_or_trashed(LinkStatus::Trashed).unwrap();
    assert_eq!(trashed.len(), 1);
    assert_eq!(trashed[0].project_id, p1.id);

    // Trash from p2 too -> now 2 separate entries in Trash!
    storage
        .trash_object_links(&shared_task.id, &[p2.id.clone()])
        .unwrap();
    let trashed2 = storage.list_archived_or_trashed(LinkStatus::Trashed).unwrap();
    assert_eq!(trashed2.len(), 2);

    // Delete from device removes object completely
    storage.delete_object_from_device(&shared_task.id).unwrap();
    assert!(storage.list_archived_or_trashed(LinkStatus::Trashed).unwrap().is_empty());
}

#[test]
fn test_recursive_tags_and_buffer_cut_paste() {
    let storage = LocalStorage::open_in_memory().unwrap();
    let p1 = storage
        .create_project(CreateProjectInput {
            parent_project_id: None,
            title: "P1".into(),
            icon: None,
            color: None,
            card_view_mode: None,
        })
        .unwrap();
    let p2 = storage
        .create_project(CreateProjectInput {
            parent_project_id: None,
            title: "P2".into(),
            icon: None,
            color: None,
            card_view_mode: None,
        })
        .unwrap();

    let parent_tag = storage
        .create_tag(CreateTagInput {
            parent_tag_id: None,
            name: "Dev".into(),
            icon: None,
            color: None,
        })
        .unwrap();
    let child_tag = storage
        .create_tag(CreateTagInput {
            parent_tag_id: Some(parent_tag.id.clone()),
            name: "Tauri".into(),
            icon: None,
            color: None,
        })
        .unwrap();

    let obj = storage
        .create_object(CreateObjectInput {
            object_type: ObjectType::Note,
            title: "Tauri IPC Spec".into(),
            description: None,
            priority: None,
            accent_color: None,
            custom_icon: None,
            progress_pct: None,
            reminders: None,
            project_ids: Some(vec![p1.id.clone()]),
            tag_ids: Some(vec![child_tag.id.clone()]),
            parent_object_id: None,
            allow_empty_title: None,
            metadata: None,
            status: None,
            deadline_ts: None,
            is_all_day: None,
            has_fixed_time: None,
            scheduled_start_ts: None,
            scheduled_end_ts: None,
            duration_min: None,
            energy_kind: None,
            energy_value: None,
            cost: None,
            rule_freq: None,
            target_duration_min: None,
            host_or_login: None,
            secret_payload: None,
            file_missing: None,
        })
        .unwrap();

    // Selecting parent_tag must include objects tagged with child_tag
    let by_parent = storage
        .list_objects(&ObjectQueryFilter {
            tag_id: Some(parent_tag.id),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(by_parent.len(), 1);

    // Cut to buffer and paste into P2 -> moves from P1 to P2
    let buf = storage
        .add_to_buffer(&[obj.id.clone()], Some(&p1.id), BufferOperation::Cut)
        .unwrap();
    assert_eq!(buf.len(), 1);

    storage.paste_from_buffer(&buf[0].id, &p2.id).unwrap();
    let p1_after = storage
        .list_objects(&ObjectQueryFilter {
            project_id: Some(p1.id),
            ..Default::default()
        })
        .unwrap();
    let p2_after = storage
        .list_objects(&ObjectQueryFilter {
            project_id: Some(p2.id),
            ..Default::default()
        })
        .unwrap();
    assert!(p1_after.is_empty());
    assert_eq!(p2_after.len(), 1);
}

#[test]
fn test_coinkeeper_budget_actual_vs_planned_and_pinned() {
    let mut storage = LocalStorage::open_in_memory().unwrap();
    let inc = storage
        .create_budget_node(CreateBudgetNodeInput {
            kind: BudgetNodeKind::Income,
            name: "Salary".into(),
            icon: None,
            color: None,
            target_amount: None,
            planned_monthly: Some(1000.0),
            is_system: Some(false),
        })
        .unwrap();
    let acc = storage
        .create_budget_node(CreateBudgetNodeInput {
            kind: BudgetNodeKind::Account,
            name: "Card".into(),
            icon: None,
            color: None,
            target_amount: None,
            planned_monthly: None,
            is_system: Some(false),
        })
        .unwrap();
    let exp = storage
        .create_budget_node(CreateBudgetNodeInput {
            kind: BudgetNodeKind::Expense,
            name: "Food".into(),
            icon: None,
            color: None,
            target_amount: None,
            planned_monthly: Some(300.0),
            is_system: Some(false),
        })
        .unwrap();

    // Actual income: +500 -> Card
    storage
        .create_budget_transaction(CreateBudgetTxInput {
            from_node_id: inc.id.clone(),
            to_node_id: acc.id.clone(),
            amount: 500.0,
            currency: Some("UAH".into()),
            is_planned: Some(false),
            planned_date: None,
            counterparty_name: None,
            tx_date: None,
            comment: None,
            tag_ids: None,
            project_ids: None,
        })
        .unwrap();

    // Planned expense: Card -> -120 Food (must NOT alter actual balance!)
    storage
        .create_budget_transaction(CreateBudgetTxInput {
            from_node_id: acc.id.clone(),
            to_node_id: exp.id.clone(),
            amount: 120.0,
            currency: Some("UAH".into()),
            is_planned: Some(true),
            planned_date: None,
            counterparty_name: None,
            tx_date: None,
            comment: Some("Planned groceries".into()),
            tag_ids: None,
            project_ids: None,
        })
        .unwrap();

    let overview = storage.get_budget_overview("UAH").unwrap();
    assert_eq!(overview.total_income_month, 500.0);
    assert_eq!(overview.total_accounts_balance, 500.0);
    assert_eq!(overview.total_expense_month, 0.0);

    let food_node = overview.nodes.iter().find(|n| n.id == exp.id).unwrap();
    assert_eq!(food_node.actual_amount, 0.0);
    assert_eq!(food_node.planned_amount, 120.0);

    // "budget" is already in the default bottom bar, so list_pinned excludes it;
    // pinning "archive" (not in bottom bar) shows up in pinned items.
    let tools = storage.list_tool_configs().unwrap();
    let budget_cfg = tools.iter().find(|t| t.tool_id == "budget").unwrap();
    assert_eq!(budget_cfg.color, "#6BD968");

    let bottom = storage.list_bottom_bar().unwrap();
    assert_eq!(bottom.len(), 4);
    assert_eq!(bottom[3].entity_id, "budget");
    assert_eq!(bottom[3].color.as_deref(), Some("#6BD968"));

    let pins = storage.pin_entity(PinnedEntityType::Tool, "archive").unwrap();
    assert_eq!(pins.len(), 1);
    assert_eq!(pins[0].entity_id, "archive");

    let swapped = storage.swap_pinned_with_bottom_bar(&pins[0].id, 3).unwrap();
    assert_eq!(swapped.bottom_bar[3].entity_id, "archive");
    assert!(swapped.pinned.iter().any(|p| p.entity_id == "budget"));

    // Verify EnergyKind serde serialization & UpdateObjectInput persistence
    assert_eq!(serde_json::to_string(&EnergyKind::Bolt1).unwrap(), "\"bolt_1\"");
    assert_eq!(serde_json::to_string(&EnergyKind::Bolt3).unwrap(), "\"bolt_3\"");
    let task = storage
        .create_object(CreateObjectInput {
            object_type: ObjectType::Task,
            title: "Pomo update test".into(),
            description: None,
            priority: Some(2),
            accent_color: None,
            custom_icon: None,
            progress_pct: None,
            reminders: None,
            project_ids: None,
            tag_ids: None,
            parent_object_id: None,
            allow_empty_title: None,
            metadata: None,
            status: None,
            deadline_ts: None,
            is_all_day: None,
            has_fixed_time: None,
            scheduled_start_ts: None,
            scheduled_end_ts: None,
            duration_min: Some(25),
            energy_kind: Some(EnergyKind::Neutral),
            energy_value: None,
            cost: None,
            rule_freq: None,
            target_duration_min: None,
            host_or_login: None,
            secret_payload: None,
            file_missing: None,
        })
        .unwrap();
    let updated = storage
        .update_object(UpdateObjectInput {
            id: task.id,
            title: None,
            description: None,
            priority: None,
            accent_color: None,
            custom_icon: None,
            progress_pct: None,
            reminders: None,
            tag_ids: None,
            parent_object_id: None,
            metadata: None,
            status: None,
            deadline_ts: None,
            is_all_day: None,
            has_fixed_time: None,
            scheduled_start_ts: None,
            scheduled_end_ts: None,
            duration_min: Some(Some(90)),
            energy_kind: Some(EnergyKind::Bolt3),
            energy_value: Some(-9),
            cost: None,
        })
        .unwrap();
    assert_eq!(updated.task.as_ref().unwrap().duration_min, Some(90));
    assert_eq!(updated.task.as_ref().unwrap().energy_kind, EnergyKind::Bolt3);
    assert_eq!(updated.task.as_ref().unwrap().energy_value, -9);

    let schedulable = storage.list_schedulable_tasks().unwrap();
    let sched_task = schedulable.iter().find(|t| t.id == updated.id).unwrap();
    assert_eq!(sched_task.energy_value, Some(-9));
}

#[test]
fn test_strict_single_project_and_inbox() {
    let storage = LocalStorage::open_in_memory().unwrap();
    let p1 = storage
        .create_project(CreateProjectInput {
            parent_project_id: None,
            title: "Project 1".into(),
            icon: None,
            color: None,
            card_view_mode: None,
        })
        .unwrap();
    let p2 = storage
        .create_project(CreateProjectInput {
            parent_project_id: Some(p1.id.clone()),
            title: "Project 2".into(),
            icon: None,
            color: None,
            card_view_mode: None,
        })
        .unwrap();

    let task = storage
        .create_object(CreateObjectInput {
            object_type: ObjectType::Task,
            title: "Strict single-project task".into(),
            description: None,
            priority: Some(1),
            accent_color: None,
            custom_icon: None,
            progress_pct: None,
            reminders: None,
            project_ids: None,
            tag_ids: None,
            parent_object_id: None,
            allow_empty_title: None,
            metadata: None,
            status: Some(TaskStatus::Todo),
            deadline_ts: None,
            is_all_day: None,
            has_fixed_time: None,
            scheduled_start_ts: None,
            scheduled_end_ts: None,
            duration_min: Some(30),
            energy_kind: Some(EnergyKind::Neutral),
            energy_value: None,
            cost: None,
            rule_freq: None,
            target_duration_min: None,
            host_or_login: None,
            secret_payload: None,
            file_missing: None,
        })
        .unwrap();

    // 1. Starts in Inbox only
    assert_eq!(task.project_id, "inbox");
    let inbox_initial = storage
        .list_objects(&ObjectQueryFilter {
            inbox_only: Some(true),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(inbox_initial.len(), 1);
    assert_eq!(inbox_initial[0].id, task.id);

    // 2. Move strictly to P1
    storage.set_object_project(&task.id, Some(&p1.id)).unwrap();
    assert_eq!(storage.hydrate_object(&task.id).unwrap().project_id, p1.id);
    assert!(storage
        .list_objects(&ObjectQueryFilter {
            inbox_only: Some(true),
            ..Default::default()
        })
        .unwrap()
        .is_empty());
    assert_eq!(
        storage
            .list_objects(&ObjectQueryFilter {
                project_id: Some(p1.id.clone()),
                ..Default::default()
            })
            .unwrap()
            .len(),
        1
    );
    assert!(storage
        .list_objects(&ObjectQueryFilter {
            project_id: Some(p2.id.clone()),
            ..Default::default()
        })
        .unwrap()
        .is_empty());

    // 3. Move strictly to P2 (removes from P1)
    storage.set_object_project(&task.id, Some(&p2.id)).unwrap();
    assert_eq!(storage.hydrate_object(&task.id).unwrap().project_id, p2.id);
    assert!(storage
        .list_objects(&ObjectQueryFilter {
            project_id: Some(p1.id.clone()),
            ..Default::default()
        })
        .unwrap()
        .is_empty());
    let p2_objs = storage
        .list_objects(&ObjectQueryFilter {
            project_id: Some(p2.id.clone()),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(p2_objs.len(), 1);
    let links = storage.list_object_projects(&task.id).unwrap();
    assert_eq!(links.len(), 1);
    assert_eq!(links[0].project_id, p2.id);

    // 4. Move back to Inbox via None and via Some("inbox")
    storage.set_object_project(&task.id, None).unwrap();
    assert_eq!(storage.hydrate_object(&task.id).unwrap().project_id, "inbox");
    assert!(storage
        .list_objects(&ObjectQueryFilter {
            project_id: Some(p2.id.clone()),
            ..Default::default()
        })
        .unwrap()
        .is_empty());
    assert!(storage.list_object_projects(&task.id).unwrap().is_empty());
    let inbox_after = storage
        .list_objects(&ObjectQueryFilter {
            inbox_only: Some(true),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(inbox_after.len(), 1);
    assert_eq!(inbox_after[0].id, task.id);

    storage.set_object_project(&task.id, Some(&p2.id)).unwrap();
    storage.set_object_project(&task.id, Some("inbox")).unwrap();
    assert_eq!(storage.hydrate_object(&task.id).unwrap().project_id, "inbox");
    assert_eq!(
        storage
            .list_objects(&ObjectQueryFilter {
                inbox_only: Some(true),
                ..Default::default()
            })
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn test_mn_object_relations_and_tx_update() {
    use intime_scheduler::storage::budget::CreateBudgetNodeInput;
    use intime_core::BudgetNodeKind;

    let storage = LocalStorage::open_in_memory().unwrap();
    let proj = storage
        .create_project(CreateProjectInput {
            parent_project_id: None,
            title: "Project Budget".into(),
            icon: None,
            color: None,
            card_view_mode: None,
        })
        .unwrap();

    // 1. M:N relations: 1 object can have 2 parents AND 2 children while keeping strictly 1 project_id
    let make_note = |title: &str| CreateObjectInput {
        object_type: ObjectType::Note,
        title: title.into(),
        description: None,
        priority: None,
        accent_color: None,
        custom_icon: None,
        progress_pct: None,
        reminders: None,
        project_ids: None,
        tag_ids: None,
        parent_object_id: None,
        allow_empty_title: Some(true),
        metadata: None,
        status: None,
        deadline_ts: None,
        is_all_day: None,
        has_fixed_time: None,
        scheduled_start_ts: None,
        scheduled_end_ts: None,
        duration_min: None,
        energy_kind: None,
        energy_value: None,
        cost: None,
        rule_freq: None,
        target_duration_min: None,
        host_or_login: None,
        secret_payload: None,
        file_missing: None,
    };

    let center = storage.create_object(make_note("Center Note")).unwrap();
    let p1 = storage.create_object(make_note("Parent 1")).unwrap();
    let p2 = storage.create_object(make_note("Parent 2")).unwrap();
    let c1 = storage.create_object(make_note("Child 1")).unwrap();
    let c2 = storage.create_object(make_note("Child 2")).unwrap();

    storage.link_object_relation(&p1.id, &center.id).unwrap();
    storage.link_object_relation(&p2.id, &center.id).unwrap();
    storage.link_object_relation(&center.id, &c1.id).unwrap();
    storage.link_object_relation(&center.id, &c2.id).unwrap();

    let rels = storage.list_object_relations(&center.id).unwrap();
    assert_eq!(rels.parents.len(), 2);
    assert_eq!(rels.children.len(), 2);

    storage.unlink_object_relation(&p1.id, &center.id).unwrap();
    let rels_after = storage.list_object_relations(&center.id).unwrap();
    assert_eq!(rels_after.parents.len(), 1);
    assert_eq!(rels_after.parents[0].id, p2.id);

    // 2. Empty Transaction defaults to inbox and updates account + project income/expense in Budget
    let acc = storage
        .create_budget_node(CreateBudgetNodeInput {
            kind: BudgetNodeKind::Account,
            name: "Mono".into(),
            icon: Some("credit-card".into()),
            color: Some("#4B8BFF".into()),
            target_amount: None,
            planned_monthly: None,
            is_system: Some(false),
        })
        .unwrap();

    let mut tx_input = make_note("");
    tx_input.object_type = ObjectType::Transaction;
    let tx_obj = storage.create_object(tx_input).unwrap();
    assert_eq!(tx_obj.project_id, "inbox");
    assert!(tx_obj.transaction.is_some());
    assert_eq!(tx_obj.transaction.unwrap().amount, 0.0);

    // Move tx to project and set expense -1500
    storage.set_object_project(&tx_obj.id, Some(&proj.id)).unwrap();
    let updated_exp = storage
        .update_budget_transaction_fields(&tx_obj.id, &acc.id, -1500.0, None, Some(true))
        .unwrap();
    let exp_dto = updated_exp.transaction.unwrap();
    assert_eq!(exp_dto.direction, "expense");
    assert_eq!(exp_dto.amount, 1500.0);

    let ov1 = storage.get_budget_overview("UAH").unwrap();
    let ps1 = ov1
        .projects
        .iter()
        .find(|p| p.project_id == proj.id)
        .unwrap();
    assert_eq!(ps1.expense_actual, 1500.0);
    assert_eq!(ps1.income_actual, 0.0);

    // Change to income +4200
    let updated_inc = storage
        .update_budget_transaction_fields(&tx_obj.id, &acc.id, 4200.0, None, Some(true))
        .unwrap();
    let inc_dto = updated_inc.transaction.unwrap();
    assert_eq!(inc_dto.direction, "income");
    assert_eq!(inc_dto.amount, 4200.0);

    let ov2 = storage.get_budget_overview("UAH").unwrap();
    let ps2 = ov2
        .projects
        .iter()
        .find(|p| p.project_id == proj.id)
        .unwrap();
    assert_eq!(ps2.income_actual, 4200.0);
    assert_eq!(ps2.expense_actual, 0.0);
}

#[test]
fn test_list_all_object_relations_for_graph() {
    let storage = LocalStorage::open_in_memory().unwrap();
    let proj_a = storage
        .create_project(CreateProjectInput {
            parent_project_id: None,
            title: "Proj A".into(),
            icon: None,
            color: Some("#FF7A00".into()),
            card_view_mode: None,
        })
        .unwrap();
    let proj_b = storage
        .create_project(CreateProjectInput {
            parent_project_id: None,
            title: "Proj B".into(),
            icon: None,
            color: Some("#6BD968".into()),
            card_view_mode: None,
        })
        .unwrap();

    let make_obj = |title: &str, pid: &str| CreateObjectInput {
        object_type: ObjectType::Note,
        title: title.into(),
        description: None,
        priority: None,
        accent_color: None,
        custom_icon: None,
        progress_pct: None,
        reminders: None,
        project_ids: Some(vec![pid.into()]),
        tag_ids: None,
        parent_object_id: None,
        allow_empty_title: None,
        metadata: None,
        status: None,
        deadline_ts: None,
        is_all_day: None,
        has_fixed_time: None,
        scheduled_start_ts: None,
        scheduled_end_ts: None,
        duration_min: None,
        energy_kind: None,
        energy_value: None,
        cost: None,
        rule_freq: None,
        target_duration_min: None,
        host_or_login: None,
        secret_payload: None,
        file_missing: None,
    };

    let a1 = storage.create_object(make_obj("A1", &proj_a.id)).unwrap();
    let a2 = storage.create_object(make_obj("A2", &proj_a.id)).unwrap();
    let b1 = storage.create_object(make_obj("B1", &proj_b.id)).unwrap();
    let deleted = storage.create_object(make_obj("Deleted", &proj_b.id)).unwrap();

    storage.link_object_relation(&a1.id, &a2.id).unwrap();
    storage.link_object_relation(&a2.id, &b1.id).unwrap();
    storage.link_object_relation(&a1.id, &deleted.id).unwrap();

    storage.delete_object_from_device(&deleted.id).unwrap();

    let edges = storage.list_all_object_relations().unwrap();
    assert_eq!(edges.len(), 2);
    assert!(edges.iter().any(|e| e.parent_id == a1.id && e.child_id == a2.id));
    assert!(edges.iter().any(|e| e.parent_id == a2.id && e.child_id == b1.id));
    assert!(!edges.iter().any(|e| e.child_id == deleted.id || e.parent_id == deleted.id));
}

#[test]
fn test_wiki_mentions_semantic_edges_and_nfr_benchmarks() {
    use intime_scheduler::benchmarks::run_all_nfr_benchmarks;

    let mut storage = LocalStorage::open_in_memory().unwrap();
    storage.seed_demo_if_empty().unwrap();

    // 1. Auto-mention sync vs manual links
    let all = storage
        .list_objects(&intime_scheduler::storage::objects::ObjectQueryFilter::default())
        .unwrap();
    let note = all.iter().find(|o| o.object_type == ObjectType::Note).unwrap();
    let t1 = all.iter().find(|o| o.object_type == ObjectType::Task).unwrap();
    let t2 = all
        .iter()
        .find(|o| o.object_type == ObjectType::Task && o.id != t1.id)
        .unwrap();

    // Add t1 as manual, t2 as mention
    storage.link_object_relation(&note.id, &t1.id).unwrap();
    storage
        .sync_object_mentions(&note.id, &[t1.id.clone(), t2.id.clone()])
        .unwrap();
    let rel1 = storage.list_object_relations(&note.id).unwrap();
    assert!(rel1.children.iter().any(|c| c.id == t2.id));

    // Remove all mentions from text -> t2 (mention) removed, t1 (manual) stays!
    storage.sync_object_mentions(&note.id, &[]).unwrap();
    let rel2 = storage.list_object_relations(&note.id).unwrap();
    assert!(rel2.children.iter().any(|c| c.id == t1.id));
    assert!(!rel2.children.iter().any(|c| c.id == t2.id));

    // 2. Strict single-model (`gemini-embedding-2-preview`) invariant + batch overwrite + pin
    assert!(
        storage.list_semantic_edges(0.65).unwrap().is_empty(),
        "Objects without gemini-embedding-2-preview vectors must produce no fake semantic edges"
    );

    // Upserting a foreign-model vector must be rejected by upsert_object_embedding
    assert!(storage
        .upsert_object_embedding(&note.id, "local-semantic-768", &[1.0, 0.0, 0.0], "bad")
        .is_err());

    let mut vec_a = vec![0.0f64; 768];
    vec_a[0] = 0.9;
    vec_a[1] = 0.4;
    let mut vec_b = vec![0.0f64; 768];
    vec_b[0] = 0.88;
    vec_b[1] = 0.45;
    let mut vec_orth = vec![0.0f64; 768];
    vec_orth[10] = 1.0;

    let written = storage
        .upsert_object_embeddings_batch(&[
            intime_core::EmbeddingUpsertDto {
                object_id: note.id.clone(),
                model: intime_core::GEMINI_EMBEDDING_2_MODEL.to_string(),
                vector: vec_a,
                content_hash: "h1".into(),
            },
            intime_core::EmbeddingUpsertDto {
                object_id: t1.id.clone(),
                model: intime_core::GEMINI_EMBEDDING_2_MODEL.to_string(),
                vector: vec_b,
                content_hash: "h2".into(),
            },
            intime_core::EmbeddingUpsertDto {
                object_id: t2.id.clone(),
                model: intime_core::GEMINI_EMBEDDING_2_MODEL.to_string(),
                vector: vec_orth.clone(),
                content_hash: "h3".into(),
            },
            intime_core::EmbeddingUpsertDto {
                object_id: t2.id.clone(),
                model: "gemini-embedding-001".to_string(),
                vector: vec![1.0; 768],
                content_hash: "ignored".into(),
            },
        ])
        .unwrap();
    assert_eq!(written, 3);

    // Link note<->t1 manually, or wait — note<->t1 is already linked manually above!
    // Unlink note<->t1 briefly to verify semantic similarity discovery, OR compare t1<->t2!
    // Let's compare note<->t2 before/after: t2 is orthogonal so only note<->t1 (manual) exists, wait:
    // Let's make t2 aligned with t1 and verify t1<->t2 semantic edge, then overwrite t2 with orthogonal!
    storage.unlink_object_relation(&note.id, &t1.id).unwrap();

    let sem_edges = storage.list_semantic_edges(0.80).unwrap();
    assert_eq!(sem_edges.len(), 1);
    assert_eq!(sem_edges[0].model, intime_core::GEMINI_EMBEDDING_2_MODEL);
    assert!(
        (sem_edges[0].source_id == note.id && sem_edges[0].target_id == t1.id)
            || (sem_edges[0].source_id == t1.id && sem_edges[0].target_id == note.id)
    );
    let gravities = storage.list_project_gravities().unwrap();
    assert!(!gravities.is_empty());

    // Overwrite note's embedding with orthogonal vector (axis 20) -> old edge disappears
    let mut vec_new = vec![0.0f64; 768];
    vec_new[20] = 1.0;
    storage
        .upsert_object_embeddings_batch(&[intime_core::EmbeddingUpsertDto {
            object_id: note.id.clone(),
            model: intime_core::GEMINI_EMBEDDING_2_MODEL.to_string(),
            vector: vec_new.clone(),
            content_hash: "h1-updated".into(),
        }])
        .unwrap();
    assert!(
        storage.list_semantic_edges(0.80).unwrap().is_empty(),
        "Overwriting old embedding must replace vector and remove stale semantic edge"
    );

    // Re-align t2 with note's new vector, then pin it
    storage
        .upsert_object_embeddings_batch(&[intime_core::EmbeddingUpsertDto {
            object_id: t2.id.clone(),
            model: intime_core::GEMINI_EMBEDDING_2_MODEL.to_string(),
            vector: vec_new,
            content_hash: "h3-updated".into(),
        }])
        .unwrap();
    let sem_edges2 = storage.list_semantic_edges(0.80).unwrap();
    assert_eq!(sem_edges2.len(), 1);
    let first_sem = &sem_edges2[0];
    storage
        .pin_semantic_edge(&first_sem.source_id, &first_sem.target_id)
        .unwrap();
    let sem_after = storage.list_semantic_edges(0.80).unwrap();
    assert!(
        !sem_after.iter().any(|e| {
            (e.source_id == first_sem.source_id && e.target_id == first_sem.target_id)
                || (e.source_id == first_sem.target_id && e.target_id == first_sem.source_id)
        }),
        "Pinned semantic edge should graduate to explicit structural relation"
    );

    // 3. NFR Benchmarks smoke check
    let suite = run_all_nfr_benchmarks().unwrap();
    assert_eq!(suite.csp_rows.len(), 3);
    assert!(suite.csp_rows.iter().all(|r| r.hard_collisions == 0));
    assert!(!suite.sqlite_rows.is_empty());
}

#[test]
fn test_project_schedule_persistence_clear_and_oplog() {
    use intime_core::ProjectSchedule;
    use intime_scheduler::storage::projects::UpdateProjectInput;

    let storage = LocalStorage::open_in_memory().unwrap();
    let project = storage
        .create_project(CreateProjectInput {
            parent_project_id: None,
            title: "Shift Project".into(),
            icon: None,
            color: None,
            card_view_mode: None,
        })
        .unwrap();
    assert!(project.schedule.is_none());

    // 1. Deserialize UpdateProjectInput with cycle schedule and persist
    let set_json = serde_json::json!({
        "id": project.id,
        "schedule": {
            "mode": "cycle",
            "workDays": 5,
            "offDays": 2,
            "anchorDate": "2026-04-06",
            "startMin": 540,
            "endMin": 1020
        }
    });
    let set_input: UpdateProjectInput = serde_json::from_value(set_json).unwrap();
    storage.update_project(set_input).unwrap();

    let fetched = storage.get_project(&project.id).unwrap();
    assert!(matches!(
        fetched.schedule,
        Some(ProjectSchedule::Cycle {
            work_days: 5,
            off_days: 2,
            start_min: 540,
            end_min: 1020,
            ..
        })
    ));

    // 2. Assert sync_oplog recorded UPDATE on projects with schedule_json
    let oplog = storage.fetch_unsynced_oplog(50).unwrap();
    assert!(
        oplog.iter().any(|entry| {
            entry.entity_table == "projects"
                && entry.entity_id == project.id
                && entry.op_type == "UPDATE"
                && entry.payload_json.contains("schedule_json")
        }),
        "Expected projects UPDATE oplog entry containing schedule_json"
    );

    // 3. Omitting schedule field in JSON must preserve existing schedule
    let rename_json = serde_json::json!({
        "id": project.id,
        "title": "Renamed Shift Project"
    });
    let rename_input: UpdateProjectInput = serde_json::from_value(rename_json).unwrap();
    let renamed = storage.update_project(rename_input).unwrap();
    assert_eq!(renamed.title, "Renamed Shift Project");
    assert!(
        renamed.schedule.is_some(),
        "Omitting schedule must preserve existing project schedule"
    );

    // 4. Explicit `"schedule": null` in JSON must clear schedule_json in SQLite
    let clear_json = serde_json::json!({
        "id": project.id,
        "schedule": null
    });
    let clear_input: UpdateProjectInput = serde_json::from_value(clear_json).unwrap();
    let cleared = storage.update_project(clear_input).unwrap();
    assert!(
        cleared.schedule.is_none(),
        "Explicit schedule: null must clear project schedule"
    );
    assert!(storage.get_project(&project.id).unwrap().schedule.is_none());
}
