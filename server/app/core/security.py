from datetime import datetime, timedelta, timezone
import hashlib
from uuid import UUID

import jwt
from fastapi import HTTPException, status

from app.core.config import get_settings


def create_access_token(user_id: UUID, expires_minutes: int = 60 * 24) -> str:
    """Генерація JWT-токена доступу для клієнта."""
    settings = get_settings()
    now = datetime.now(timezone.utc)
    payload = {
        "sub": str(user_id),
        "iat": int(now.timestamp()),
        "exp": int((now + timedelta(minutes=expires_minutes)).timestamp()),
    }
    return jwt.encode(payload, settings.jwt_secret, algorithm=settings.jwt_algorithm)


def verify_jwt_token(token: str) -> dict:
    """Перевірка JWT-токена сесії клієнта."""
    settings = get_settings()
    try:
        return jwt.decode(token, settings.jwt_secret, algorithms=[settings.jwt_algorithm])
    except jwt.PyJWTError as exc:
        raise HTTPException(
            status_code=status.HTTP_401_UNAUTHORIZED,
            detail="Недійсний або протермінований токен доступу.",
        ) from exc


def verify_payload_sha256(raw_payload: bytes, expected_digest: str) -> bool:
    """Контроль цілісності дельта-пакета синхронізації."""
    actual = hashlib.sha256(raw_payload).hexdigest()
    return actual.lower() == expected_digest.lower()
