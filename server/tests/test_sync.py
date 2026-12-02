from datetime import datetime, timezone
from uuid import uuid4

from fastapi.testclient import TestClient

from app.application.sync_service import SyncService
from app.core.security import create_access_token, verify_payload_sha256
from app.domain.entities import SyncOperation
from app.main import app


class InMemorySyncRepo:
    def __init__(self) -> None:
        self._items: list[SyncOperation] = []

    async def append_operations(self, ops: list[SyncOperation]) -> int:
        start = len(self._items) + 1
        for idx, op in enumerate(ops, start=start):
            self._items.append(
                SyncOperation(
                    seq_id=idx,
                    user_id=op.user_id,
                    entity_type=op.entity_type,
                    entity_id=op.entity_id,
                    op_type=op.op_type,
                    payload=op.payload,
                    hlc_ts=op.hlc_ts,
                    created_at=op.created_at,
                )
            )
        return len(ops)

    async def fetch_operations_since(self, user_id, since_hlc: str, limit: int = 500):
        matched = [op for op in self._items if op.user_id == user_id and op.hlc_ts > since_hlc]
        matched.sort(key=lambda op: (op.hlc_ts, op.seq_id))
        return matched[:limit]


async def test_sync_service_push_and_pull() -> None:
    repo = InMemorySyncRepo()
    service = SyncService(repo)
    user_id = uuid4()

    op1 = SyncOperation(
        seq_id=0,
        user_id=user_id,
        entity_type="task",
        entity_id=uuid4(),
        op_type="INSERT",
        payload={"title": "Підготувати диплом"},
        hlc_ts="2026-12-02T04:00:00Z#0001",
        created_at=datetime.now(timezone.utc),
    )
    accepted = await service.push_delta([op1])
    assert accepted == 1

    pulled = await service.pull_delta(user_id=user_id, since_hlc="2026-12-02T03:00:00Z#0000")
    assert len(pulled) == 1
    assert pulled[0].payload["title"] == "Підготувати диплом"


def test_dev_token_and_sha256_verification() -> None:
    client = TestClient(app)
    uid = uuid4()
    resp = client.post("/api/v1/auth/dev-token", json={"user_id": str(uid)})
    assert resp.status_code == 200
    token = resp.json()["access_token"]
    assert isinstance(token, str) and len(token) > 20

    direct = create_access_token(uid)
    assert isinstance(direct, str)
    raw = b'{"ok":true}'
    import hashlib
    assert verify_payload_sha256(raw, hashlib.sha256(raw).hexdigest())
