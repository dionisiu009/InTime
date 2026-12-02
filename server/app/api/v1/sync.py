from datetime import datetime, timezone
from typing import Any
from uuid import UUID

from fastapi import APIRouter, Depends, Query
from pydantic import BaseModel, Field
from sqlalchemy.ext.asyncio import AsyncSession

from app.api.deps import get_current_user_id, get_db
from app.application.sync_service import SyncService
from app.domain.entities import OpType, SyncOperation
from app.infrastructure.db.sync_repo import SqlAlchemySyncRepository

router = APIRouter(prefix="/sync", tags=["sync"])


class SyncOperationIn(BaseModel):
    entity_type: str
    entity_id: UUID
    op_type: OpType
    payload: dict[str, Any] = Field(default_factory=dict)
    hlc_ts: str


class SyncPushRequest(BaseModel):
    operations: list[SyncOperationIn]


class SyncPushResponse(BaseModel):
    accepted: int


class SyncOperationOut(BaseModel):
    seq_id: int
    entity_type: str
    entity_id: UUID
    op_type: OpType
    payload: dict[str, Any]
    hlc_ts: str
    created_at: datetime


@router.post("/push", response_model=SyncPushResponse)
async def push_operations(
    body: SyncPushRequest,
    user_id: UUID = Depends(get_current_user_id),
    db: AsyncSession = Depends(get_db),
) -> SyncPushResponse:
    service = SyncService(SqlAlchemySyncRepository(db))
    ops = [
        SyncOperation(
            seq_id=0,
            user_id=user_id,
            entity_type=item.entity_type,
            entity_id=item.entity_id,
            op_type=item.op_type,
            payload=item.payload,
            hlc_ts=item.hlc_ts,
            created_at=datetime.now(timezone.utc),
        )
        for item in body.operations
    ]
    accepted = await service.push_delta(ops)
    return SyncPushResponse(accepted=accepted)


@router.get("/pull", response_model=list[SyncOperationOut])
async def pull_operations(
    since_hlc: str = Query(default=""),
    limit: int = Query(default=500, ge=1, le=2000),
    user_id: UUID = Depends(get_current_user_id),
    db: AsyncSession = Depends(get_db),
) -> list[SyncOperationOut]:
    service = SyncService(SqlAlchemySyncRepository(db))
    ops = await service.pull_delta(user_id=user_id, since_hlc=since_hlc, limit=limit)
    return [
        SyncOperationOut(
            seq_id=op.seq_id,
            entity_type=op.entity_type,
            entity_id=op.entity_id,
            op_type=op.op_type,
            payload=op.payload,
            hlc_ts=op.hlc_ts,
            created_at=op.created_at,
        )
        for op in ops
    ]
