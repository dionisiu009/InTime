from uuid import UUID

from sqlalchemy import select
from sqlalchemy.ext.asyncio import AsyncSession

from app.domain.entities import SyncOperation
from app.infrastructure.db.models import SyncOplogModel


class SqlAlchemySyncRepository:
    """Реалізація репозиторію синхронізації поверх PostgreSQL."""

    def __init__(self, session: AsyncSession) -> None:
        self._session = session

    async def append_operations(self, ops: list[SyncOperation]) -> int:
        models = [
            SyncOplogModel(
                user_id=op.user_id,
                entity_type=op.entity_type,
                entity_id=op.entity_id,
                op_type=op.op_type,
                payload=op.payload,
                hlc_ts=op.hlc_ts,
            )
            for op in ops
        ]
        self._session.add_all(models)
        await self._session.commit()
        return len(models)

    async def fetch_operations_since(self, user_id: UUID, since_hlc: str, limit: int = 500) -> list[SyncOperation]:
        stmt = (
            select(SyncOplogModel)
            .where(SyncOplogModel.user_id == user_id, SyncOplogModel.hlc_ts > since_hlc)
            .order_by(SyncOplogModel.hlc_ts.asc(), SyncOplogModel.seq_id.asc())
            .limit(limit)
        )
        rows = (await self._session.scalars(stmt)).all()
        return [
            SyncOperation(
                seq_id=row.seq_id,
                user_id=row.user_id,
                entity_type=row.entity_type,
                entity_id=row.entity_id,
                op_type=row.op_type,  # type: ignore[arg-type]
                payload=row.payload,
                hlc_ts=row.hlc_ts,
                created_at=row.created_at,
            )
            for row in rows
        ]
