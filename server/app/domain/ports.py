from typing import Protocol
from uuid import UUID

from app.domain.entities import LlmPromptPayload, SyncOperation


class SyncRepositoryProtocol(Protocol):
    """Порт сховища операцій міжпристроєвої синхронізації."""

    async def append_operations(self, ops: list[SyncOperation]) -> int: ...

    async def fetch_operations_since(self, user_id: UUID, since_hlc: str, limit: int = 500) -> list[SyncOperation]: ...


class LlmGatewayProtocol(Protocol):
    """Порт шлюзу оркестрації запитів до LLM (llama.cpp / зовнішні API)."""

    async def decompose_goal(self, request: LlmPromptPayload) -> list[str]: ...

    async def create_embedding(self, text: str) -> list[float]: ...
