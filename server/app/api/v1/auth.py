from uuid import UUID

from fastapi import APIRouter, HTTPException, status
from pydantic import BaseModel

from app.core.config import get_settings
from app.core.security import create_access_token

router = APIRouter(prefix="/auth", tags=["auth"])


class DevTokenRequest(BaseModel):
    user_id: UUID


class TokenResponse(BaseModel):
    access_token: str
    token_type: str = "bearer"


@router.post("/dev-token", response_model=TokenResponse)
async def issue_dev_token(body: DevTokenRequest) -> TokenResponse:
    """Видача тестового JWT-токена лише в середовищі розробки."""
    if get_settings().app_env != "development":
        raise HTTPException(
            status_code=status.HTTP_403_FORBIDDEN,
            detail="Ендпоінт доступний лише в режимі development.",
        )
    return TokenResponse(access_token=create_access_token(body.user_id))
