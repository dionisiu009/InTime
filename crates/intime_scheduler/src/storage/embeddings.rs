use std::collections::{HashMap, HashSet};

use intime_core::{
    AppError, AppErrorCode, EmbeddingUpsertDto, ProjectGravityDto, SemanticEdgeDto,
    GEMINI_EMBEDDING_2_MODEL,
};
use rusqlite::{params, OptionalExtension};

use super::{map_sql_err, now_unix_ts, LocalStorage};

pub fn normalize_l2(vec: &mut [f64]) {
    let norm = vec.iter().map(|v| v * v).sum::<f64>().sqrt();
    if norm > 1e-12 {
        for v in vec.iter_mut() {
            *v /= norm;
        }
    }
}

pub fn cosine_similarity(a: &[f64], b: &[f64]) -> f64 {
    if a.is_empty() || a.len() != b.len() {
        return 0.0;
    }
    let mut dot = 0.0;
    let mut na = 0.0;
    let mut nb = 0.0;
    for (x, y) in a.iter().zip(b.iter()) {
        dot += x * y;
        na += x * x;
        nb += y * y;
    }
    let denom = na.sqrt() * nb.sqrt();
    if denom <= 1e-12 {
        0.0
    } else {
        (dot / denom).clamp(-1.0, 1.0)
    }
}

impl LocalStorage {
    pub fn upsert_object_embedding(
        &self,
        object_id: &str,
        model: &str,
        vector: &[f64],
        content_hash: &str,
    ) -> Result<(), AppError> {
        if model != GEMINI_EMBEDDING_2_MODEL || vector.is_empty() {
            return Err(AppError::with_details(
                AppErrorCode::ValidationFailed,
                format!("Only non-empty vectors from '{GEMINI_EMBEDDING_2_MODEL}' are accepted"),
            ));
        }
        let mut norm_vec = vector.to_vec();
        normalize_l2(&mut norm_vec);
        let json = serde_json::to_string(&norm_vec)
            .map_err(|e| AppError::with_details(AppErrorCode::SerializationError, e.to_string()))?;
        let now = now_unix_ts();
        self.conn
            .execute(
                "INSERT INTO object_embeddings (object_id, model, dim, vector_json, content_hash, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(object_id) DO UPDATE SET
                   model = excluded.model,
                   dim = excluded.dim,
                   vector_json = excluded.vector_json,
                   content_hash = excluded.content_hash,
                   updated_at = excluded.updated_at",
                params![object_id, model, norm_vec.len() as i64, json, content_hash, now],
            )
            .map_err(map_sql_err)?;
        Ok(())
    }

    pub fn upsert_object_embeddings_batch(
        &mut self,
        items: &[EmbeddingUpsertDto],
    ) -> Result<usize, AppError> {
        let now = now_unix_ts();
        let tx = self.conn.unchecked_transaction().map_err(map_sql_err)?;
        let mut written = 0usize;
        {
            let mut stmt = tx
                .prepare(
                    "INSERT INTO object_embeddings (object_id, model, dim, vector_json, content_hash, updated_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                     ON CONFLICT(object_id) DO UPDATE SET
                       model = excluded.model,
                       dim = excluded.dim,
                       vector_json = excluded.vector_json,
                       content_hash = excluded.content_hash,
                       updated_at = excluded.updated_at",
                )
                .map_err(map_sql_err)?;

            for item in items {
                if item.model != GEMINI_EMBEDDING_2_MODEL || item.vector.is_empty() {
                    continue;
                }
                let mut norm_vec = item.vector.clone();
                normalize_l2(&mut norm_vec);
                let json = serde_json::to_string(&norm_vec).map_err(|e| {
                    AppError::with_details(AppErrorCode::SerializationError, e.to_string())
                })?;
                stmt.execute(params![
                    item.object_id,
                    GEMINI_EMBEDDING_2_MODEL,
                    norm_vec.len() as i64,
                    json,
                    item.content_hash,
                    now
                ])
                .map_err(map_sql_err)?;
                written += 1;
            }
        }
        tx.commit().map_err(map_sql_err)?;
        Ok(written)
    }

    pub fn list_embedded_hashes(&self) -> Result<HashMap<String, (String, String)>, AppError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT object_id, model, content_hash
                 FROM object_embeddings
                 WHERE model = ?1",
            )
            .map_err(map_sql_err)?;
        let rows = stmt
            .query_map(params![GEMINI_EMBEDDING_2_MODEL], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                ))
            })
            .map_err(map_sql_err)?;
        let mut map = HashMap::new();
        for row in rows {
            let (id, model, hash) = row.map_err(map_sql_err)?;
            map.insert(id, (model, hash));
        }
        Ok(map)
    }

    /// Loads ONLY real vectors produced by `gemini-embedding-2-preview`.
    /// Objects without a stored `gemini-embedding-2-preview` embedding are skipped cleanly
    /// so we never mix incompatible vector spaces or synthesize fake local similarities.
    fn load_object_vectors(&self) -> Result<Vec<(String, String, String, Vec<f64>)>, AppError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT o.id, o.project_id, e.model, e.vector_json
                 FROM objects o
                 INNER JOIN object_embeddings e ON e.object_id = o.id
                 WHERE o.deleted_at IS NULL
                   AND e.model = ?1",
            )
            .map_err(map_sql_err)?;
        let rows = stmt
            .query_map(params![GEMINI_EMBEDDING_2_MODEL], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                ))
            })
            .map_err(map_sql_err)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(map_sql_err)?;

        let mut out = Vec::with_capacity(rows.len());
        for (id, project_id, model, json_str) in rows {
            if model != GEMINI_EMBEDDING_2_MODEL {
                continue;
            }
            if let Ok(mut parsed) = serde_json::from_str::<Vec<f64>>(&json_str) {
                if !parsed.is_empty() {
                    normalize_l2(&mut parsed);
                    out.push((id, project_id, model, parsed));
                }
            }
        }
        Ok(out)
    }

    pub fn list_semantic_edges(&self, min_similarity: f64) -> Result<Vec<SemanticEdgeDto>, AppError> {
        let vectors = self.load_object_vectors()?;
        if vectors.len() < 2 {
            return Ok(Vec::new());
        }
        let threshold = min_similarity.clamp(0.50, 0.99);

        let mut explicit: HashSet<(String, String)> = HashSet::new();
        let mut rel_stmt = self
            .conn
            .prepare("SELECT parent_id, child_id FROM object_relations")
            .map_err(map_sql_err)?;
        let rel_rows = rel_stmt
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
            .map_err(map_sql_err)?;
        for r in rel_rows {
            let (a, b) = r.map_err(map_sql_err)?;
            if a < b {
                explicit.insert((a, b));
            } else {
                explicit.insert((b, a));
            }
        }

        let mut out = Vec::new();
        for i in 0..vectors.len() {
            let (ref id_a, _, ref model_a, ref vec_a) = vectors[i];
            for j in (i + 1)..vectors.len() {
                let (ref id_b, _, ref model_b, ref vec_b) = vectors[j];
                if model_a != GEMINI_EMBEDDING_2_MODEL
                    || model_a != model_b
                    || vec_a.len() != vec_b.len()
                {
                    continue;
                }
                let pair = if id_a < id_b {
                    (id_a.clone(), id_b.clone())
                } else {
                    (id_b.clone(), id_a.clone())
                };
                if explicit.contains(&pair) {
                    continue;
                }
                let sim = cosine_similarity(vec_a, vec_b);
                if sim >= threshold {
                    out.push(SemanticEdgeDto {
                        source_id: id_a.clone(),
                        target_id: id_b.clone(),
                        similarity: (sim * 1000.0).round() / 1000.0,
                        model: model_a.clone(),
                    });
                }
            }
        }
        out.sort_by(|a, b| {
            b.similarity
                .partial_cmp(&a.similarity)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        Ok(out)
    }

    pub fn list_project_gravities(&self) -> Result<Vec<ProjectGravityDto>, AppError> {
        let vectors = self.load_object_vectors()?;
        if vectors.is_empty() {
            return Ok(Vec::new());
        }
        let mut centroids: HashMap<String, Vec<f64>> = HashMap::new();

        for (_, project_id, model, vec) in &vectors {
            if model != GEMINI_EMBEDDING_2_MODEL || project_id == "inbox" || project_id.is_empty() {
                continue;
            }
            let entry = centroids
                .entry(project_id.clone())
                .or_insert_with(|| vec![0.0; vec.len()]);
            if entry.len() == vec.len() {
                for (acc, &v) in entry.iter_mut().zip(vec.iter()) {
                    *acc += v;
                }
            }
        }

        for centroid in centroids.values_mut() {
            normalize_l2(centroid);
        }

        let mut out = Vec::with_capacity(vectors.len());
        for (object_id, _, _, vec) in &vectors {
            let mut best_proj: Option<&str> = None;
            let mut best_sim = 0.0f64;
            for (pid, centroid) in &centroids {
                let sim = cosine_similarity(vec, centroid);
                if sim > best_sim {
                    best_sim = sim;
                    best_proj = Some(pid.as_str());
                }
            }
            if let Some(pid) = best_proj {
                out.push(ProjectGravityDto {
                    object_id: object_id.clone(),
                    project_id: pid.to_string(),
                    similarity: (best_sim * 1000.0).round() / 1000.0,
                });
            }
        }
        Ok(out)
    }

    pub fn pin_semantic_edge(&self, source_id: &str, target_id: &str) -> Result<(), AppError> {
        let exists_a: Option<String> = self
            .conn
            .query_row(
                "SELECT id FROM objects WHERE id = ?1 AND deleted_at IS NULL",
                params![source_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(map_sql_err)?;
        let exists_b: Option<String> = self
            .conn
            .query_row(
                "SELECT id FROM objects WHERE id = ?1 AND deleted_at IS NULL",
                params![target_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(map_sql_err)?;
        if exists_a.is_none() || exists_b.is_none() {
            return Err(AppError::new(AppErrorCode::NotFound));
        }
        self.link_object_relation(source_id, target_id)?;
        self.conn
            .execute(
                "INSERT OR IGNORE INTO graph_edges (source_id, target_id, relation_type, w_sem)
                 VALUES (?1, ?2, 'References', 1.0)",
                params![source_id, target_id],
            )
            .map_err(map_sql_err)?;
        Ok(())
    }
}
