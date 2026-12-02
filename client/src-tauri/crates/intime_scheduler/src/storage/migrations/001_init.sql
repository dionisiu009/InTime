-- Схема локальної БД InTime (9 сутностей + журнал синхронізації sync_oplog + тригери)
CREATE TABLE IF NOT EXISTS users (
    id TEXT PRIMARY KEY,
    sleep_windows_json TEXT NOT NULL DEFAULT '[]',
    circadian_profile_json TEXT NOT NULL DEFAULT '[]',
    w_min REAL NOT NULL DEFAULT 0.35,
    b_avail REAL NOT NULL DEFAULT 0.0
);

CREATE TABLE IF NOT EXISTS goals (
    id TEXT PRIMARY KEY,
    user_id TEXT NOT NULL,
    title TEXT NOT NULL,
    priority_w REAL NOT NULL,
    target_ts INTEGER,
    embedding_json TEXT NOT NULL DEFAULT '[]'
);

CREATE TABLE IF NOT EXISTS tasks (
    id TEXT PRIMARY KEY,
    user_id TEXT NOT NULL,
    title TEXT NOT NULL,
    category TEXT NOT NULL,
    t_plan INTEGER NOT NULL,
    t_adj INTEGER NOT NULL DEFAULT 0,
    deadline_ts INTEGER,
    c_cog REAL NOT NULL DEFAULT 0.5,
    cost REAL NOT NULL DEFAULT 0.0,
    status TEXT NOT NULL DEFAULT 'Active',
    priority_w REAL NOT NULL DEFAULT 0.0,
    semantic_score REAL NOT NULL DEFAULT 0.5,
    financial_ok INTEGER NOT NULL DEFAULT 1,
    splittable INTEGER NOT NULL DEFAULT 1,
    culling_reason TEXT
);

CREATE TABLE IF NOT EXISTS habits (
    id TEXT PRIMARY KEY,
    user_id TEXT NOT NULL,
    title TEXT NOT NULL,
    rule_freq TEXT NOT NULL,
    t_early INTEGER NOT NULL,
    t_late INTEGER NOT NULL,
    duration INTEGER NOT NULL,
    streak INTEGER NOT NULL DEFAULT 0,
    is_rigid INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS schedule_slots (
    id TEXT PRIMARY KEY,
    user_id TEXT NOT NULL,
    start_minute INTEGER NOT NULL,
    end_minute INTEGER NOT NULL,
    slot_type TEXT NOT NULL,
    ref_id TEXT,
    title TEXT NOT NULL DEFAULT '',
    is_hard INTEGER NOT NULL DEFAULT 0,
    buf_after INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS pomodoro_sessions (
    id TEXT PRIMARY KEY,
    task_id TEXT NOT NULL,
    category TEXT NOT NULL,
    t_planned REAL NOT NULL,
    t_actual REAL NOT NULL,
    interruptions INTEGER NOT NULL DEFAULT 0,
    ended_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS budget_entries (
    id TEXT PRIMARY KEY,
    user_id TEXT NOT NULL,
    op_type TEXT NOT NULL,
    amount REAL NOT NULL,
    category TEXT NOT NULL,
    limit_cat REAL NOT NULL DEFAULT 0.0,
    period TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS notes (
    id TEXT PRIMARY KEY,
    user_id TEXT NOT NULL,
    title TEXT NOT NULL,
    doc_tree TEXT NOT NULL,
    tags_json TEXT NOT NULL DEFAULT '[]',
    crdt_ver TEXT NOT NULL DEFAULT ''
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
    entity_type TEXT NOT NULL,
    entity_id TEXT NOT NULL,
    op_type TEXT NOT NULL,
    payload_json TEXT NOT NULL,
    hlc_ts TEXT NOT NULL,
    is_synced INTEGER NOT NULL DEFAULT 0
);

CREATE INDEX IF NOT EXISTS idx_tasks_status_priority ON tasks(user_id, status, priority_w DESC, deadline_ts ASC);
CREATE INDEX IF NOT EXISTS idx_slots_time_window ON schedule_slots(user_id, start_minute, end_minute, is_hard);
CREATE INDEX IF NOT EXISTS idx_pomodoro_category_stats ON pomodoro_sessions(task_id, ended_at DESC);
CREATE INDEX IF NOT EXISTS idx_graph_adjacency ON graph_edges(source_id, target_id, relation_type);
CREATE INDEX IF NOT EXISTS idx_oplog_unsynced ON sync_oplog(is_synced, seq_id);

-- Тригери автоматичної фіксації мутацій у журналі sync_oplog
CREATE TRIGGER IF NOT EXISTS trg_tasks_insert AFTER INSERT ON tasks
BEGIN
    INSERT INTO sync_oplog(entity_type, entity_id, op_type, payload_json, hlc_ts, is_synced)
    VALUES (
        'task',
        NEW.id,
        'INSERT',
        json_object('title', NEW.title, 'category', NEW.category, 'status', NEW.status, 'priority_w', NEW.priority_w),
        strftime('%Y-%m-%dT%H:%M:%fZ', 'now') || '#0001',
        0
    );
END;

CREATE TRIGGER IF NOT EXISTS trg_tasks_update AFTER UPDATE ON tasks
BEGIN
    INSERT INTO sync_oplog(entity_type, entity_id, op_type, payload_json, hlc_ts, is_synced)
    VALUES (
        'task',
        NEW.id,
        'UPDATE',
        json_object('title', NEW.title, 'status', NEW.status, 'priority_w', NEW.priority_w, 't_adj', NEW.t_adj),
        strftime('%Y-%m-%dT%H:%M:%fZ', 'now') || '#0002',
        0
    );
END;

CREATE TRIGGER IF NOT EXISTS trg_tasks_delete AFTER DELETE ON tasks
BEGIN
    INSERT INTO sync_oplog(entity_type, entity_id, op_type, payload_json, hlc_ts, is_synced)
    VALUES (
        'task',
        OLD.id,
        'DELETE',
        json_object('id', OLD.id),
        strftime('%Y-%m-%dT%H:%M:%fZ', 'now') || '#0003',
        0
    );
END;

CREATE TRIGGER IF NOT EXISTS trg_slots_insert AFTER INSERT ON schedule_slots
BEGIN
    INSERT INTO sync_oplog(entity_type, entity_id, op_type, payload_json, hlc_ts, is_synced)
    VALUES (
        'schedule_slot',
        NEW.id,
        'INSERT',
        json_object('start_minute', NEW.start_minute, 'end_minute', NEW.end_minute, 'slot_type', NEW.slot_type, 'is_hard', NEW.is_hard),
        strftime('%Y-%m-%dT%H:%M:%fZ', 'now') || '#0001',
        0
    );
END;

CREATE TRIGGER IF NOT EXISTS trg_notes_insert AFTER INSERT ON notes
BEGIN
    INSERT INTO sync_oplog(entity_type, entity_id, op_type, payload_json, hlc_ts, is_synced)
    VALUES (
        'note',
        NEW.id,
        'INSERT',
        json_object('title', NEW.title, 'crdt_ver', NEW.crdt_ver),
        strftime('%Y-%m-%dT%H:%M:%fZ', 'now') || '#0001',
        0
    );
END;

CREATE TRIGGER IF NOT EXISTS trg_budget_insert AFTER INSERT ON budget_entries
BEGIN
    INSERT INTO sync_oplog(entity_type, entity_id, op_type, payload_json, hlc_ts, is_synced)
    VALUES (
        'budget_entry',
        NEW.id,
        'INSERT',
        json_object('op_type', NEW.op_type, 'amount', NEW.amount, 'category', NEW.category),
        strftime('%Y-%m-%dT%H:%M:%fZ', 'now') || '#0001',
        0
    );
END;
