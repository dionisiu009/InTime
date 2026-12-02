from uuid import UUID

from app.domain.entities import SyncOperation
from app.domain.ports import SyncRepositoryProtocol


class SyncService:
    """Сценарії пакетної синхронізації стану за журналом операцій."""

    def __init__(self, repository: SyncRepositoryProtocol) -> None:
        self._repo = repository

    async def push_delta(self, ops: list[SyncOperation]) -> int:
        if not ops:
            return 0
        return await self._repo.append_operations(ops)

    async def pull_delta(self, user_id: UUID, since_hlc: str, limit: int = 500) -> list[SyncOperation]:
        return await self._repo.fetch_operations_since(user_id=user_id, since_hlc=since_hlc, limit=limit)
