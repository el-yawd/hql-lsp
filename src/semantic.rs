use std::collections::HashMap;
use tower_lsp::lsp_types::*;
use tree_sitter::{Node, Tree};

use crate::parser::node_kinds;

/// Represents a symbol in the HQL document
#[derive(Debug, Clone)]
pub struct Symbol {
    pub name: String,
    pub kind: SymbolType,
    pub range: tree_sitter::Range,
    pub selection_range: tree_sitter::Range,
    pub children: Vec<Symbol>,
    pub type_info: Option<String>,
    pub documentation: Option<String>,
}

/// Types of symbols in HQL
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SymbolType {
    Schema,
    Node,
    Edge,
    Vector,
    Query,
    Field,
    Parameter,
    Variable,
    Migration,
}

impl SymbolType {
    pub fn to_lsp_kind(&self) -> SymbolKind {
        match self {
            SymbolType::Schema => SymbolKind::NAMESPACE,
            SymbolType::Node => SymbolKind::CLASS,
            SymbolType::Edge => SymbolKind::INTERFACE,
            SymbolType::Vector => SymbolKind::STRUCT,
            SymbolType::Query => SymbolKind::FUNCTION,
            SymbolType::Field => SymbolKind::FIELD,
            SymbolType::Parameter => SymbolKind::VARIABLE,
            SymbolType::Variable => SymbolKind::VARIABLE,
            SymbolType::Migration => SymbolKind::EVENT,
        }
    }

    pub fn to_completion_kind(&self) -> CompletionItemKind {
        match self {
            SymbolType::Schema => CompletionItemKind::MODULE,
            SymbolType::Node => CompletionItemKind::CLASS,
            SymbolType::Edge => CompletionItemKind::INTERFACE,
            SymbolType::Vector => CompletionItemKind::STRUCT,
            SymbolType::Query => CompletionItemKind::FUNCTION,
            SymbolType::Field => CompletionItemKind::FIELD,
            SymbolType::Parameter => CompletionItemKind::VARIABLE,
            SymbolType::Variable => CompletionItemKind::VARIABLE,
            SymbolType::Migration => CompletionItemKind::EVENT,
        }
    }
}

/// Scope for tracking variable bindings within queries
#[derive(Debug, Clone)]
pub struct Scope {
    pub variables: HashMap<String, VariableInfo>,
    pub parent: Option<Box<Scope>>,
}

#[derive(Debug, Clone)]
pub struct VariableInfo {
    pub name: String,
    pub range: tree_sitter::Range,
    pub type_hint: Option<String>,
}

impl Scope {
    pub fn new() -> Self {
        Self {
            variables: HashMap::new(),
            parent: None,
        }
    }

    pub fn with_parent(parent: Scope) -> Self {
        Self {
            variables: HashMap::new(),
            parent: Some(Box::new(parent)),
        }
    }

    pub fn define(&mut self, name: String, info: VariableInfo) {
        self.variables.insert(name, info);
    }

    pub fn lookup(&self, name: &str) -> Option<&VariableInfo> {
        self.variables
            .get(name)
            .or_else(|| self.parent.as_ref().and_then(|p| p.lookup(name)))
    }
}

impl Default for Scope {
    fn default() -> Self {
        Self::new()
    }
}

/// Semantic analyzer for HQL documents
#[derive(Debug)]
pub struct SemanticAnalyzer {
    /// All symbols in the document
    pub symbols: Vec<Symbol>,
    /// Node type definitions (N::TypeName)
    pub node_types: HashMap<String, Symbol>,
    /// Edge type definitions (E::TypeName)
    pub edge_types: HashMap<String, Symbol>,
    /// Vector type definitions (V::TypeName)
    pub vector_types: HashMap<String, Symbol>,
    /// Query definitions
    pub queries: HashMap<String, Symbol>,
    /// Schema version
    pub schema_version: Option<u32>,
    /// Errors found during analysis
    pub errors: Vec<SemanticError>,
}

#[derive(Debug, Clone)]
pub struct SemanticError {
    pub message: String,
    pub range: tree_sitter::Range,
    pub severity: DiagnosticSeverity,
}

impl SemanticAnalyzer {
    pub fn new() -> Self {
        Self {
            symbols: Vec::new(),
            node_types: HashMap::new(),
            edge_types: HashMap::new(),
            vector_types: HashMap::new(),
            queries: HashMap::new(),
            schema_version: None,
            errors: Vec::new(),
        }
    }

    /// Analyze a parsed tree
    pub fn analyze(&mut self, tree: &Tree, source: &str) {
        let root = tree.root_node();
        self.visit_node(root, source);
    }

    fn visit_node(&mut self, node: Node, source: &str) {
        match node.kind() {
            node_kinds::SCHEMA_DEF => self.analyze_schema(node, source),
            node_kinds::QUERY_DEF => self.analyze_query(node, source),
            node_kinds::MIGRATION_DEF => self.analyze_migration(node, source),
            _ => {
                // Visit children
                let mut cursor = node.walk();
                for child in node.children(&mut cursor) {
                    self.visit_node(child, source);
                }
            }
        }
    }

    fn analyze_schema(&mut self, node: Node, source: &str) {
        let mut cursor = node.walk();

        // Get schema version
        for child in node.children(&mut cursor) {
            match child.kind() {
                node_kinds::SCHEMA_VERSION => {
                    if let Some(version_node) = child.child(0) {
                        if let Ok(version) = self.node_text(version_node, source).parse::<u32>() {
                            self.schema_version = Some(version);
                        }
                    }
                }
                node_kinds::NODE_DEF => self.analyze_node_def(child, source),
                node_kinds::EDGE_DEF => self.analyze_edge_def(child, source),
                node_kinds::VECTOR_DEF => self.analyze_vector_def(child, source),
                _ => {}
            }
        }
    }

    fn analyze_node_def(&mut self, node: Node, source: &str) {
        let mut name = String::new();
        let mut fields = Vec::new();
        let mut cursor = node.walk();

        for child in node.children(&mut cursor) {
            match child.kind() {
                node_kinds::IDENTIFIER_UPPER => {
                    name = self.node_text(child, source);
                }
                node_kinds::NODE_BODY => {
                    fields = self.analyze_field_defs(child, source);
                }
                _ => {}
            }
        }

        if !name.is_empty() {
            let symbol = Symbol {
                name: name.clone(),
                kind: SymbolType::Node,
                range: node.range(),
                selection_range: node.range(),
                children: fields,
                type_info: Some("Node".to_string()),
                documentation: None,
            };
            self.node_types.insert(name, symbol.clone());
            self.symbols.push(symbol);
        }
    }

    fn analyze_edge_def(&mut self, node: Node, source: &str) {
        let mut name = String::new();
        let mut fields = Vec::new();
        let mut from_type = None;
        let mut to_type = None;
        let mut cursor = node.walk();

        for child in node.children(&mut cursor) {
            match child.kind() {
                node_kinds::IDENTIFIER_UPPER => {
                    if name.is_empty() {
                        name = self.node_text(child, source);
                    }
                }
                node_kinds::EDGE_BODY => {
                    let mut body_cursor = child.walk();
                    for body_child in child.children(&mut body_cursor) {
                        match body_child.kind() {
                            node_kinds::IDENTIFIER_UPPER => {
                                let type_name = self.node_text(body_child, source);
                                // Check previous sibling for From: or To:
                                if let Some(prev) = body_child.prev_sibling() {
                                    let prev_text = self.node_text(prev, source);
                                    if prev_text == "From:" {
                                        from_type = Some(type_name);
                                    } else if prev_text == "To:" {
                                        to_type = Some(type_name);
                                    }
                                }
                            }
                            node_kinds::PROPERTIES => {
                                fields = self.analyze_field_defs(body_child, source);
                            }
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
        }

        if !name.is_empty() {
            let doc = match (&from_type, &to_type) {
                (Some(f), Some(t)) => Some(format!("Edge from {} to {}", f, t)),
                _ => None,
            };

            let symbol = Symbol {
                name: name.clone(),
                kind: SymbolType::Edge,
                range: node.range(),
                selection_range: node.range(),
                children: fields,
                type_info: Some("Edge".to_string()),
                documentation: doc,
            };
            self.edge_types.insert(name, symbol.clone());
            self.symbols.push(symbol);
        }
    }

    fn analyze_vector_def(&mut self, node: Node, source: &str) {
        let mut name = String::new();
        let mut fields = Vec::new();
        let mut cursor = node.walk();

        for child in node.children(&mut cursor) {
            match child.kind() {
                node_kinds::IDENTIFIER_UPPER => {
                    name = self.node_text(child, source);
                }
                node_kinds::NODE_BODY => {
                    fields = self.analyze_field_defs(child, source);
                }
                _ => {}
            }
        }

        if !name.is_empty() {
            let symbol = Symbol {
                name: name.clone(),
                kind: SymbolType::Vector,
                range: node.range(),
                selection_range: node.range(),
                children: fields,
                type_info: Some("Vector".to_string()),
                documentation: None,
            };
            self.vector_types.insert(name, symbol.clone());
            self.symbols.push(symbol);
        }
    }

    fn analyze_field_defs(&mut self, node: Node, source: &str) -> Vec<Symbol> {
        let mut fields = Vec::new();
        let mut cursor = node.walk();

        for child in node.children(&mut cursor) {
            if child.kind() == node_kinds::FIELD_DEFS {
                let mut inner_cursor = child.walk();
                for field_node in child.children(&mut inner_cursor) {
                    if field_node.kind() == node_kinds::FIELD_DEF {
                        if let Some(field) = self.analyze_field_def(field_node, source) {
                            fields.push(field);
                        }
                    }
                }
            } else if child.kind() == node_kinds::FIELD_DEF {
                if let Some(field) = self.analyze_field_def(child, source) {
                    fields.push(field);
                }
            }
        }

        fields
    }

    fn analyze_field_def(&mut self, node: Node, source: &str) -> Option<Symbol> {
        let mut name = String::new();
        let mut type_info = None;
        let mut cursor = node.walk();

        for child in node.children(&mut cursor) {
            match child.kind() {
                node_kinds::IDENTIFIER => {
                    name = self.node_text(child, source);
                }
                node_kinds::PARAM_TYPE => {
                    type_info = Some(self.node_text(child, source));
                }
                _ => {}
            }
        }

        if !name.is_empty() {
            Some(Symbol {
                name,
                kind: SymbolType::Field,
                range: node.range(),
                selection_range: node.range(),
                children: Vec::new(),
                type_info,
                documentation: None,
            })
        } else {
            None
        }
    }

    fn analyze_query(&mut self, node: Node, source: &str) {
        let mut name = String::new();
        let mut params = Vec::new();
        let mut cursor = node.walk();

        for child in node.children(&mut cursor) {
            match child.kind() {
                node_kinds::IDENTIFIER => {
                    if name.is_empty() {
                        name = self.node_text(child, source);
                    }
                }
                node_kinds::QUERY_PARAMS => {
                    params = self.analyze_query_params(child, source);
                }
                node_kinds::QUERY_BODY => {
                    // Analyze query body for variable references
                    self.analyze_query_body(child, source);
                }
                _ => {}
            }
        }

        if !name.is_empty() {
            let param_str = params
                .iter()
                .map(|p| {
                    if let Some(t) = &p.type_info {
                        format!("{}: {}", p.name, t)
                    } else {
                        p.name.clone()
                    }
                })
                .collect::<Vec<_>>()
                .join(", ");

            let symbol = Symbol {
                name: name.clone(),
                kind: SymbolType::Query,
                range: node.range(),
                selection_range: node.range(),
                children: params,
                type_info: Some(format!("QUERY({})", param_str)),
                documentation: None,
            };
            self.queries.insert(name, symbol.clone());
            self.symbols.push(symbol);
        }
    }

    fn analyze_query_params(&mut self, node: Node, source: &str) -> Vec<Symbol> {
        let mut params = Vec::new();
        let mut cursor = node.walk();

        for child in node.children(&mut cursor) {
            if child.kind() == node_kinds::PARAM_DEF {
                if let Some(param) = self.analyze_param_def(child, source) {
                    params.push(param);
                }
            }
        }

        params
    }

    fn analyze_param_def(&mut self, node: Node, source: &str) -> Option<Symbol> {
        let mut name = String::new();
        let mut type_info = None;
        let mut is_optional = false;
        let mut cursor = node.walk();

        for child in node.children(&mut cursor) {
            match child.kind() {
                node_kinds::IDENTIFIER => {
                    name = self.node_text(child, source);
                }
                node_kinds::PARAM_TYPE => {
                    type_info = Some(self.node_text(child, source));
                }
                "optional_param" => {
                    is_optional = true;
                }
                _ => {}
            }
        }

        if !name.is_empty() {
            let type_str = if is_optional {
                type_info.map(|t| format!("{}?", t))
            } else {
                type_info
            };

            Some(Symbol {
                name,
                kind: SymbolType::Parameter,
                range: node.range(),
                selection_range: node.range(),
                children: Vec::new(),
                type_info: type_str,
                documentation: None,
            })
        } else {
            None
        }
    }

    fn analyze_query_body(&mut self, node: Node, source: &str) {
        let mut cursor = node.walk();

        for child in node.children(&mut cursor) {
            match child.kind() {
                node_kinds::GET_STMT => {
                    self.analyze_get_stmt(child, source);
                }
                node_kinds::FOR_LOOP => {
                    self.analyze_for_loop(child, source);
                }
                _ => {}
            }
        }
    }

    fn analyze_get_stmt(&mut self, node: Node, source: &str) {
        // Get statement: identifier <- expression
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            if child.kind() == node_kinds::IDENTIFIER {
                let var_name = self.node_text(child, source);
                // Variable is defined here - could track for go-to-definition
                let _ = var_name; // Placeholder for future use
            }
        }
    }

    fn analyze_for_loop(&mut self, node: Node, source: &str) {
        // FOR identifier IN collection { body }
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            if child.kind() == node_kinds::QUERY_BODY {
                self.analyze_query_body(child, source);
            }
        }
    }

    fn analyze_migration(&mut self, node: Node, source: &str) {
        let mut from_version = None;
        let mut to_version = None;
        let mut cursor = node.walk();

        for child in node.children(&mut cursor) {
            if child.kind() == node_kinds::SCHEMA_VERSION {
                if let Some(version_node) = child.child(0) {
                    if let Ok(version) = self.node_text(version_node, source).parse::<u32>() {
                        if from_version.is_none() {
                            from_version = Some(version);
                        } else {
                            to_version = Some(version);
                        }
                    }
                }
            }
        }

        if let (Some(from), Some(to)) = (from_version, to_version) {
            let symbol = Symbol {
                name: format!("Migration {} -> {}", from, to),
                kind: SymbolType::Migration,
                range: node.range(),
                selection_range: node.range(),
                children: Vec::new(),
                type_info: Some("Migration".to_string()),
                documentation: Some(format!("Schema migration from version {} to {}", from, to)),
            };
            self.symbols.push(symbol);
        }
    }

    fn node_text(&self, node: Node, source: &str) -> String {
        source[node.byte_range()].to_string()
    }

    /// Get all defined type names (nodes, edges, vectors)
    pub fn get_all_types(&self) -> Vec<&Symbol> {
        let mut types: Vec<&Symbol> = Vec::new();
        types.extend(self.node_types.values());
        types.extend(self.edge_types.values());
        types.extend(self.vector_types.values());
        types
    }

    /// Look up a type by name
    pub fn lookup_type(&self, name: &str) -> Option<&Symbol> {
        self.node_types
            .get(name)
            .or_else(|| self.edge_types.get(name))
            .or_else(|| self.vector_types.get(name))
    }

    /// Get fields for a type
    pub fn get_type_fields(&self, type_name: &str) -> Vec<&Symbol> {
        if let Some(symbol) = self.lookup_type(type_name) {
            symbol.children.iter().collect()
        } else {
            Vec::new()
        }
    }
}

impl Default for SemanticAnalyzer {
    fn default() -> Self {
        Self::new()
    }
}
