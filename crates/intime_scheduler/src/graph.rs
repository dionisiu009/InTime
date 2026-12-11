use petgraph::graph::{DiGraph, NodeIndex};
use petgraph::visit::EdgeRef;
use petgraph::Direction;
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EdgeRelation {
    Blocks,
    DependsOn,
    References,
    GoalAligned,
}

#[derive(Debug, Clone)]
pub struct GraphEdge {
    pub relation: EdgeRelation,
    pub weight: f64,
}

/// Резидентний орієнтований мультиграф знань (petgraph).
#[derive(Debug, Clone)]
pub struct KnowledgeGraph {
    graph: DiGraph<String, GraphEdge>,
    index_map: HashMap<String, NodeIndex>,
}

impl Default for KnowledgeGraph {
    fn default() -> Self {
        Self::new()
    }
}

impl KnowledgeGraph {
    pub fn new() -> Self {
        Self {
            graph: DiGraph::new(),
            index_map: HashMap::new(),
        }
    }

    pub fn upsert_node(&mut self, entity_id: &str) -> NodeIndex {
        if let Some(&idx) = self.index_map.get(entity_id) {
            return idx;
        }
        let idx = self.graph.add_node(entity_id.to_string());
        self.index_map.insert(entity_id.to_string(), idx);
        idx
    }

    pub fn add_edge(&mut self, from_id: &str, to_id: &str, relation: EdgeRelation, weight: f64) {
        let from = self.upsert_node(from_id);
        let to = self.upsert_node(to_id);
        self.graph.add_edge(from, to, GraphEdge { relation, weight });
    }

    /// Топологічний коефіцієнт блокування P_dep(τ_i) ∈ [0; 1].
    pub fn blocking_score(&self, entity_id: &str, d_max: f64) -> f64 {
        let Some(&idx) = self.index_map.get(entity_id) else {
            return 0.0;
        };
        let sum: f64 = self
            .graph
            .edges_directed(idx, Direction::Outgoing)
            .filter(|e| e.weight().relation == EdgeRelation::Blocks)
            .map(|e| e.weight().weight)
            .sum();
        if d_max <= 0.0 {
            return 0.0;
        }
        (sum / d_max).clamp(0.0, 1.0)
    }

    /// Повертає ідентифікатори завдань-попередників, які блокують entity_id.
    pub fn blockers_of(&self, entity_id: &str) -> Vec<String> {
        let Some(&idx) = self.index_map.get(entity_id) else {
            return Vec::new();
        };
        self.graph
            .edges_directed(idx, Direction::Incoming)
            .filter(|e| e.weight().relation == EdgeRelation::Blocks)
            .map(|e| self.graph[e.source()].clone())
            .collect()
    }
}
