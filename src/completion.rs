use tower_lsp::lsp_types::*;
use tree_sitter::Node;

use crate::document::Document;
use crate::parser::node_kinds;
use crate::semantic::SemanticAnalyzer;

/// HQL keywords for completion
const KEYWORDS: &[(&str, &str)] = &[
    ("QUERY", "Define a new query"),
    ("RETURN", "Return values from a query"),
    ("FOR", "Iterate over a collection"),
    ("IN", "Used with FOR loops"),
    ("WHERE", "Filter results"),
    ("ORDER", "Order results"),
    ("RANGE", "Limit result range"),
    ("UPDATE", "Update entity fields"),
    ("DROP", "Delete an entity"),
    ("EXISTS", "Check if traversal has results"),
    ("AND", "Logical AND"),
    ("OR", "Logical OR"),
    ("DEFAULT", "Set default value"),
    ("AGGREGATE_BY", "Aggregate results by fields"),
    ("GROUP_BY", "Group results by fields"),
];

/// HQL types for completion
const TYPES: &[(&str, &str)] = &[
    ("String", "UTF-8 string type"),
    ("Boolean", "Boolean (true/false)"),
    ("I8", "8-bit signed integer"),
    ("I16", "16-bit signed integer"),
    ("I32", "32-bit signed integer"),
    ("I64", "64-bit signed integer"),
    ("U8", "8-bit unsigned integer"),
    ("U16", "16-bit unsigned integer"),
    ("U32", "32-bit unsigned integer"),
    ("U64", "64-bit unsigned integer"),
    ("U128", "128-bit unsigned integer"),
    ("F32", "32-bit floating point"),
    ("F64", "64-bit floating point"),
    ("ID", "Unique identifier type"),
    ("Date", "Date/timestamp type"),
];

/// Graph traversal methods
const GRAPH_METHODS: &[(&str, &str)] = &[
    ("Out", "Traverse outgoing edges"),
    ("In", "Traverse incoming edges"),
    ("OutE", "Get outgoing edges"),
    ("InE", "Get incoming edges"),
    ("FromN", "Get source node of edge"),
    ("ToN", "Get target node of edge"),
    ("FromV", "Get source vector"),
    ("ToV", "Get target vector"),
];

/// Path finding methods
const PATH_METHODS: &[(&str, &str)] = &[
    ("ShortestPath", "Find shortest path between nodes"),
    (
        "ShortestPathDijkstras",
        "Dijkstra's shortest path algorithm",
    ),
    ("ShortestPathBFS", "BFS shortest path"),
    ("ShortestPathAStar", "A* shortest path algorithm"),
];

/// Creation operations
const CREATION_OPS: &[(&str, &str)] = &[
    ("AddN", "Create a new node"),
    ("AddE", "Create a new edge"),
    ("AddV", "Create a new vector"),
    ("BatchAddV", "Batch create vectors"),
];

/// Search operations
const SEARCH_OPS: &[(&str, &str)] = &[
    ("SearchV", "Vector similarity search"),
    ("SearchBM25", "BM25 text search"),
    ("Embed", "Generate embedding from text"),
    ("RerankRRF", "Rerank with Reciprocal Rank Fusion"),
    ("RerankMMR", "Rerank with Max Marginal Relevance"),
];

/// Boolean comparison operators
const BOOL_OPS: &[(&str, &str)] = &[
    ("GT", "Greater than"),
    ("GTE", "Greater than or equal"),
    ("LT", "Less than"),
    ("LTE", "Less than or equal"),
    ("EQ", "Equal"),
    ("NEQ", "Not equal"),
    ("CONTAINS", "Contains value"),
    ("IS_IN", "Value is in array"),
];

/// Math functions
const MATH_FUNCTIONS: &[(&str, &str)] = &[
    ("ADD", "Addition"),
    ("SUB", "Subtraction"),
    ("MUL", "Multiplication"),
    ("DIV", "Division"),
    ("POW", "Power"),
    ("MOD", "Modulo"),
    ("ABS", "Absolute value"),
    ("SQRT", "Square root"),
    ("LN", "Natural logarithm"),
    ("LOG10", "Base-10 logarithm"),
    ("LOG", "Logarithm"),
    ("EXP", "Exponential"),
    ("CEIL", "Ceiling"),
    ("FLOOR", "Floor"),
    ("ROUND", "Round"),
    ("SIN", "Sine"),
    ("COS", "Cosine"),
    ("TAN", "Tangent"),
    ("ASIN", "Arc sine"),
    ("ACOS", "Arc cosine"),
    ("ATAN", "Arc tangent"),
    ("ATAN2", "Two-argument arc tangent"),
    ("PI", "Pi constant"),
    ("E", "Euler's number"),
    ("MIN", "Minimum"),
    ("MAX", "Maximum"),
    ("SUM", "Sum"),
    ("AVG", "Average"),
    ("COUNT", "Count"),
];

/// Provide completions for a position in the document
pub fn provide_completions(
    document: &Document,
    position: &Position,
    analyzer: &SemanticAnalyzer,
) -> Vec<CompletionItem> {
    let mut completions = Vec::new();

    // Get the context at the cursor position
    let context = get_completion_context(document, position);

    match context {
        CompletionContext::TopLevel => {
            // At top level, suggest schema::, N::, E::, V::, QUERY, MIGRATION
            completions.push(create_completion(
                "schema::",
                CompletionItemKind::MODULE,
                "Define a schema",
                Some("schema::${1:1} {\n\t$0\n}"),
            ));
            completions.push(create_completion(
                "N::",
                CompletionItemKind::CLASS,
                "Define a node type",
                Some("N::${1:TypeName} {\n\t${2:field}: ${3:Type}\n}"),
            ));
            completions.push(create_completion(
                "E::",
                CompletionItemKind::INTERFACE,
                "Define an edge type",
                Some("E::${1:EdgeName} {\n\tFrom: ${2:NodeType},\n\tTo: ${3:NodeType},\n}"),
            ));
            completions.push(create_completion(
                "V::",
                CompletionItemKind::STRUCT,
                "Define a vector type",
                Some("V::${1:VectorName} {\n\t${2:field}: ${3:Type}\n}"),
            ));
            completions.push(create_completion(
                "QUERY",
                CompletionItemKind::FUNCTION,
                "Define a query",
                Some("QUERY ${1:queryName}(${2:params}) =>\n\t$0\nRETURN ${3:result}"),
            ));
            completions.push(create_completion(
                "MIGRATION",
                CompletionItemKind::EVENT,
                "Define a migration",
                Some("MIGRATION ${1:1} -> ${2:2} {\n\t$0\n}"),
            ));
        }
        CompletionContext::InSchema => {
            // Inside schema, suggest N::, E::, V::
            completions.push(create_completion(
                "N::",
                CompletionItemKind::CLASS,
                "Define a node type",
                Some("N::${1:TypeName} {\n\t${2:field}: ${3:Type}\n}"),
            ));
            completions.push(create_completion(
                "E::",
                CompletionItemKind::INTERFACE,
                "Define an edge type",
                Some("E::${1:EdgeName} {\n\tFrom: ${2:NodeType},\n\tTo: ${3:NodeType},\n}"),
            ));
            completions.push(create_completion(
                "V::",
                CompletionItemKind::STRUCT,
                "Define a vector type",
                Some("V::${1:VectorName} {\n\t${2:field}: ${3:Type}\n}"),
            ));
        }
        CompletionContext::InType => {
            // Type position - suggest built-in types
            for (name, doc) in TYPES {
                completions.push(create_completion(
                    name,
                    CompletionItemKind::TYPE_PARAMETER,
                    doc,
                    None,
                ));
            }
        }
        CompletionContext::InQuery => {
            // In query body - suggest keywords, traversals, etc.
            for (name, doc) in KEYWORDS {
                completions.push(create_completion(
                    name,
                    CompletionItemKind::KEYWORD,
                    doc,
                    None,
                ));
            }

            // Add node/edge/vector starts
            completions.push(create_completion(
                "N",
                CompletionItemKind::CLASS,
                "Start from a node",
                Some("N<${1:Type}>(${2:id})"),
            ));
            completions.push(create_completion(
                "E",
                CompletionItemKind::INTERFACE,
                "Start from an edge",
                Some("E<${1:Type}>(${2:id})"),
            ));
            completions.push(create_completion(
                "V",
                CompletionItemKind::STRUCT,
                "Start from a vector",
                Some("V<${1:Type}>(${2:id})"),
            ));

            // Creation operations
            for (name, doc) in CREATION_OPS {
                let snippet = match *name {
                    "AddN" => Some("AddN<${1:Type}>({${2:fields}})"),
                    "AddE" => Some("AddE<${1:Type}>({${2:fields}}) ::To(${3:id}) ::From(${4:id})"),
                    "AddV" => Some("AddV<${1:Type}>(${2:vector}, {${3:fields}})"),
                    "BatchAddV" => Some("BatchAddV<${1:Type}>(${2:collection})"),
                    _ => None,
                };
                completions.push(create_completion(
                    name,
                    CompletionItemKind::FUNCTION,
                    doc,
                    snippet,
                ));
            }

            // Search operations
            for (name, doc) in SEARCH_OPS {
                let snippet = match *name {
                    "SearchV" => Some("SearchV<${1:Type}>(${2:vector}, ${3:count})"),
                    "SearchBM25" => Some("SearchBM25<${1:Type}>(\"${2:query}\", ${3:count})"),
                    "Embed" => Some("Embed(${1:text})"),
                    _ => None,
                };
                completions.push(create_completion(
                    name,
                    CompletionItemKind::FUNCTION,
                    doc,
                    snippet,
                ));
            }

            // Add defined types from analyzer
            for symbol in analyzer.get_all_types() {
                completions.push(CompletionItem {
                    label: symbol.name.clone(),
                    kind: Some(symbol.kind.to_completion_kind()),
                    detail: symbol.type_info.clone(),
                    documentation: symbol.documentation.clone().map(|d| {
                        Documentation::MarkupContent(MarkupContent {
                            kind: MarkupKind::Markdown,
                            value: d,
                        })
                    }),
                    ..Default::default()
                });
            }

            // Add defined queries
            for (name, symbol) in &analyzer.queries {
                completions.push(CompletionItem {
                    label: name.clone(),
                    kind: Some(CompletionItemKind::FUNCTION),
                    detail: symbol.type_info.clone(),
                    ..Default::default()
                });
            }
        }
        CompletionContext::InTraversal => {
            // After :: in traversal - suggest graph methods
            for (name, doc) in GRAPH_METHODS {
                let snippet = Some(format!("{}<${{1:Type}}>", name));
                completions.push(create_completion(
                    name,
                    CompletionItemKind::METHOD,
                    doc,
                    snippet.as_deref(),
                ));
            }

            for (name, doc) in PATH_METHODS {
                completions.push(create_completion(
                    name,
                    CompletionItemKind::METHOD,
                    doc,
                    None,
                ));
            }

            // Object mapping
            completions.push(create_completion(
                "{",
                CompletionItemKind::SNIPPET,
                "Object mapping",
                Some("{${1:field}: ${2:value}}"),
            ));

            // WHERE clause
            completions.push(create_completion(
                "WHERE",
                CompletionItemKind::KEYWORD,
                "Filter condition",
                Some("WHERE(${1:condition})"),
            ));

            // Other steps
            completions.push(create_completion(
                "ORDER",
                CompletionItemKind::KEYWORD,
                "Order results",
                Some("ORDER<${1|Asc,Desc|}>(${2:field})"),
            ));
            completions.push(create_completion(
                "RANGE",
                CompletionItemKind::KEYWORD,
                "Limit range",
                Some("RANGE(${1:start}, ${2:end})"),
            ));
            completions.push(create_completion(
                "COUNT",
                CompletionItemKind::FUNCTION,
                "Count results",
                None,
            ));
            completions.push(create_completion(
                "UPDATE",
                CompletionItemKind::FUNCTION,
                "Update fields",
                Some("UPDATE({${1:field}: ${2:value}})"),
            ));
        }
        CompletionContext::InCondition => {
            // In WHERE or boolean context - suggest boolean operators
            for (name, doc) in BOOL_OPS {
                let snippet = Some(format!("{}(${{1:field}}, ${{2:value}})", name));
                completions.push(create_completion(
                    name,
                    CompletionItemKind::OPERATOR,
                    doc,
                    snippet.as_deref(),
                ));
            }

            completions.push(create_completion(
                "AND",
                CompletionItemKind::OPERATOR,
                "Logical AND",
                Some("AND(${1:cond1}, ${2:cond2})"),
            ));
            completions.push(create_completion(
                "OR",
                CompletionItemKind::OPERATOR,
                "Logical OR",
                Some("OR(${1:cond1}, ${2:cond2})"),
            ));
            completions.push(create_completion(
                "EXISTS",
                CompletionItemKind::OPERATOR,
                "Check existence",
                Some("EXISTS(${1:traversal})"),
            ));
        }
        CompletionContext::InMath => {
            // Math context - suggest math functions
            for (name, doc) in MATH_FUNCTIONS {
                let snippet = if *name == "PI" || *name == "E" {
                    None
                } else {
                    Some(format!("{}(${{1:args}})", name))
                };
                completions.push(create_completion(
                    name,
                    CompletionItemKind::FUNCTION,
                    doc,
                    snippet.as_deref(),
                ));
            }
        }
        CompletionContext::TypeArgument => {
            // Inside < > for type - suggest defined types
            for symbol in analyzer.get_all_types() {
                completions.push(CompletionItem {
                    label: symbol.name.clone(),
                    kind: Some(symbol.kind.to_completion_kind()),
                    detail: symbol.type_info.clone(),
                    ..Default::default()
                });
            }
        }
        CompletionContext::AfterAssignmentStart => {
            // After `identifier <` - suggest assignment operator
            completions.push(create_completion(
                "<-",
                CompletionItemKind::OPERATOR,
                "Assignment operator",
                Some("- "),
            ));
        }
        CompletionContext::FieldAccess(type_name) => {
            // After a variable reference - suggest fields
            let fields = analyzer.get_type_fields(&type_name);
            for field in fields {
                completions.push(CompletionItem {
                    label: field.name.clone(),
                    kind: Some(CompletionItemKind::FIELD),
                    detail: field.type_info.clone(),
                    ..Default::default()
                });
            }
        }
        CompletionContext::Unknown => {
            // Default: suggest everything relevant
            for (name, doc) in KEYWORDS {
                completions.push(create_completion(
                    name,
                    CompletionItemKind::KEYWORD,
                    doc,
                    None,
                ));
            }
        }
    }

    completions
}

/// Completion context based on cursor position
#[derive(Debug)]
enum CompletionContext {
    TopLevel,
    InSchema,
    InType,
    InQuery,
    InTraversal,
    InCondition,
    InMath,
    TypeArgument,
    /// After `identifier <` - should suggest `<-` for assignment
    AfterAssignmentStart,
    #[allow(dead_code)]
    FieldAccess(String),
    Unknown,
}

/// Determine the completion context from cursor position
fn get_completion_context(document: &Document, position: &Position) -> CompletionContext {
    let Some(tree) = &document.tree else {
        return CompletionContext::Unknown;
    };

    let Some(offset) = document.position_to_offset(position) else {
        return CompletionContext::Unknown;
    };

    let source = document.text();

    // Check for assignment pattern: `identifier <` at cursor
    // This handles the case where user types `user <` and we should suggest `<-`
    if let Some(context) = check_assignment_context(&source, offset) {
        return context;
    }

    // Find the node at the cursor position
    let root = tree.root_node();
    let node = find_node_at_offset(root, offset);

    if let Some(n) = node {
        determine_context_from_node(n, &source)
    } else {
        CompletionContext::TopLevel
    }
}

/// Check if we're in an assignment context (e.g., `identifier <`)
fn check_assignment_context(source: &str, offset: usize) -> Option<CompletionContext> {
    // Get text before cursor
    let before_cursor = &source[..offset];
    let trimmed = before_cursor.trim_end();

    // Check if it ends with `<` preceded by an identifier and whitespace
    // Pattern: identifier followed by whitespace followed by `<`
    if trimmed.ends_with('<') {
        let before_angle = trimmed[..trimmed.len() - 1].trim_end();

        // Check if what's before the `<` is an identifier (not a keyword like N, E, V, AddN, etc.)
        if let Some(last_word) = before_angle.split_whitespace().last() {
            // If it's a lowercase identifier (variable name), suggest assignment
            // Keywords like N, E, V, AddN, SearchV start with uppercase
            let first_char = last_word.chars().next()?;
            if first_char.is_lowercase()
                && last_word.chars().all(|c| c.is_alphanumeric() || c == '_')
            {
                return Some(CompletionContext::AfterAssignmentStart);
            }
        }
    }

    None
}

fn find_node_at_offset(node: Node, offset: usize) -> Option<Node> {
    if offset < node.start_byte() || offset > node.end_byte() {
        return None;
    }

    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if let Some(found) = find_node_at_offset(child, offset) {
            return Some(found);
        }
    }

    Some(node)
}

fn determine_context_from_node(node: Node, _source: &str) -> CompletionContext {
    let kind = node.kind();

    // Check ancestors to determine context
    let mut current = Some(node);
    while let Some(n) = current {
        match n.kind() {
            node_kinds::SCHEMA_DEF => return CompletionContext::InSchema,
            node_kinds::QUERY_DEF | node_kinds::QUERY_BODY => return CompletionContext::InQuery,
            node_kinds::PARAM_TYPE | node_kinds::FIELD_DEF => {
                // Check if we're in the type position
                if kind == node_kinds::IDENTIFIER || kind == ":" {
                    return CompletionContext::InType;
                }
            }
            node_kinds::TRAVERSAL | node_kinds::ID_TRAVERSAL | node_kinds::ANONYMOUS_TRAVERSAL => {
                return CompletionContext::InTraversal;
            }
            node_kinds::WHERE_STEP
            | node_kinds::AND
            | node_kinds::OR
            | node_kinds::BOOL_OPERATIONS => {
                return CompletionContext::InCondition;
            }
            node_kinds::MATH_FUNCTION_CALL => return CompletionContext::InMath,
            node_kinds::TYPE_ARGS => return CompletionContext::TypeArgument,
            _ => {}
        }
        current = n.parent();
    }

    // Check if at root level
    if node.kind() == node_kinds::SOURCE_FILE {
        CompletionContext::TopLevel
    } else {
        CompletionContext::Unknown
    }
}

/// Create a completion item
fn create_completion(
    label: &str,
    kind: CompletionItemKind,
    detail: &str,
    snippet: Option<&str>,
) -> CompletionItem {
    CompletionItem {
        label: label.to_string(),
        kind: Some(kind),
        detail: Some(detail.to_string()),
        insert_text: snippet.map(String::from),
        insert_text_format: snippet.map(|_| InsertTextFormat::SNIPPET),
        ..Default::default()
    }
}
