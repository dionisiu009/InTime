import hashlib
import jwt
from fastapi import HTTPException, status

from app.core.config import get_settings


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
