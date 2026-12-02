from collections.abc import AsyncGenerator
from uuid import UUID

from fastapi import Depends, Header, HTTPException, status
from sqlalchemy.ext.asyncio import AsyncSession

from app.core.security import verify_jwt_token
from app.infrastructure.db.base import AsyncSessionLocal


async def get_db() -> AsyncGenerator[AsyncSession, None]:
    async with AsyncSessionLocal() as session:
        yield session


def get_current_user_id(authorization: str = Header(..., alias="Authorization")) -> UUID:
    if not authorization.startswith("Bearer "):
        raise HTTPException(
            status_code=status.HTTP_401_UNAUTHORIZED,
            detail="Очікується Bearer-токен авторизації.",
        )
    claims = verify_jwt_token(authorization.removeprefix("Bearer ").strip())
    return UUID(claims["sub"])
