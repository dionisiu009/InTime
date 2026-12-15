-- InTime SQLite v2 Schema (Section 8.2 + FTS5 + sync_oplog triggers)
-- All system statuses, object types, and sections use immutable technical keys.

CREATE TABLE IF NOT EXISTS objects (
    id TEXT PRIMARY KEY,
    type TEXT NOT NULL,
    title TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    priority INTEGER NOT NULL DEFAULT 0,
    accent_color TEXT,
    custom_icon TEXT,
    progress_pct REAL,
    reminders_json TEXT NOT NULL DEFAULT '[]',
    created_by TEXT NOT NULL DEFAULT 'local',
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    deleted_at INTEGER,
    created_platform TEXT NOT NULL DEFAULT 'linux',
    file_id TEXT,
    parent_object_id TEXT REFERENCES objects(id) ON DELETE SET NULL,
    project_id TEXT NOT NULL DEFAULT 'inbox',
    global_status TEXT NOT NULL DEFAULT 'active',
    metadata_json TEXT NOT NULL DEFAULT '{}'
);

CREATE TABLE IF NOT EXISTS projects (
    id TEXT PRIMARY KEY,
    parent_project_id TEXT REFERENCES projects(id) ON DELETE SET NULL,
    title TEXT NOT NULL,
    icon TEXT,
    color TEXT,
    card_view_mode TEXT NOT NULL DEFAULT 'medium',
    show_details INTEGER NOT NULL DEFAULT 1,
    sort_order INTEGER NOT NULL DEFAULT 0,
    schedule_json TEXT,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    deleted_at INTEGER
);

CREATE TABLE IF NOT EXISTS project_objects (
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    object_id TEXT NOT NULL REFERENCES objects(id) ON DELETE CASCADE,
    sort_order TEXT NOT NULL DEFAULT '0|hzzzzz:',
    link_status TEXT NOT NULL DEFAULT 'active',
    trashed_at INTEGER,
    PRIMARY KEY (project_id, object_id)
);

CREATE TABLE IF NOT EXISTS object_relations (
    parent_id TEXT NOT NULL REFERENCES objects(id) ON DELETE CASCADE,
    child_id TEXT NOT NULL REFERENCES objects(id) ON DELETE CASCADE,
    created_at INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (parent_id, child_id)
);
CREATE INDEX IF NOT EXISTS idx_obj_rel_parent ON object_relations(parent_id);
CREATE INDEX IF NOT EXISTS idx_obj_rel_child ON object_relations(child_id);

CREATE TABLE IF NOT EXISTS tasks_ext (
    object_id TEXT PRIMARY KEY REFERENCES objects(id) ON DELETE CASCADE,
    status TEXT NOT NULL DEFAULT 'todo',
    schedule_state TEXT NOT NULL DEFAULT 'unscheduled',
    deadline_ts INTEGER,
    is_all_day INTEGER NOT NULL DEFAULT 0,
    has_fixed_time INTEGER NOT NULL DEFAULT 0,
    scheduled_start_ts INTEGER,
    scheduled_end_ts INTEGER,
    duration_min INTEGER,
    energy_kind TEXT NOT NULL DEFAULT 'neutral',
    energy_value INTEGER NOT NULL DEFAULT 0,
    cost REAL NOT NULL DEFAULT 0.0,
    priority_w REAL NOT NULL DEFAULT 0.0,
    parent_task_id TEXT REFERENCES objects(id) ON DELETE SET NULL
);

CREATE TABLE IF NOT EXISTS habits_ext (
    object_id TEXT PRIMARY KEY REFERENCES objects(id) ON DELETE CASCADE,
    rule_freq TEXT NOT NULL DEFAULT 'daily',
    current_streak INTEGER NOT NULL DEFAULT 0,
    best_streak INTEGER NOT NULL DEFAULT 0,
    week_log_json TEXT NOT NULL DEFAULT '[false,false,false,false,false,false,false]',
    target_duration_min INTEGER NOT NULL DEFAULT 15
);

CREATE TABLE IF NOT EXISTS pomodoro_sessions (
    id TEXT PRIMARY KEY,
    task_object_id TEXT REFERENCES objects(id) ON DELETE SET NULL,
    t_planned REAL NOT NULL,
    t_actual REAL NOT NULL,
    interruptions INTEGER NOT NULL DEFAULT 0,
    ended_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS budget_nodes (
    id TEXT PRIMARY KEY,
    kind TEXT NOT NULL,
    name TEXT NOT NULL,
    icon TEXT,
    color TEXT,
    target_amount REAL NOT NULL DEFAULT 0.0,
    planned_monthly REAL NOT NULL DEFAULT 0.0,
    is_system INTEGER NOT NULL DEFAULT 0,
    sort_order INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS budget_transactions (
    object_id TEXT PRIMARY KEY REFERENCES objects(id) ON DELETE CASCADE,
    from_node_id TEXT NOT NULL REFERENCES budget_nodes(id) ON DELETE CASCADE,
    to_node_id TEXT NOT NULL REFERENCES budget_nodes(id) ON DELETE CASCADE,
    amount REAL NOT NULL,
    currency TEXT NOT NULL DEFAULT 'UAH',
    is_planned INTEGER NOT NULL DEFAULT 0,
    planned_date INTEGER,
    counterparty_name TEXT,
    tx_date INTEGER NOT NULL,
    confirmed INTEGER NOT NULL DEFAULT 1
);

CREATE TABLE IF NOT EXISTS secrets_ext (
    object_id TEXT PRIMARY KEY REFERENCES objects(id) ON DELETE CASCADE,
    encrypted_payload TEXT NOT NULL DEFAULT '',
    require_biometrics INTEGER NOT NULL DEFAULT 1,
    sync_to_cloud INTEGER NOT NULL DEFAULT 0,
    rotation_date INTEGER,
    next_check_date INTEGER
);

CREATE TABLE IF NOT EXISTS tags (
    id TEXT PRIMARY KEY,
    parent_tag_id TEXT REFERENCES tags(id) ON DELETE SET NULL,
    name TEXT NOT NULL,
    icon TEXT,
    color TEXT
);

CREATE TABLE IF NOT EXISTS object_tags (
    object_id TEXT NOT NULL REFERENCES objects(id) ON DELETE CASCADE,
    tag_id TEXT NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
    PRIMARY KEY (object_id, tag_id)
);

CREATE TABLE IF NOT EXISTS collections (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    icon TEXT,
    color TEXT,
    filter_ast_json TEXT NOT NULL DEFAULT '{}',
    sort_config_json TEXT NOT NULL DEFAULT '{}'
);

CREATE TABLE IF NOT EXISTS pinned_items (
    id TEXT PRIMARY KEY,
    entity_type TEXT NOT NULL,
    entity_id TEXT NOT NULL,
    sort_order INTEGER NOT NULL DEFAULT 0,
    UNIQUE(entity_type, entity_id)
);

CREATE TABLE IF NOT EXISTS tool_configs (
    tool_id TEXT PRIMARY KEY,
    icon TEXT NOT NULL,
    color TEXT NOT NULL,
    sort_order INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS bottom_bar_items (
    slot_index INTEGER PRIMARY KEY,
    entity_type TEXT NOT NULL,
    entity_id TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS files (
    id TEXT PRIMARY KEY,
    blake3_hash TEXT NOT NULL DEFAULT '',
    original_name TEXT NOT NULL,
    ext TEXT NOT NULL DEFAULT '',
    size_bytes INTEGER NOT NULL DEFAULT 0,
    s3_key TEXT
);

CREATE TABLE IF NOT EXISTS local_cache (
    file_id TEXT PRIMARY KEY REFERENCES files(id) ON DELETE CASCADE,
    local_path TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'ready',
    last_accessed_at INTEGER NOT NULL DEFAULT 0,
    access_count INTEGER NOT NULL DEFAULT 0,
    is_pinned INTEGER NOT NULL DEFAULT 0,
    relevance_score REAL NOT NULL DEFAULT 0.0
);

CREATE TABLE IF NOT EXISTS comments (
    id TEXT PRIMARY KEY,
    object_id TEXT NOT NULL REFERENCES objects(id) ON DELETE CASCADE,
    author_id TEXT NOT NULL,
    body TEXT NOT NULL,
    created_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS comment_reads (
    comment_id TEXT NOT NULL REFERENCES comments(id) ON DELETE CASCADE,
    user_id TEXT NOT NULL,
    read_at INTEGER NOT NULL,
    PRIMARY KEY (comment_id, user_id)
);

CREATE TABLE IF NOT EXISTS buffer_items (
    id TEXT PRIMARY KEY,
    object_id TEXT NOT NULL REFERENCES objects(id) ON DELETE CASCADE,
    source_project_id TEXT REFERENCES projects(id) ON DELETE SET NULL,
    operation TEXT NOT NULL,
    created_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS schedule_slots (
    id TEXT PRIMARY KEY,
    start_minute INTEGER NOT NULL,
    end_minute INTEGER NOT NULL,
    slot_type TEXT NOT NULL,
    ref_id TEXT,
    title TEXT NOT NULL DEFAULT '',
    is_hard INTEGER NOT NULL DEFAULT 0,
    buffer_after_minutes INTEGER NOT NULL DEFAULT 0,
    energy_kind TEXT NOT NULL DEFAULT 'neutral',
    energy_delta INTEGER NOT NULL DEFAULT 0,
    project_id TEXT,
    parent_object_id TEXT
);

CREATE TABLE IF NOT EXISTS graph_edges (
    source_id TEXT NOT NULL,
    target_id TEXT NOT NULL,
    relation_type TEXT NOT NULL,
    w_sem REAL NOT NULL DEFAULT 0.0,
    PRIMARY KEY (source_id, target_id, relation_type)
);

CREATE TABLE IF NOT EXISTS sync_oplog (
    seq_id INTEGER PRIMARY KEY AUTOINCREMENT,
    hlc_ts TEXT NOT NULL,
    entity_table TEXT NOT NULL,
    entity_id TEXT NOT NULL,
    op_type TEXT NOT NULL,
    payload_json TEXT NOT NULL,
    is_synced INTEGER NOT NULL DEFAULT 0
);

-- Indexes
CREATE INDEX IF NOT EXISTS idx_objects_type ON objects(type, deleted_at, updated_at DESC);
CREATE INDEX IF NOT EXISTS idx_project_objects_status ON project_objects(project_id, link_status, sort_order);
CREATE INDEX IF NOT EXISTS idx_project_objects_obj ON project_objects(object_id, link_status);
CREATE INDEX IF NOT EXISTS idx_tasks_status_deadline ON tasks_ext(status, deadline_ts);
CREATE INDEX IF NOT EXISTS idx_budget_tx_nodes ON budget_transactions(from_node_id, to_node_id, tx_date DESC);
CREATE INDEX IF NOT EXISTS idx_comments_obj ON comments(object_id, created_at ASC);
CREATE INDEX IF NOT EXISTS idx_oplog_unsynced ON sync_oplog(is_synced, seq_id);

-- Full-text search index (FTS5)
CREATE VIRTUAL TABLE IF NOT EXISTS objects_fts USING fts5(
    title,
    description,
    content='objects',
    content_rowid='rowid'
);

CREATE TRIGGER IF NOT EXISTS trg_objects_fts_insert AFTER INSERT ON objects
BEGIN
    INSERT INTO objects_fts(rowid, title, description)
    VALUES (NEW.rowid, NEW.title, NEW.description);
END;

CREATE TRIGGER IF NOT EXISTS trg_objects_fts_update AFTER UPDATE ON objects
BEGIN
    INSERT INTO objects_fts(objects_fts, rowid, title, description)
    VALUES ('delete', OLD.rowid, OLD.title, OLD.description);
    INSERT INTO objects_fts(rowid, title, description)
    VALUES (NEW.rowid, NEW.title, NEW.description);
END;

CREATE TRIGGER IF NOT EXISTS trg_objects_fts_delete AFTER DELETE ON objects
BEGIN
    INSERT INTO objects_fts(objects_fts, rowid, title, description)
    VALUES ('delete', OLD.rowid, OLD.title, OLD.description);
END;

-- sync_oplog triggers (storing only technical keys, zero localized UI strings)
CREATE TRIGGER IF NOT EXISTS trg_objects_oplog_insert AFTER INSERT ON objects
BEGIN
    INSERT INTO sync_oplog(hlc_ts, entity_table, entity_id, op_type, payload_json, is_synced)
    VALUES (
        strftime('%Y-%m-%dT%H:%M:%fZ', 'now') || '#0001',
        'objects',
        NEW.id,
        'INSERT',
        json_object('type', NEW.type, 'title', NEW.title, 'priority', NEW.priority, 'updated_at', NEW.updated_at),
        0
    );
END;

CREATE TRIGGER IF NOT EXISTS trg_objects_oplog_update AFTER UPDATE ON objects
BEGIN
    INSERT INTO sync_oplog(hlc_ts, entity_table, entity_id, op_type, payload_json, is_synced)
    VALUES (
        strftime('%Y-%m-%dT%H:%M:%fZ', 'now') || '#0002',
        'objects',
        NEW.id,
        'UPDATE',
        json_object('title', NEW.title, 'priority', NEW.priority, 'updated_at', NEW.updated_at, 'deleted_at', NEW.deleted_at),
        0
    );
END;

CREATE TRIGGER IF NOT EXISTS trg_objects_oplog_delete AFTER DELETE ON objects
BEGIN
    INSERT INTO sync_oplog(hlc_ts, entity_table, entity_id, op_type, payload_json, is_synced)
    VALUES (
        strftime('%Y-%m-%dT%H:%M:%fZ', 'now') || '#0003',
        'objects',
        OLD.id,
        'DELETE',
        json_object('id', OLD.id),
        0
    );
END;

CREATE TRIGGER IF NOT EXISTS trg_projects_oplog_insert AFTER INSERT ON projects
BEGIN
    INSERT INTO sync_oplog(hlc_ts, entity_table, entity_id, op_type, payload_json, is_synced)
    VALUES (
        strftime('%Y-%m-%dT%H:%M:%fZ', 'now') || '#0001',
        'projects',
        NEW.id,
        'INSERT',
        json_object('title', NEW.title, 'parent_project_id', NEW.parent_project_id),
        0
    );
END;

CREATE TRIGGER IF NOT EXISTS trg_project_objects_oplog_insert AFTER INSERT ON project_objects
BEGIN
    INSERT INTO sync_oplog(hlc_ts, entity_table, entity_id, op_type, payload_json, is_synced)
    VALUES (
        strftime('%Y-%m-%dT%H:%M:%fZ', 'now') || '#0001',
        'project_objects',
        NEW.project_id || ':' || NEW.object_id,
        'INSERT',
        json_object('project_id', NEW.project_id, 'object_id', NEW.object_id, 'link_status', NEW.link_status),
        0
    );
END;

CREATE TRIGGER IF NOT EXISTS trg_project_objects_oplog_update AFTER UPDATE ON project_objects
BEGIN
    INSERT INTO sync_oplog(hlc_ts, entity_table, entity_id, op_type, payload_json, is_synced)
    VALUES (
        strftime('%Y-%m-%dT%H:%M:%fZ', 'now') || '#0002',
        'project_objects',
        NEW.project_id || ':' || NEW.object_id,
        'UPDATE',
        json_object('project_id', NEW.project_id, 'object_id', NEW.object_id, 'link_status', NEW.link_status),
        0
    );
END;

CREATE TRIGGER IF NOT EXISTS trg_tasks_ext_oplog_update AFTER UPDATE ON tasks_ext
BEGIN
    INSERT INTO sync_oplog(hlc_ts, entity_table, entity_id, op_type, payload_json, is_synced)
    VALUES (
        strftime('%Y-%m-%dT%H:%M:%fZ', 'now') || '#0002',
        'tasks_ext',
        NEW.object_id,
        'UPDATE',
        json_object('status', NEW.status, 'schedule_state', NEW.schedule_state, 'energy_kind', NEW.energy_kind),
        0
    );
END;

CREATE TRIGGER IF NOT EXISTS trg_budget_tx_oplog_insert AFTER INSERT ON budget_transactions
BEGIN
    INSERT INTO sync_oplog(hlc_ts, entity_table, entity_id, op_type, payload_json, is_synced)
    VALUES (
        strftime('%Y-%m-%dT%H:%M:%fZ', 'now') || '#0001',
        'budget_transactions',
        NEW.object_id,
        'INSERT',
        json_object('from_node_id', NEW.from_node_id, 'to_node_id', NEW.to_node_id, 'amount', NEW.amount, 'is_planned', NEW.is_planned),
        0
    );
END;
