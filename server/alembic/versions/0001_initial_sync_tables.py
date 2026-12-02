"""Початкові таблиці синхронізації sync_oplog та snapshot_backups

Revision ID: 0001_initial_sync_tables
Revises:
Create Date: 2026-12-02 04:30:00
"""
from alembic import op
import sqlalchemy as sa
from sqlalchemy.dialects import postgresql

revision = "0001_initial_sync_tables"
down_revision = None
branch_labels = None
depends_on = None


def upgrade() -> None:
    op.create_table(
        "sync_oplog",
        sa.Column("seq_id", sa.BigInteger(), primary_key=True, autoincrement=True),
        sa.Column("user_id", postgresql.UUID(as_uuid=True), nullable=False),
        sa.Column("entity_type", sa.String(length=64), nullable=False),
        sa.Column("entity_id", postgresql.UUID(as_uuid=True), nullable=False),
        sa.Column("op_type", sa.String(length=16), nullable=False),
        sa.Column("payload", postgresql.JSONB(astext_type=sa.Text()), nullable=False),
        sa.Column("hlc_ts", sa.String(length=64), nullable=False),
        sa.Column("created_at", sa.DateTime(timezone=True), server_default=sa.func.now(), nullable=False),
    )
    op.create_index("idx_sync_oplog_user_hlc", "sync_oplog", ["user_id", "hlc_ts"])

    op.create_table(
        "snapshot_backups",
        sa.Column("id", postgresql.UUID(as_uuid=True), primary_key=True),
        sa.Column("user_id", postgresql.UUID(as_uuid=True), nullable=False),
        sa.Column("checksum_sha256", sa.String(length=64), nullable=False),
        sa.Column("storage_uri", sa.Text(), nullable=False),
        sa.Column("created_at", sa.DateTime(timezone=True), server_default=sa.func.now(), nullable=False),
    )
    op.create_index("ix_snapshot_backups_user_id", "snapshot_backups", ["user_id"])


def downgrade() -> None:
    op.drop_index("ix_snapshot_backups_user_id", table_name="snapshot_backups")
    op.drop_table("snapshot_backups")
    op.drop_index("idx_sync_oplog_user_hlc", table_name="sync_oplog")
    op.drop_table("sync_oplog")
