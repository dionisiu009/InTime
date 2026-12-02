from uuid import UUID

from fastapi import APIRouter, Depends
from pydantic import BaseModel, Field

from app.api.deps import get_current_user_id
from app.application.ai_gateway import AiGatewayService
from app.domain.entities import LlmPromptPayload
from app.infrastructure.llm.client import OpenAICompatibleLlmClient

router = APIRouter(prefix="/ai", tags=["ai"])


class DecomposeRequest(BaseModel):
    task_title: str = Field(min_length=1, max_length=300)
    context_summary: str = Field(default="", max_length=2000)
    max_subtasks: int = Field(default=5, ge=1, le=10)


class DecomposeResponse(BaseModel):
    subtasks: list[str]


class EmbedRequest(BaseModel):
    text: str = Field(min_length=1, max_length=4000)


class EmbedResponse(BaseModel):
    vector: list[float]


@router.post("/decompose", response_model=DecomposeResponse)
async def decompose_task(
    body: DecomposeRequest,
    user_id: UUID = Depends(get_current_user_id),
) -> DecomposeResponse:
    service = AiGatewayService(OpenAICompatibleLlmClient())
    subtasks = await service.decompose(
        LlmPromptPayload(
            user_id=user_id,
            task_title=body.task_title,
            context_summary=body.context_summary,
            max_subtasks=body.max_subtasks,
        )
    )
    return DecomposeResponse(subtasks=subtasks)


@router.post("/embed", response_model=EmbedResponse)
async def embed_text(
    body: EmbedRequest,
    _: UUID = Depends(get_current_user_id),
) -> EmbedResponse:
    service = AiGatewayService(OpenAICompatibleLlmClient())
    vector = await service.embed(body.text)
    return EmbedResponse(vector=vector)
