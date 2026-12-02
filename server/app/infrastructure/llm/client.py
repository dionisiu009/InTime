import httpx

from app.core.config import get_settings
from app.domain.entities import LlmPromptPayload


class OpenAICompatibleLlmClient:
    """Адаптер для взаємодії з локальним сервером llama.cpp або зовнішнім LLM API."""

    def __init__(self) -> None:
        self._settings = get_settings()

    def _headers(self) -> dict[str, str]:
        headers = {"Content-Type": "application/json"}
        if self._settings.llm_api_key:
            headers["Authorization"] = f"Bearer {self._settings.llm_api_key}"
        return headers

    async def decompose_goal(self, request: LlmPromptPayload) -> list[str]:
        prompt = (
            f"Декомпозуй завдання '{request.task_title}' максимум на {request.max_subtasks} "
            f"конкретних кроків. Контекст: {request.context_summary}"
        )
        async with httpx.AsyncClient(timeout=30.0) as client:
            resp = await client.post(
                f"{self._settings.llm_gateway_url}/chat/completions",
                headers=self._headers(),
                json={
                    "messages": [{"role": "user", "content": prompt}],
                    "temperature": 0.2,
                },
            )
            resp.raise_for_status()
            content = resp.json()["choices"][0]["message"]["content"]
        return [line.strip("-• ").strip() for line in content.splitlines() if line.strip()][: request.max_subtasks]

    async def create_embedding(self, text: str) -> list[float]:
        async with httpx.AsyncClient(timeout=20.0) as client:
            resp = await client.post(
                f"{self._settings.llm_gateway_url}/embeddings",
                headers=self._headers(),
                json={"input": text},
            )
            resp.raise_for_status()
            return resp.json()["data"][0]["embedding"]
