from dataclasses import dataclass
from datetime import datetime
from typing import Any, Literal
from uuid import UUID


OpType = Literal["INSERT", "UPDATE", "DELETE"]


@dataclass(frozen=True, slots=True)
class SyncOperation:
    """Атомарна дельта-операція журналу sync_oplog із HLC-міткою."""

    seq_id: int
    user_id: UUID
    entity_type: str
    entity_id: UUID
    op_type: OpType
    payload: dict[str, Any]
    hlc_ts: str
    created_at: datetime


@dataclass(frozen=True, slots=True)
class LlmPromptPayload:
    """Попередньо анонімізований запит від клієнта до AI-шлюзу."""

    user_id: UUID
    task_title: str
    context_summary: str
    max_subtasks: int = 5
