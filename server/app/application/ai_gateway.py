from app.domain.entities import LlmPromptPayload
from app.domain.ports import LlmGatewayProtocol


class AiGatewayService:
    """Сервіс маршрутизації анонімізованих запитів до мовних моделей."""

    def __init__(self, llm_client: LlmGatewayProtocol) -> None:
        self._llm = llm_client

    async def decompose(self, payload: LlmPromptPayload) -> list[str]:
        return await self._llm.decompose_goal(payload)

    async def embed(self, text: str) -> list[float]:
        return await self._llm.create_embedding(text)
