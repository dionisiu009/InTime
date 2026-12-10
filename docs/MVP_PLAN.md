# InTime — План розробки MVP та Post-MVP Roadmap

> Документ описує архітектуру, етапи реалізації демонстраційного Local-First **MVP** (Tauri 2.0 + Svelte 5 + Rust + SQLite) та подальший план розвитку (**Post-MVP**) згідно зі специфікацією [`intime_ui_ux_architecture_spec.md`](../intime_ui_ux_architecture_spec.md).

---

## Архітектурний фундамент MVP

1. **Єдиний Cargo Workspace** у корені репозиторію (`Cargo.toml`):
   - `crates/intime_core` — чисті доменні типи, DTO, `AppErrorCode`, `SpaceSettings` (без залежностей від Tauri/SQLite — готові для спільного використання клієнтом, сервером `intime-server` та `intime-cli` у Post-MVP).
   - `crates/intime_scheduler` — локальна БД SQLite v2 (WAL, FTS5, `sync_oplog` тригери, M:N зв'язки, демо-сідер) + енергозберігаючий CSP-планувальник (`intime_scheduler`, розділ 9 спеки) + калібрування $K_{err}$ за Pomodoro.
   - `client/src-tauri` — нативний хост Tauri 2.0, менеджер папки Пространства (`settings.json`, `intime.db`, `media/`, `thumbs/`), модульні Tauri-команди.
2. **Клієнт (Svelte 5 Runes + Tailwind v4 + TypeScript)**:
   - Строго клієнтський ледачий i18n (`uk` за замовчуванням, `en`, `ru`; локаль у `settings.json`, виключена із `sync_oplog`).
   - AMOLED Dark (`#000000`) з динамічним `--accent`.
   - Адаптивна 3-панельна навігація: мобільна (`< 768px` — нижня панель + шторка `Pinned ↑`) та планшет/десктоп (`>= 768px` — постійна вертикальна рейка `Pinned Rail`).
   - Усі 12 типів об'єктів у 3 режимах відображення (`compact`, `medium`, `large`) + M:N логіка Проектів, Inbox, Buffer, Архіву та Корзини.
   - Ключові інструменти: «Задачи/Сегодня» + енергозберігаючий CSP-планувальник, «Фокусировка» (Pomodoro + реактивний дрейф), «Бюджет» (CoinKeeper із клавіатурою-калькулятором), контекстний пошук FTS5.

---

## Етапи реалізації MVP (Checklist)

### Milestone 1: Очистка legacy, дорожня карта та Cargo Workspace
- [x] Видалити застарілий Python FastAPI прототип `server/`
- [x] Створити план `docs/MVP_PLAN.md` (MVP + Post-MVP)
- [x] Налаштувати кореневий `Cargo.toml` workspace
- [x] Створити крейт `crates/intime_core` (12 типів об'єктів, статуси задач, `EnergyKind`, `AppErrorCode`, `SpaceSettings`, DTO)
- [x] Перенести `intime_scheduler` до `crates/intime_scheduler` та підключити в `client/src-tauri/Cargo.toml`
- [x] Перевірити компіляцію `cargo check -p intime_core`

### Milestone 2: Схема SQLite v2, енергозберігаючий CSP-планувальник та демо-дані
- [x] Реалізувати міграцію `001_v2_schema.sql` (усі таблиці розділу 8.2 + `updated_at`/`deleted_at` + `objects_fts` FTS5 + тригери `sync_oplog`)
- [x] Реалізувати модулі зберігання: `objects`, `projects` (M:N, Inbox, Archive, Trash), `budget`, `habits`, `meta` (теги `WITH RECURSIVE`, колекції, pinned, buffer, коментарі)
- [x] Реалізувати багатий демо-сідер для першого запуску (усі 12 типів об'єктів, вкладені проекти, різні кольори дат, рівні енергії, звички, бюджет CoinKeeper, битий файл, запис у буфері)
- [x] Реалізувати енергозберігаючий CSP-планувальник (розділ 9: 4 категорії фільтрації, формула енергії з `round_half_up`, 6 ешелонів дат, авто-вставка `lotus` при падінні енергії `< 25%`, анти-фрагментація `< 20 хв`, відкат/дроблення для ешелонів 1–2, захист від вигорання, реактивний дрейф)
- [x] Написати та пройти юніт- та інтеграційні тести (`energy_csp_tests`, `storage_v2_tests`)

### Milestone 3: Бекенд Tauri 2.0 та менеджер Пространства
- [x] Реалізувати `space.rs` (керування `<app_data_dir>/spaces/<space_id>/`: `settings.json`, `intime.db`, `media/`, `thumbs/`, авто-сід демо-даних)
- [x] Реалізувати Tauri-команди: `space`, `projects`, `objects`, `meta`, `budget`, `schedule`
- [x] Налаштувати `tauri.conf.json` (`minWidth: 360` для тестування мобільного макета на Linux)
- [x] Перевірити `cargo check --workspace` та `cargo test --workspace`

### Milestone 4: Фундамент фронтенда — AMOLED Dark, ледачий i18n та 3-панельна оболонка
- [x] Додати `lucide-svelte` у `client/package.json`
- [x] Налаштувати AMOLED CSS-токени в `app.css` та динамічний `--accent`
- [x] Реалізувати ледачий i18n-движок (`uk.json`, `en.json`, `ru.json`, `errorMap.ts`, `Intl.*` форматери)
- [x] Реалізувати Svelte 5 rune-стори (`appStore`, `workspaceStore`, `budgetStore`, `schedulerStore`)
- [x] Побудувати адаптивну оболонку: `TopBar` (меню вкладок `TabTitle`, `← | ↻ | →`, режим виділення), `LeftSpaceDrawer`, `RightInboxBufferDrawer` (з «вушком» `<` та перемикачем `Inbox | Buffer`), `PinnedBar` (нижня панель + шторка `↑` на мобільних / вертикальна `Pinned Rail` на ПК), `FabMenu`
- [x] Перевірити `npm run check` та `npm run build`

### Milestone 5: 12 карток об'єктів, жести, модалки, Архів/Корзина
- [x] Реалізувати `ObjectCard.svelte` для всіх 12 типів у 3 режимах (`compact`, `medium`, `large`) з дотриманням правил вёрстки (вирівнювання під чекбоксом, умовні коментарі, згортання тегів, 6 кольорів дат, 4 кольори пріоритетів, 5 станів рамки, клікабельний тиждень звички, міні-плеєр голосової нотатки, маска секрета, конфетті при завершенні)
- [x] Реалізувати Long-Press «змійку» (150мс→500мс) + мульти-виділення + Drag-and-Drop (у проекти, Buffer, Pinned)
- [x] Реалізувати перегляди: `ProjectView`, `ObjectTypeView`, `ArchiveTrashView` (з захищеним діалогом «Видалити з пристрою»)
- [x] Реалізувати модалки: `CreateObjectModal`, `ObjectDetailModal`, `IconPickerModal` (Lucide + Емодзи + колір), `SettingsModal` (`uk/en/ru`, акцент, валюта, скидання демо-даних), `MultiProjectActionModal`
- [x] Перевірити `npm run check` та `npm run build`

### Milestone 6: Ключові інструменти та фінальна верифікація
- [x] Реалізувати `TasksTodayView` (Прострочено + Сьогодні + інтерактивний розклад CSP з кривою енергії та типовими кодами нерозміщених задач)
- [x] Реалізувати `FocusPomodoroView` (круговий таймер, переривання, збереження сесії, оновлення $K_{err}$, кнопка дрейфу `+15 хв`)
- [x] Реалізувати `BudgetView` у стилі CoinKeeper (3 секції, Drag-and-Drop маршрути, модалка транзакції з клавіатурою-калькулятором, плановані транзакції, поля боргу, список транзакцій кружка, режим редагування по утриманню)
- [x] Реалізувати `SearchView` (контекстний пошук FTS5)
- [x] Провести фінальну перевірку: `cargo test --workspace`, `npm run check`, `npm run build`, `cargo build --manifest-path client/src-tauri/Cargo.toml`

---

## Post-MVP Roadmap (Що планується реалізувати далі)

1. **Серверна частина на Rust (`crates/intime_server`) — Розділ 8.5**:
   - Двоканальний `tokio`-процес: **Data Plane** на базі **Iroh** (QUIC, Ed25519 `EndpointId`, TLS 1.3, NAT hole punching, `iroh-blobs` з BLAKE3) + **Control Plane** веб-дашборд на **Axum** (`rust-embed` Svelte SPA, SSE/WebSocket, подвійний захист через Cloudflare Access + TOTP/Passkey).
   - PostgreSQL-сховище на сервері, дзеркальне до SQLite, та синхронізація дельт через `sync_oplog` (HLC).
   - Механізм прив'язки пристроїв (`trusted_devices`, QR-код / одноразовий токен, відкликання доступу) та спільного доступу до Пространства.
2. **Медіа-архів і файлове сховище**:
   - Інтеграція **Garage S3** на сервері + розумне LRU/LFU-витіснення локального кешу (`local_cache` з лімітом у ГБ).
   - Генерація мініатюр у Rust (`image`, `fast_image_resize`), стриминг оригіналів через кастомний протокол Tauri без Base64.
   - Повноцінний переглядач зображень (pinch-to-zoom, подвійний тап, тачпад/колесо миші, «Відкрити за допомогою», «Поділитися», поворот) + відновлення битих посилань через системний файловий діалог.
3. **Серверний ІИ-планувальник та `intime` CLI (`crates/intime_cli`) — Розділ 8.4**:
   - CLI-інтерфейс (`intime task add`, `intime task move`, `intime schedule optimize --json`) з детермінованою валідацією та структурованими JSON-помилками.
   - Інтеграція з локальною LLM (`llama-server`) / AI-шлюзом із контекстом `soul.md` та анонімізацією PII.
4. **Безпека та системна інтеграція**:
   - Локальне шифрування БД через **SQLCipher (AES-256-GCM)** з ключем через `Argon2id` у системному сховищі (Android Keystore, iOS Keychain, Linux Secret Service, Windows Credential Manager).
   - Апаратне розблокування секретів (`Face ID` / біометрія) та шифрування `secrets_ext.encrypted_payload`.
   - Нативна збірка під **Android** (`npm run tauri android dev`) + системний **Android Share Intent** у `Inbox`.
5. **Багаті редактори та візуалізація**:
   - Повноцінний блоковий Markdown-редактор на **Tiptap / ProseMirror** з `[[посиланнями]]` та двонаправленими беклінками.
   - Інтерактивний 2D-граф знань на **Pixi.js (WebGL)** (60 FPS, `petgraph`) і відстеження непрочитаних коментарів у реальному часі.
   - Пайплайн генерації повного спрайту та пошукового індексу всіх 1500+ іконок **Lucide**.
   - Менеджер кількох локальних Пространств із вибором довільної папки на диску та міграцією/відновленням `settings.json`.
