use petgraph::graph::{DiGraph, NodeIndex};
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub enum EdgeRelation {
    Blocks,
    DependsOn,
    References,
    GoalAligned,
}

#[derive(Debug, Clone)]
pub struct GraphEdge {
    pub relation: EdgeRelation,
    pub weight: f32,
}

/// Резидентний орієнтований мультиграф знань (petgraph).
pub struct KnowledgeGraph {
    graph: DiGraph<String, GraphEdge>,
    index_map: HashMap<String, NodeIndex>,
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

    pub fn add_edge(&mut self, from_id: &str, to_id: &str, edge: GraphEdge) {
        let from = self.upsert_node(from_id);
        let to = self.upsert_node(to_id);
        self.graph.add_edge(from, to, edge);
    }
}
