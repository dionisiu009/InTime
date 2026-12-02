from functools import lru_cache
from pydantic_settings import BaseSettings, SettingsConfigDict


class Settings(BaseSettings):
    """Конфігурація сервера синхронізації та AI-шлюзу."""

    app_name: str = "InTime Sync & AI Gateway"
    app_env: str = "development"
    app_host: str = "0.0.0.0"
    app_port: int = 8000

    database_url: str = "postgresql+asyncpg://intime:intime_pass@localhost:5432/intime"
    jwt_secret: str = "change-me-in-production"
    jwt_algorithm: str = "HS256"

    llm_gateway_url: str = "http://localhost:8080/v1"
    llm_api_key: str = ""

    model_config = SettingsConfigDict(env_file=".env", env_file_encoding="utf-8", extra="ignore")


@lru_cache
def get_settings() -> Settings:
    return Settings()
