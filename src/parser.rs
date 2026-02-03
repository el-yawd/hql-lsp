use tree_sitter::{Language, Tree};

/// Wrapper around tree-sitter parser for HQL
pub struct Parser {
    parser: tree_sitter::Parser,
}

impl Parser {
    /// Create a new HQL parser
    pub fn new() -> Self {
        let mut parser = tree_sitter::Parser::new();
        let language: Language = tree_sitter_hql::LANGUAGE.into();
        parser
            .set_language(&language)
            .expect("Failed to load HQL language");

        Self { parser }
    }

    /// Parse HQL source code
    pub fn parse(&mut self, source: &str, old_tree: Option<&Tree>) -> Option<Tree> {
        self.parser.parse(source, old_tree)
    }

    /// Get the tree-sitter language
    pub fn language(&self) -> Language {
        tree_sitter_hql::LANGUAGE.into()
    }
}

impl Default for Parser {
    fn default() -> Self {
        Self::new()
    }
}

/// Node kind constants for HQL
pub mod node_kinds {
    // Top-level definitions
    pub const SOURCE_FILE: &str = "source_file";
    pub const SCHEMA_DEF: &str = "schema_def";
    pub const MIGRATION_DEF: &str = "migration_def";
    pub const QUERY_DEF: &str = "query_def";

    // Schema elements
    pub const NODE_DEF: &str = "node_def";
    pub const EDGE_DEF: &str = "edge_def";
    pub const VECTOR_DEF: &str = "vector_def";
    pub const FIELD_DEF: &str = "field_def";
    pub const FIELD_DEFS: &str = "field_defs";
    pub const NODE_BODY: &str = "node_body";
    pub const EDGE_BODY: &str = "edge_body";
    pub const PROPERTIES: &str = "properties";

    // Query elements
    pub const QUERY_PARAMS: &str = "query_params";
    pub const QUERY_BODY: &str = "query_body";
    pub const PARAM_DEF: &str = "param_def";
    pub const RETURN_STMT: &str = "return_stmt";
    pub const GET_STMT: &str = "get_stmt";
    pub const FOR_LOOP: &str = "for_loop";
    pub const CREATION_STMT: &str = "creation_stmt";

    // Traversal elements
    pub const TRAVERSAL: &str = "traversal";
    pub const ID_TRAVERSAL: &str = "id_traversal";
    pub const ANONYMOUS_TRAVERSAL: &str = "anonymous_traversal";
    pub const START_NODE: &str = "start_node";
    pub const START_EDGE: &str = "start_edge";
    pub const START_VECTOR: &str = "start_vector";
    pub const GRAPH_STEP: &str = "graph_step";
    pub const WHERE_STEP: &str = "where_step";
    pub const STEP: &str = "step";
    pub const LAST_STEP: &str = "last_step";

    // Operations
    pub const ADD_N: &str = "AddN";
    pub const ADD_E: &str = "AddE";
    pub const ADD_V: &str = "AddV";
    pub const BATCH_ADD_V: &str = "BatchAddV";
    pub const SEARCH_VECTOR_START: &str = "search_vector_start";
    pub const BM25_SEARCH: &str = "bm25_search";
    pub const UPDATE: &str = "update";
    pub const DROP: &str = "drop";

    // Identifiers and literals
    pub const IDENTIFIER: &str = "identifier";
    pub const IDENTIFIER_UPPER: &str = "identifier_upper";
    pub const STRING_LITERAL: &str = "string_literal";
    pub const INTEGER: &str = "integer";
    pub const FLOAT: &str = "float";
    pub const BOOLEAN: &str = "boolean";

    // Types
    pub const PARAM_TYPE: &str = "param_type";
    pub const NAMED_TYPE: &str = "named_type";
    pub const ARRAY: &str = "array";
    pub const OBJECT: &str = "object";
    pub const ID_TYPE: &str = "ID_TYPE";
    pub const DATE_TYPE: &str = "date_type";

    // Expressions
    pub const AND: &str = "and";
    pub const OR: &str = "or";
    pub const MATH_FUNCTION_CALL: &str = "math_function_call";
    pub const BOOL_OPERATIONS: &str = "bool_operations";

    // Other
    pub const COMMENT: &str = "comment";
    pub const TYPE_ARGS: &str = "type_args";
    pub const SCHEMA_VERSION: &str = "schema_version";
    pub const OBJECT_STEP: &str = "object_step";
    pub const MAPPING_FIELD: &str = "mapping_field";
    pub const CLOSURE_STEP: &str = "closure_step";
}
