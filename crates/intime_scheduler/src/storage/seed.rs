use intime_core::{
    AppError, BufferOperation, BudgetNodeKind, CardViewMode, EnergyKind, ObjectType,
    PinnedEntityType, ReminderInfo, TaskStatus,
};
use rusqlite::params;
use serde_json::json;

use super::budget::{CreateBudgetNodeInput, CreateBudgetTxInput};
use super::meta::CreateTagInput;
use super::objects::CreateObjectInput;
use super::projects::CreateProjectInput;
use super::{map_sql_err, new_uuid, now_unix_ts, LocalStorage};

impl LocalStorage {
    pub fn seed_demo_if_empty(&mut self) -> Result<bool, AppError> {
        if !self.is_empty()? {
            return Ok(false);
        }
        self.populate_demo_data()?;
        Ok(true)
    }

    pub fn reset_and_seed_demo(&mut self) -> Result<(), AppError> {
        self.conn
            .execute_batch(
                "DELETE FROM buffer_items;
                 DELETE FROM pinned_items;
                 DELETE FROM bottom_bar_items;
                 DELETE FROM tool_configs;
                 DELETE FROM comment_reads;
                 DELETE FROM comments;
                 DELETE FROM pomodoro_sessions;
                 DELETE FROM schedule_slots;
                 DELETE FROM budget_transactions;
                 DELETE FROM budget_nodes;
                 DELETE FROM object_tags;
                 DELETE FROM object_relations;
                 DELETE FROM graph_edges;
                 DELETE FROM tags;
                 DELETE FROM collections;
                 DELETE FROM project_objects;
                 DELETE FROM projects;
                 DELETE FROM objects;",
            )
            .map_err(map_sql_err)?;
        self.ensure_default_nav_configs()?;
        self.populate_demo_data()
    }

    fn populate_demo_data(&mut self) -> Result<(), AppError> {
        let now = now_unix_ts();
        let day_start = now - (now % 86_400);
        let hour = 3_600i64;
        let day = 86_400i64;

        // 1. Ієрархічні теги
        let tag_work = self.create_tag(CreateTagInput {
            parent_tag_id: None,
            name: "Робота".into(),
            icon: Some("briefcase".into()),
            color: Some("#4B8BFF".into()),
        })?;
        let tag_rust = self.create_tag(CreateTagInput {
            parent_tag_id: Some(tag_work.id.clone()),
            name: "Rust".into(),
            icon: Some("code-2".into()),
            color: Some("#FF7A00".into()),
        })?;
        let tag_health = self.create_tag(CreateTagInput {
            parent_tag_id: None,
            name: "Здоров'я".into(),
            icon: Some("heart".into()),
            color: Some("#6BD968".into()),
        })?;
        let tag_finance = self.create_tag(CreateTagInput {
            parent_tag_id: None,
            name: "Фінанси".into(),
            icon: Some("wallet".into()),
            color: Some("#F5B731".into()),
        })?;
        let tag_security = self.create_tag(CreateTagInput {
            parent_tag_id: None,
            name: "Безпека".into(),
            icon: Some("shield".into()),
            color: Some("#A78BFA".into()),
        })?;

        // 2. Проекти (включно з вкладеним підпроектом)
        let proj_intime = self.create_project(CreateProjectInput {
            parent_project_id: None,
            title: "InTime MVP".into(),
            icon: Some("zap".into()),
            color: Some("#FF7A00".into()),
            card_view_mode: Some(CardViewMode::Medium),
        })?;
        let proj_design = self.create_project(CreateProjectInput {
            parent_project_id: Some(proj_intime.id.clone()),
            title: "Дизайн-система AMOLED".into(),
            icon: Some("palette".into()),
            color: Some("#A78BFA".into()),
            card_view_mode: Some(CardViewMode::Medium),
        })?;
        let proj_life = self.create_project(CreateProjectInput {
            parent_project_id: None,
            title: "Особисте та розвиток".into(),
            icon: Some("sparkles".into()),
            color: Some("#6BD968".into()),
            card_view_mode: Some(CardViewMode::Large),
        })?;

        // 3. Бюджет CoinKeeper
        let inc_salary = self.create_budget_node(CreateBudgetNodeInput {
            kind: BudgetNodeKind::Income,
            name: "Зарплата".into(),
            icon: Some("banknote".into()),
            color: Some("#6BD968".into()),
            target_amount: None,
            planned_monthly: Some(45_000.0),
            is_system: Some(false),
        })?;
        let inc_freelance = self.create_budget_node(CreateBudgetNodeInput {
            kind: BudgetNodeKind::Income,
            name: "Фриланс".into(),
            icon: Some("laptop".into()),
            color: Some("#38BDF8".into()),
            target_amount: None,
            planned_monthly: Some(15_000.0),
            is_system: Some(false),
        })?;
        let _inc_borrow = self.create_budget_node(CreateBudgetNodeInput {
            kind: BudgetNodeKind::DebtIn,
            name: "debt_in".into(),
            icon: Some("hand-coins".into()),
            color: Some("#F5B731".into()),
            target_amount: None,
            planned_monthly: Some(0.0),
            is_system: Some(true),
        })?;

        let acc_card = self.create_budget_node(CreateBudgetNodeInput {
            kind: BudgetNodeKind::Account,
            name: "Картка Моно".into(),
            icon: Some("credit-card".into()),
            color: Some("#4B8BFF".into()),
            target_amount: None,
            planned_monthly: None,
            is_system: Some(false),
        })?;
        let acc_cash = self.create_budget_node(CreateBudgetNodeInput {
            kind: BudgetNodeKind::Account,
            name: "Готівка".into(),
            icon: Some("wallet".into()),
            color: Some("#6BD968".into()),
            target_amount: None,
            planned_monthly: None,
            is_system: Some(false),
        })?;
        let goal_mac = self.create_budget_node(CreateBudgetNodeInput {
            kind: BudgetNodeKind::Goal,
            name: "Домашній сервер".into(),
            icon: Some("server".into()),
            color: Some("#FF7A00".into()),
            target_amount: Some(25_000.0),
            planned_monthly: Some(5_000.0),
            is_system: Some(false),
        })?;

        let exp_food = self.create_budget_node(CreateBudgetNodeInput {
            kind: BudgetNodeKind::Expense,
            name: "Продукти".into(),
            icon: Some("shopping-cart".into()),
            color: Some("#EF4444".into()),
            target_amount: None,
            planned_monthly: Some(12_000.0),
            is_system: Some(false),
        })?;
        let exp_coffee = self.create_budget_node(CreateBudgetNodeInput {
            kind: BudgetNodeKind::Expense,
            name: "Кава та обіди".into(),
            icon: Some("coffee".into()),
            color: Some("#F5B731".into()),
            target_amount: None,
            planned_monthly: Some(3_500.0),
            is_system: Some(false),
        })?;
        let exp_tech = self.create_budget_node(CreateBudgetNodeInput {
            kind: BudgetNodeKind::Expense,
            name: "Хмара й техніка".into(),
            icon: Some("cpu".into()),
            color: Some("#A78BFA".into()),
            target_amount: None,
            planned_monthly: Some(4_000.0),
            is_system: Some(false),
        })?;
        let _exp_lend = self.create_budget_node(CreateBudgetNodeInput {
            kind: BudgetNodeKind::DebtOut,
            name: "debt_out".into(),
            icon: Some("arrow-up-right".into()),
            color: Some("#EF4444".into()),
            target_amount: None,
            planned_monthly: Some(0.0),
            is_system: Some(true),
        })?;

        // Демо-транзакції
        self.create_budget_transaction(CreateBudgetTxInput {
            from_node_id: inc_salary.id.clone(),
            to_node_id: acc_card.id.clone(),
            amount: 42_000.0,
            currency: Some("UAH".into()),
            is_planned: Some(false),
            planned_date: None,
            counterparty_name: None,
            tx_date: Some(now - 3 * day),
            comment: Some("Щомісячна зарплата".into()),
            tag_ids: Some(vec![tag_finance.id.clone()]),
            project_ids: Some(vec![proj_life.id.clone()]),
        })?;
        self.create_budget_transaction(CreateBudgetTxInput {
            from_node_id: inc_freelance.id.clone(),
            to_node_id: acc_cash.id.clone(),
            amount: 8_500.0,
            currency: Some("UAH".into()),
            is_planned: Some(false),
            planned_date: None,
            counterparty_name: None,
            tx_date: Some(now - 2 * day),
            comment: Some("Консультація з Rust".into()),
            tag_ids: Some(vec![tag_finance.id.clone(), tag_rust.id.clone()]),
            project_ids: Some(vec![proj_intime.id.clone()]),
        })?;
        self.create_budget_transaction(CreateBudgetTxInput {
            from_node_id: acc_card.id.clone(),
            to_node_id: goal_mac.id.clone(),
            amount: 10_000.0,
            currency: Some("UAH".into()),
            is_planned: Some(false),
            planned_date: None,
            counterparty_name: None,
            tx_date: Some(now - day),
            comment: Some("Накопичення на вузол Iroh + Garage S3".into()),
            tag_ids: Some(vec![tag_finance.id.clone()]),
            project_ids: Some(vec![proj_intime.id.clone()]),
        })?;
        self.create_budget_transaction(CreateBudgetTxInput {
            from_node_id: acc_card.id.clone(),
            to_node_id: exp_food.id.clone(),
            amount: 2_340.0,
            currency: Some("UAH".into()),
            is_planned: Some(false),
            planned_date: None,
            counterparty_name: None,
            tx_date: Some(now - 5 * hour),
            comment: Some("Закупівля продуктів на тиждень".into()),
            tag_ids: Some(vec![tag_finance.id.clone()]),
            project_ids: Some(vec![proj_life.id.clone()]),
        })?;
        self.create_budget_transaction(CreateBudgetTxInput {
            from_node_id: acc_cash.id.clone(),
            to_node_id: exp_coffee.id.clone(),
            amount: 185.0,
            currency: Some("UAH".into()),
            is_planned: Some(false),
            planned_date: None,
            counterparty_name: None,
            tx_date: Some(now - 2 * hour),
            comment: Some("Флет-вайт та круасан".into()),
            tag_ids: None,
            project_ids: None,
        })?;
        self.create_budget_transaction(CreateBudgetTxInput {
            from_node_id: acc_card.id.clone(),
            to_node_id: exp_tech.id.clone(),
            amount: 1_200.0,
            currency: Some("UAH".into()),
            is_planned: Some(true),
            planned_date: Some(now + 4 * day),
            counterparty_name: None,
            tx_date: Some(now + 4 * day),
            comment: Some("Оплата домену та резервного копіювання Cloudflare".into()),
            tag_ids: Some(vec![tag_work.id.clone(), tag_finance.id.clone()]),
            project_ids: Some(vec![proj_intime.id.clone()]),
        })?;

        // 4. Усі 12 типів об'єктів українською мовою
        let t_overdue = self.create_object(CreateObjectInput {
            object_type: ObjectType::Task,
            title: "Завершити інваріанти енерго-CSP планувальника".into(),
            description: Some("Перевірити пріоритет ешелонів 1–2 та авто-вставку Лотоса при падінні енергії нижче 25%.".into()),
            priority: Some(3),
            accent_color: Some("#FF7A00".into()),
            custom_icon: None,
            progress_pct: Some(75.0),
            reminders: Some(vec![ReminderInfo { kind: "alarm".into(), offset_minutes: 15 }]),
            project_ids: Some(vec![proj_intime.id.clone()]),
            tag_ids: Some(vec![tag_rust.id.clone(), tag_work.id.clone()]),
            parent_object_id: None,
            allow_empty_title: None,
            metadata: Some(json!({ "subtasksDone": 3, "subtasksTotal": 4, "pomodoroSessions": "2/3 · 50хв" })),
            status: Some(TaskStatus::InProgress),
            deadline_ts: Some(now - 3 * hour),
            is_all_day: Some(false),
            has_fixed_time: Some(false),
            scheduled_start_ts: None,
            scheduled_end_ts: None,
            duration_min: Some(60),
            energy_kind: Some(EnergyKind::Bolt3),
            cost: Some(0.0),
            rule_freq: None,
            target_duration_min: None,
            host_or_login: None,
            secret_payload: None,
            file_missing: None,
            energy_value: None,
        })?;

        let _t_today = self.create_object(CreateObjectInput {
            object_type: ObjectType::Task,
            title: "Перевірити рамки карток AMOLED та жест змійки".into(),
            description: Some("Протестувати 5 станів рамки й плавну анімацію утримання 150–480 мс.".into()),
            priority: Some(2),
            accent_color: Some("#A78BFA".into()),
            custom_icon: Some("layers".into()),
            progress_pct: Some(40.0),
            reminders: Some(vec![ReminderInfo { kind: "bell".into(), offset_minutes: 30 }]),
            project_ids: Some(vec![proj_design.id.clone()]),
            tag_ids: Some(vec![tag_work.id.clone()]),
            parent_object_id: None,
            allow_empty_title: None,
            metadata: Some(json!({ "subtasksDone": 2, "subtasksTotal": 5 })),
            status: Some(TaskStatus::Todo),
            deadline_ts: Some(day_start + 18 * hour),
            is_all_day: Some(false),
            has_fixed_time: Some(false),
            scheduled_start_ts: None,
            scheduled_end_ts: None,
            duration_min: Some(45),
            energy_kind: Some(EnergyKind::Bolt2),
            cost: Some(0.0),
            rule_freq: None,
            target_duration_min: None,
            host_or_login: None,
            secret_payload: None,
            file_missing: None,
            energy_value: None,
        })?;

        let _t_fixed = self.create_object(CreateObjectInput {
            object_type: ObjectType::Task,
            title: "Архітектурний синк-дзвінок (фіксований час)".into(),
            description: Some("Переглянути коди помилок Tauri IPC та схему пошуку SQLite FTS5.".into()),
            priority: Some(2),
            accent_color: Some("#4B8BFF".into()),
            custom_icon: None,
            progress_pct: None,
            reminders: Some(vec![
                ReminderInfo { kind: "alarm".into(), offset_minutes: 10 },
                ReminderInfo { kind: "bell".into(), offset_minutes: 60 },
            ]),
            project_ids: Some(vec![proj_intime.id.clone()]),
            tag_ids: Some(vec![tag_work.id.clone()]),
            parent_object_id: None,
            allow_empty_title: None,
            metadata: None,
            status: Some(TaskStatus::Todo),
            deadline_ts: Some(day_start + 13 * hour),
            is_all_day: Some(false),
            has_fixed_time: Some(true),
            scheduled_start_ts: Some(day_start + 12 * hour),
            scheduled_end_ts: Some(day_start + 13 * hour),
            duration_min: Some(60),
            energy_kind: Some(EnergyKind::Bolt1),
            cost: Some(0.0),
            rule_freq: None,
            target_duration_min: None,
            host_or_login: None,
            secret_payload: None,
            file_missing: None,
            energy_value: None,
        })?;

        let _t_lotus = self.create_object(CreateObjectInput {
            object_type: ObjectType::Task,
            title: "Усвідомлена прогулянка та перерва на каву".into(),
            description: Some("Відновити концентрацію між складними блоками коду на Rust.".into()),
            priority: Some(1),
            accent_color: Some("#6BD968".into()),
            custom_icon: Some("flower-2".into()),
            progress_pct: None,
            reminders: None,
            project_ids: Some(vec![proj_life.id.clone()]),
            tag_ids: Some(vec![tag_health.id.clone()]),
            parent_object_id: None,
            allow_empty_title: None,
            metadata: None,
            status: Some(TaskStatus::Todo),
            deadline_ts: Some(day_start + 19 * hour),
            is_all_day: Some(false),
            has_fixed_time: Some(false),
            scheduled_start_ts: None,
            scheduled_end_ts: None,
            duration_min: Some(30),
            energy_kind: Some(EnergyKind::Lotus),
            cost: Some(0.0),
            rule_freq: None,
            target_duration_min: None,
            host_or_login: None,
            secret_payload: None,
            file_missing: None,
            energy_value: None,
        })?;

        let _t_all_day = self.create_object(CreateObjectInput {
            object_type: ObjectType::Task,
            title: "Підтримувати дисципліну порожніх Вхідних весь день".into(),
            description: Some("Фонове завдання на весь день, яке ігнорується часовою сіткою CSP.".into()),
            priority: Some(0),
            accent_color: None,
            custom_icon: None,
            progress_pct: None,
            reminders: None,
            project_ids: Some(vec![proj_life.id.clone()]),
            tag_ids: None,
            parent_object_id: None,
            allow_empty_title: None,
            metadata: None,
            status: Some(TaskStatus::Todo),
            deadline_ts: Some(day_start + 19 * hour + 1800),
            is_all_day: Some(true),
            has_fixed_time: Some(false),
            scheduled_start_ts: None,
            scheduled_end_ts: None,
            duration_min: None,
            energy_kind: Some(EnergyKind::Neutral),
            cost: Some(0.0),
            rule_freq: None,
            target_duration_min: None,
            host_or_login: None,
            secret_payload: None,
            file_missing: None,
            energy_value: None,
        })?;

        let _t_soon = self.create_object(CreateObjectInput {
            object_type: ObjectType::Task,
            title: "Підготувати чек-лист тестування Android через ADB Wi-Fi".into(),
            description: Some("Описати кроки перевірки міграції QUIC-з'єднання між Wi-Fi та 4G для Post-MVP.".into()),
            priority: Some(1),
            accent_color: None,
            custom_icon: None,
            progress_pct: Some(20.0),
            reminders: None,
            project_ids: Some(vec![proj_intime.id.clone()]),
            tag_ids: Some(vec![tag_work.id.clone(), tag_rust.id.clone()]),
            parent_object_id: None,
            allow_empty_title: None,
            metadata: None,
            status: Some(TaskStatus::Todo),
            deadline_ts: Some(now + 4 * day),
            is_all_day: Some(false),
            has_fixed_time: Some(false),
            scheduled_start_ts: None,
            scheduled_end_ts: None,
            duration_min: Some(45),
            energy_kind: Some(EnergyKind::Bolt2),
            cost: Some(0.0),
            rule_freq: None,
            target_duration_min: None,
            host_or_login: None,
            secret_payload: None,
            file_missing: None,
            energy_value: None,
        })?;

        // 4.2 Нотатка
        let note_arch = self.create_object(CreateObjectInput {
            object_type: ObjectType::Note,
            title: "Принципи Local-First архітектури InTime".into(),
            description: Some("SQLite WAL — єдине джерело істини на пристрої. Жодних перекладених рядків у Rust чи sync_oplog.".into()),
            priority: Some(1),
            accent_color: Some("#38BDF8".into()),
            custom_icon: Some("file-text".into()),
            progress_pct: Some(80.0),
            reminders: None,
            project_ids: Some(vec![proj_intime.id.clone()]),
            tag_ids: Some(vec![tag_rust.id.clone()]),
            parent_object_id: None,
            allow_empty_title: None,
            metadata: Some(json!({ "backlinks": 4, "workTimer": "18хв / 45хв", "checklist": "3/4" })),
            status: None, deadline_ts: None, is_all_day: None, has_fixed_time: None,
            scheduled_start_ts: None, scheduled_end_ts: None, duration_min: None, energy_kind: None, cost: None,
            rule_freq: None, target_duration_min: None, host_or_login: None, secret_payload: None, file_missing: None, energy_value: None,
        })?;

        // 4.3 Звичка
        let habit_sport = self.create_object(CreateObjectInput {
            object_type: ObjectType::Habit,
            title: "Ранкова розминка та контрастний душ".into(),
            description: Some("15 хвилин мобільності суглобів і бадьорий старт ранку.".into()),
            priority: Some(0),
            accent_color: Some("#6BD968".into()),
            custom_icon: Some("flame".into()),
            progress_pct: None,
            reminders: Some(vec![ReminderInfo { kind: "bell".into(), offset_minutes: 0 }]),
            project_ids: Some(vec![proj_life.id.clone()]),
            tag_ids: Some(vec![tag_health.id.clone()]),
            parent_object_id: None,
            allow_empty_title: None,
            metadata: Some(json!({ "timeWindow": "07:30" })),
            status: None, deadline_ts: None, is_all_day: None, has_fixed_time: None,
            scheduled_start_ts: None, scheduled_end_ts: None, duration_min: None, energy_kind: None, cost: None,
            rule_freq: Some("daily".into()),
            target_duration_min: Some(15),
            host_or_login: None, secret_payload: None, file_missing: None, energy_value: None,
        })?;
        self.conn
            .execute(
                "UPDATE habits_ext SET current_streak = 7, best_streak = 19, week_log_json = '[true,true,true,true,false,true,false]' WHERE object_id = ?1",
                params![habit_sport.id],
            )
            .map_err(map_sql_err)?;

        // 4.4 Людина
        let _person = self.create_object(CreateObjectInput {
            object_type: ObjectType::Person,
            title: "Марія Коваленко".into(),
            description: Some("Lead UX-дизайнерка — просторова навігація AMOLED та тактильні жести.".into()),
            priority: Some(0),
            accent_color: Some("#A78BFA".into()),
            custom_icon: None,
            progress_pct: None,
            reminders: None,
            project_ids: Some(vec![proj_design.id.clone()]),
            tag_ids: Some(vec![tag_work.id.clone()]),
            parent_object_id: None,
            allow_empty_title: None,
            metadata: Some(json!({
                "role": "Lead UX",
                "handle": "@masha_ux",
                "phone": "+380 67 000 00 00",
                "birthdayTs": now + 18 * day,
                "linksCount": 5
            })),
            status: None, deadline_ts: Some(now + 18 * day), is_all_day: None, has_fixed_time: None,
            scheduled_start_ts: None, scheduled_end_ts: None, duration_min: None, energy_kind: None, cost: None,
            rule_freq: None, target_duration_min: None, host_or_login: None, secret_payload: None, file_missing: None, energy_value: None,
        })?;

        // 4.5 Файли (валідний та битий у Вхідних)
        let _file_ok = self.create_object(CreateObjectInput {
            object_type: ObjectType::File,
            title: "AMOLED_Макети_v2.png".into(),
            description: Some("Експорт висококонтрастних екранів Stitch для мобільних шторок.".into()),
            priority: Some(0),
            accent_color: Some("#4B8BFF".into()),
            custom_icon: None,
            progress_pct: None,
            reminders: None,
            project_ids: Some(vec![proj_design.id.clone()]),
            tag_ids: Some(vec![tag_work.id.clone()]),
            parent_object_id: None,
            allow_empty_title: None,
            metadata: Some(json!({ "ext": "png", "sizeLabel": "2.4 MB", "previewTone": "indigo" })),
            status: None, deadline_ts: None, is_all_day: None, has_fixed_time: None,
            scheduled_start_ts: None, scheduled_end_ts: None, duration_min: None, energy_kind: None, cost: None,
            rule_freq: None, target_duration_min: None, host_or_login: None, secret_payload: None, file_missing: Some(false), energy_value: None,
        })?;

        let _file_broken = self.create_object(CreateObjectInput {
            object_type: ObjectType::File,
            title: "Схема_Серверної_Стійки.pdf".into(),
            description: Some("Файл переміщено поза папку Простору для демонстрації виявлення битих посилань.".into()),
            priority: Some(0),
            accent_color: None,
            custom_icon: None,
            progress_pct: None,
            reminders: None,
            project_ids: None,
            tag_ids: Some(vec![tag_work.id.clone()]),
            parent_object_id: None,
            allow_empty_title: None,
            metadata: Some(json!({ "ext": "pdf", "sizeLabel": "4.1 MB" })),
            status: None, deadline_ts: None, is_all_day: None, has_fixed_time: None,
            scheduled_start_ts: None, scheduled_end_ts: None, duration_min: None, energy_kind: None, cost: None,
            rule_freq: None, target_duration_min: None, host_or_login: None, secret_payload: None, file_missing: Some(true), energy_value: None,
        })?;

        // 4.6 Зустріч
        let _meeting = self.create_object(CreateObjectInput {
            object_type: ObjectType::Meeting,
            title: "Дизайн-рев'ю: Просторові шторки".into(),
            description: Some("Узгодити праве «вушко» Inbox/Buffer та калькулятор транзакцій CoinKeeper.".into()),
            priority: Some(1),
            accent_color: Some("#38BDF8".into()),
            custom_icon: None,
            progress_pct: None,
            reminders: Some(vec![ReminderInfo { kind: "bell".into(), offset_minutes: 15 }]),
            project_ids: Some(vec![proj_design.id.clone()]),
            tag_ids: Some(vec![tag_work.id.clone()]),
            parent_object_id: None,
            allow_empty_title: None,
            metadata: Some(json!({
                "platform": "Google Meet",
                "timeLabel": "16:30 - 17:30",
                "durationLabel": "1г 00хв",
                "participants": ["Олексій", "Марія", "Денис", "Катя"]
            })),
            status: None, deadline_ts: Some(day_start + 16 * hour + 1800), is_all_day: None, has_fixed_time: None,
            scheduled_start_ts: None, scheduled_end_ts: None, duration_min: None, energy_kind: None, cost: None,
            rule_freq: None, target_duration_min: None, host_or_login: None, secret_payload: None, file_missing: None, energy_value: None,
        })?;

        // 4.7 Голосова нотатка
        let _voice = self.create_object(CreateObjectInput {
            object_type: ObjectType::VoiceNote,
            title: "Ідея: Евристика відновлення Лотос".into(),
            description: Some("Швидка голосова нотатка після вечірньої пробіжки про баланс когнітивного навантаження.".into()),
            priority: Some(0),
            accent_color: Some("#FF7A00".into()),
            custom_icon: None,
            progress_pct: None,
            reminders: None,
            project_ids: None,
            tag_ids: Some(vec![tag_rust.id.clone()]),
            parent_object_id: None,
            allow_empty_title: None,
            metadata: Some(json!({
                "durationLabel": "01:42 / 04:15",
                "shortDuration": "01:42",
                "sizeLabel": "3.8 MB",
                "transcriptSnippet": "...коли енергія падає нижче 25%, піднімаємо блок Лотоса перед наступним Bolt-3..."
            })),
            status: None, deadline_ts: None, is_all_day: None, has_fixed_time: None,
            scheduled_start_ts: None, scheduled_end_ts: None, duration_min: None, energy_kind: None, cost: None,
            rule_freq: None, target_duration_min: None, host_or_login: None, secret_payload: None, file_missing: None, energy_value: None,
        })?;

        // 4.8 Посилання
        let _link = self.create_object(CreateObjectInput {
            object_type: ObjectType::Link,
            title: "Документація Iroh QUIC та Blobs".into(),
            description: Some("Довідкова архітектура для Post-MVP P2P синхронізації та пробиття NAT.".into()),
            priority: Some(0),
            accent_color: Some("#4B8BFF".into()),
            custom_icon: None,
            progress_pct: Some(45.0),
            reminders: None,
            project_ids: Some(vec![proj_intime.id.clone()]),
            tag_ids: Some(vec![tag_rust.id.clone()]),
            parent_object_id: None,
            allow_empty_title: None,
            metadata: Some(json!({ "url": "https://iroh.computer/docs", "readTime": "18хв / 40хв" })),
            status: None, deadline_ts: Some(now + 12 * day), is_all_day: None, has_fixed_time: None,
            scheduled_start_ts: None, scheduled_end_ts: None, duration_min: None, energy_kind: None, cost: None,
            rule_freq: None, target_duration_min: None, host_or_login: None, secret_payload: None, file_missing: None, energy_value: None,
        })?;

        // 4.9 Значуща дата
        let _sig_date = self.create_object(CreateObjectInput {
            object_type: ObjectType::SignificantDate,
            title: "Публічний демо-день InTime v1.0".into(),
            description: Some("Презентація локального SQLite-ядра, CSP-планувальника та бюджету CoinKeeper.".into()),
            priority: Some(2),
            accent_color: Some("#F5B731".into()),
            custom_icon: None,
            progress_pct: Some(70.0),
            reminders: Some(vec![ReminderInfo { kind: "alarm".into(), offset_minutes: 1440 }]),
            project_ids: Some(vec![proj_intime.id.clone()]),
            tag_ids: Some(vec![tag_work.id.clone()]),
            parent_object_id: None,
            allow_empty_title: None,
            metadata: Some(json!({ "eventDateTs": now + 15 * day })),
            status: None, deadline_ts: Some(now + 15 * day), is_all_day: None, has_fixed_time: None,
            scheduled_start_ts: None, scheduled_end_ts: None, duration_min: None, energy_kind: None, cost: None,
            rule_freq: None, target_duration_min: None, host_or_login: None, secret_payload: None, file_missing: None, energy_value: None,
        })?;

        // 4.10 Книга
        let _book = self.create_object(CreateObjectInput {
            object_type: ObjectType::Book,
            title: "Есенціалізм: Дисциплінований пошук меншого".into(),
            description: Some("Головна філософія відсікання зайвого в Backlog та захисту фокусу в InTime.".into()),
            priority: Some(0),
            accent_color: Some("#6BD968".into()),
            custom_icon: None,
            progress_pct: Some(48.0),
            reminders: None,
            project_ids: Some(vec![proj_life.id.clone()]),
            tag_ids: Some(vec![tag_health.id.clone()]),
            parent_object_id: None,
            allow_empty_title: None,
            metadata: Some(json!({
                "author": "Ґреґ Маккеон",
                "pagesRead": 295,
                "pagesTotal": 610,
                "currentChapter": "Розд. 11: Відсіювання",
                "quote": "Якщо це не чітке «так», то це чітке «ні».",
                "readTimeTotal": "6г 20хв"
            })),
            status: None, deadline_ts: Some(now + 45 * day), is_all_day: None, has_fixed_time: None,
            scheduled_start_ts: None, scheduled_end_ts: None, duration_min: None, energy_kind: None, cost: None,
            rule_freq: None, target_duration_min: None, host_or_login: None, secret_payload: None, file_missing: None, energy_value: None,
        })?;

        // 4.11 Секрет
        let _secret = self.create_object(CreateObjectInput {
            object_type: ObjectType::Secret,
            title: "SSH-ключ домашнього сервера Homelab".into(),
            description: Some("Локальний Ed25519 ключ; синхронізацію в хмару вимкнено за замовчуванням.".into()),
            priority: Some(3),
            accent_color: Some("#A78BFA".into()),
            custom_icon: None,
            progress_pct: None,
            reminders: None,
            project_ids: Some(vec![proj_intime.id.clone()]),
            tag_ids: Some(vec![tag_security.id.clone()]),
            parent_object_id: None,
            allow_empty_title: None,
            metadata: Some(json!({ "hostOrLogin": "root@185.22.41.10" })),
            status: None, deadline_ts: Some(now + 400 * day), is_all_day: None, has_fixed_time: None,
            scheduled_start_ts: None, scheduled_end_ts: None, duration_min: None, energy_kind: None, cost: None,
            rule_freq: None, target_duration_min: None,
            host_or_login: Some("root@185.22.41.10".into()),
            secret_payload: Some("ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIDemoKeyInTime".into()),
            file_missing: None,
            energy_value: None,
        })?;

        // 5. Коментарі (з непрочитаним коментарем)
        self.add_comment(
            &t_overdue.id,
            "masha_ux",
            "Переконайся, що графік енергії чітко показує підйоми відновлення Лотоса!",
        )?;
        let unread_id = new_uuid();
        self.conn
            .execute(
                "INSERT INTO comments (id, object_id, author_id, body, created_at)
                 VALUES (?1, ?2, 'alex_arch', 'Звірив формулу round_half_up зі специфікацією розділу 9.2!', ?3)",
                params![unread_id, note_arch.id, now - 600],
            )
            .map_err(map_sql_err)?;

        // 6. Вирізаний запис у Буфері
        self.add_to_buffer(
            &[note_arch.id.clone()],
            Some(&proj_intime.id),
            BufferOperation::Cut,
        )?;

        // 7. Колекції
        self.conn
            .execute(
                "INSERT INTO collections (id, name, icon, color, filter_ast_json, sort_config_json)
                 VALUES (?1, 'Високий пріоритет', 'flame', '#EF4444', ?2, '{}')",
                params![new_uuid(), r#"{"type":"task","minPriority":2}"#],
            )
            .map_err(map_sql_err)?;
        self.conn
            .execute(
                "INSERT INTO collections (id, name, icon, color, filter_ast_json, sort_config_json)
                 VALUES (?1, 'Rust та ядро', 'cpu', '#FF7A00', ?2, '{}')",
                params![new_uuid(), format!(r#"{{"tagId":"{}"}}"#, tag_rust.id)],
            )
            .map_err(map_sql_err)?;

        // 8. Закріплене (елементи, яких немає в нижній панелі, з реальними кольорами БД)
        self.pin_entity(PinnedEntityType::Tool, "search")?;
        self.pin_entity(PinnedEntityType::ObjectType, "note")?;
        self.pin_entity(PinnedEntityType::Project, &proj_intime.id)?;
        self.pin_entity(PinnedEntityType::Tag, &tag_rust.id)?;
        self.pin_entity(PinnedEntityType::Tool, "archive")?;
        self.pin_entity(PinnedEntityType::Tool, "trash")?;

        // 9. Демо-зв'язки між об'єктами (всередині проєктів та між проєктами для Графа)
        self.link_object_relation(&note_arch.id, &t_overdue.id)?;
        self.link_object_relation(&note_arch.id, &_link.id)?;
        self.link_object_relation(&_t_today.id, &_file_ok.id)?;
        self.link_object_relation(&_person.id, &_t_today.id)?;
        self.link_object_relation(&t_overdue.id, &_voice.id)?;
        self.link_object_relation(&_t_lotus.id, &t_overdue.id)?;
        self.link_object_relation(&_meeting.id, &_sig_date.id)?;
        self.link_object_relation(&_book.id, &note_arch.id)?;

        // 10. Історичні Pomodoro сесії для K_err
        self.record_pomodoro_session(Some(&t_overdue.id), 25.0, 29.0, 1)?;
        self.record_pomodoro_session(Some(&t_overdue.id), 30.0, 34.0, 0)?;

        self.seed_extra_ukrainian_tasks_for_projects(
            &proj_intime.id,
            &proj_design.id,
            &proj_life.id,
            now,
            day_start,
        )?;

        Ok(())
    }

    pub(crate) fn seed_extra_ukrainian_tasks_for_projects(
        &self,
        proj_intime_id: &str,
        proj_design_id: &str,
        proj_life_id: &str,
        now: i64,
        day_start: i64,
    ) -> Result<(), AppError> {
        let hour = 3600i64;
        let day = 86_400i64;

        let extra_tasks: Vec<(&str, &str, u8, Option<&str>, Option<f64>, serde_json::Value, i64, u32, EnergyKind, &str)> = vec![
            (
                "Оптимізувати рендер вертикального таймлайну",
                "Вирівняти шкалу годин, додати індикатор поточного часу та відображення перерв між слотами.",
                3,
                Some("#FF7A00"),
                Some(50.0),
                json!({
                    "subtasksDone": 2,
                    "subtasksTotal": 4,
                    "pomodoroSessions": "1/3",
                    "pomoCount": 3,
                    "pomoCompleted": 1,
                    "subtasks": [
                        { "id": "ex-st-1", "title": "Сітка 24 годин без фону", "done": true, "expanded": true, "children": [] },
                        { "id": "ex-st-2", "title": "Червона лінія поточного часу", "done": true, "expanded": true, "children": [] },
                        {
                            "id": "ex-st-3",
                            "title": "Ручки тривалості після кліку",
                            "done": false,
                            "expanded": true,
                            "children": [
                                { "id": "ex-st-3a", "title": "Крок 15 хв при перетягуванні", "done": false, "expanded": true, "children": [] }
                            ]
                        }
                    ]
                }),
                day_start + 19 * hour,
                60,
                EnergyKind::Bolt2,
                proj_design_id,
            ),
            (
                "Налаштувати резервне копіювання простору SQLite",
                "Перевірити інкрементальні бекапи локальної бази та швидкість відновлення після збою.",
                2,
                Some("#4B8BFF"),
                Some(25.0),
                json!({
                    "subtasksDone": 1,
                    "subtasksTotal": 3,
                    "pomodoroSessions": "0/2",
                    "pomoCount": 2,
                    "pomoCompleted": 0,
                    "subtasks": [
                        { "id": "ex-st-4", "title": "Експорт WAL-журналу", "done": true, "expanded": true, "children": [] },
                        { "id": "ex-st-5", "title": "Авто-перевірка контрольної суми", "done": false, "expanded": true, "children": [] },
                        { "id": "ex-st-6", "title": "Тест відновлення в пам'яті", "done": false, "expanded": true, "children": [] }
                    ]
                }),
                day_start + 20 * hour,
                45,
                EnergyKind::Bolt1,
                proj_intime_id,
            ),
            (
                "Дихальна пауза та розминка для очей",
                "Короткий цикл відновлення фокусу 4-7-8 після напруженого блоку розробки.",
                1,
                Some("#6BD968"),
                None,
                json!({ "pomodoroSessions": "0/1", "pomoCount": 1, "pomoCompleted": 0 }),
                day_start + 21 * hour,
                20,
                EnergyKind::Lotus,
                proj_life_id,
            ),
            (
                "Оновити макети діапазону дат у Stitch",
                "Звірити круглі індикатори днів, смугу діапазону та вибір часового поясу UTC/GMT.",
                2,
                Some("#38BDF8"),
                Some(60.0),
                json!({ "subtasksDone": 3, "subtasksTotal": 5 }),
                now - 2 * hour,
                45,
                EnergyKind::Bolt2,
                proj_design_id,
            ),
            (
                "Розібрати пошту та вхідні нотатки тижня",
                "Перенести корисні ідеї з Вхідних у проєкти та архівувати застарілі нагадування.",
                0,
                None,
                None,
                json!({}),
                day_start + 22 * hour,
                30,
                EnergyKind::Neutral,
                proj_life_id,
            ),
            (
                "Провести навантажувальний тест пошуку FTS5",
                "Заміряти затримку пошуку на 5000 об'єктів з ієрархічними тегами та нагадуваннями.",
                3,
                Some("#EF4444"),
                Some(10.0),
                json!({ "subtasksDone": 0, "subtasksTotal": 2, "pomoCount": 3, "pomoCompleted": 0 }),
                now + 2 * day,
                90,
                EnergyKind::Bolt3,
                proj_intime_id,
            ),
            (
                "Скласти план витрат на домашній сервер",
                "Оцінити вартість SSD-накопичувачів, резервного живлення та домену на квартал.",
                1,
                Some("#F5B731"),
                None,
                json!({}),
                now + 3 * day,
                30,
                EnergyKind::Bolt1,
                proj_life_id,
            ),
            (
                "Вечірня прогулянка без телефону",
                "Відновлення енергетичного балансу перед сном без екранів та сповіщень.",
                1,
                Some("#6BD968"),
                None,
                json!({}),
                day_start + 19 * hour + 1800,
                30,
                EnergyKind::Lotus,
                proj_life_id,
            ),
        ];

        for (title, desc, prio, accent, progress, meta, dl, dur, ek, pid) in extra_tasks {
            let exists: i64 = self
                .conn
                .query_row(
                    "SELECT COUNT(*) FROM objects WHERE title = ?1 AND deleted_at IS NULL",
                    params![title],
                    |r| r.get(0),
                )
                .unwrap_or(0);
            if exists > 0 {
                continue;
            }
            self.create_object(CreateObjectInput {
                object_type: ObjectType::Task,
                title: title.into(),
                description: Some(desc.into()),
                priority: Some(prio),
                accent_color: accent.map(|s| s.into()),
                custom_icon: None,
                progress_pct: progress,
                reminders: None,
                project_ids: Some(vec![pid.to_string()]),
                tag_ids: None,
                parent_object_id: None,
                allow_empty_title: None,
                metadata: Some(meta),
                status: Some(TaskStatus::Todo),
                deadline_ts: Some(dl),
                is_all_day: Some(false),
                has_fixed_time: Some(false),
                scheduled_start_ts: None,
                scheduled_end_ts: None,
                duration_min: Some(dur),
                energy_kind: Some(ek),
                energy_value: None,
                cost: Some(0.0),
                rule_freq: None,
                target_duration_min: None,
                host_or_login: None,
                secret_payload: None,
                file_missing: None,
            })?;
        }
        Ok(())
    }
}
