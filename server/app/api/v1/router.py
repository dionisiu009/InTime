from fastapi import APIRouter

from app.api.v1 import ai, health, sync

api_router = APIRouter(prefix="/api/v1")
api_router.include_router(health.router)
api_router.include_router(sync.router)
api_router.include_router(ai.router)
