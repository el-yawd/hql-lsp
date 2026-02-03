use tower_lsp::lsp_types::*;
use tree_sitter::Node;

use crate::document::Document;
use crate::parser::node_kinds;
use crate::semantic::SemanticAnalyzer;

/// Find the definition location for an identifier
pub fn find_definition(
    document: &Document,
    position: &Position,
    analyzer: &SemanticAnalyzer,
) -> Option<Location> {
    let tree = document.tree.as_ref()?;
    let offset = document.position_to_offset(position)?;

    let root = tree.root_node();
    let node = find_deepest_node_at_offset(root, offset)?;

    let source = document.text();
    find_definition_location(node, &source, analyzer, document)
}

/// Find all references to a symbol
pub fn find_references(
    document: &Document,
    position: &Position,
    analyzer: &SemanticAnalyzer,
    include_declaration: bool,
) -> Vec<Location> {
    let Some(tree) = &document.tree else {
        return Vec::new();
    };

    let Some(offset) = document.position_to_offset(position) else {
        return Vec::new();
    };

    let root = tree.root_node();
    let Some(node) = find_deepest_node_at_offset(root, offset) else {
        return Vec::new();
    };

    let source = document.text();
    let text = &source[node.byte_range()];

    let mut references = Vec::new();

    // Collect all references based on the type of symbol
    match node.kind() {
        node_kinds::IDENTIFIER_UPPER => {
            // Type reference - find all uses of this type
            collect_type_references(root, text, document, &mut references, include_declaration);
        }
        node_kinds::IDENTIFIER => {
            // Variable or query reference
            if analyzer.queries.contains_key(text) {
                // Query reference
                collect_query_references(root, text, document, &mut references, include_declaration);
            } else {
                // Variable reference - scope-limited
                if let Some(scope_node) = find_containing_query(node) {
                    collect_variable_references(
                        scope_node,
                        text,
                        document,
                        &mut references,
                        include_declaration,
                    );
                }
            }
        }
        _ => {}
    }

    references
}

fn find_deepest_node_at_offset(node: Node, offset: usize) -> Option<Node> {
    if offset < node.start_byte() || offset > node.end_byte() {
        return None;
    }

    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if let Some(found) = find_deepest_node_at_offset(child, offset) {
            return Some(found);
        }
    }

    Some(node)
}

fn find_definition_location(
    node: Node,
    source: &str,
    analyzer: &SemanticAnalyzer,
    document: &Document,
) -> Option<Location> {
    let text = &source[node.byte_range()];

    match node.kind() {
        node_kinds::IDENTIFIER_UPPER => {
            // Type reference - look up in analyzer
            if let Some(symbol) = analyzer.lookup_type(text) {
                let range = document.ts_range_to_lsp_range(symbol.range);
                return Some(Location {
                    uri: document.uri.clone(),
                    range,
                });
            }
        }
        node_kinds::IDENTIFIER => {
            // Check if it's a query name
            if let Some(symbol) = analyzer.queries.get(text) {
                let range = document.ts_range_to_lsp_range(symbol.range);
                return Some(Location {
                    uri: document.uri.clone(),
                    range,
                });
            }

            // Check if it's a variable - find its assignment
            if let Some(def_node) = find_variable_definition(node, text, source) {
                let range = document.ts_range_to_lsp_range(def_node.range());
                return Some(Location {
                    uri: document.uri.clone(),
                    range,
                });
            }

            // Check if it's a parameter
            if let Some(param_node) = find_parameter_definition(node, text, source) {
                let range = document.ts_range_to_lsp_range(param_node.range());
                return Some(Location {
                    uri: document.uri.clone(),
                    range,
                });
            }
        }
        node_kinds::TYPE_ARGS => {
            // Type in angle brackets - look for the type name
            let mut cursor = node.walk();
            for child in node.children(&mut cursor) {
                if child.kind() == node_kinds::IDENTIFIER_UPPER {
                    let type_name = &source[child.byte_range()];
                    if let Some(symbol) = analyzer.lookup_type(type_name) {
                        let range = document.ts_range_to_lsp_range(symbol.range);
                        return Some(Location {
                            uri: document.uri.clone(),
                            range,
                        });
                    }
                }
            }
        }
        _ => {
            // Check parent for context
            if let Some(parent) = node.parent() {
                return find_definition_location(parent, source, analyzer, document);
            }
        }
    }

    None
}

/// Find the definition of a variable within the query scope
fn find_variable_definition<'a>(
    node: Node<'a>,
    var_name: &str,
    source: &str,
) -> Option<Node<'a>> {
    // Find the containing query
    let query_node = find_containing_query(node)?;

    // Search for assignment (get_stmt) with this variable
    find_assignment_in_scope(query_node, var_name, source)
}

fn find_containing_query(node: Node) -> Option<Node> {
    let mut current = Some(node);
    while let Some(n) = current {
        if n.kind() == node_kinds::QUERY_DEF {
            return Some(n);
        }
        current = n.parent();
    }
    None
}

fn find_assignment_in_scope<'a>(
    node: Node<'a>,
    var_name: &str,
    source: &str,
) -> Option<Node<'a>> {
    if node.kind() == node_kinds::GET_STMT {
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            if child.kind() == node_kinds::IDENTIFIER {
                let text = &source[child.byte_range()];
                if text == var_name {
                    return Some(child);
                }
            }
        }
    }

    // Also check FOR loops
    if node.kind() == node_kinds::FOR_LOOP {
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            if child.kind() == node_kinds::IDENTIFIER
                || child.kind() == "for_argument"
            {
                if child.kind() == node_kinds::IDENTIFIER {
                    let text = &source[child.byte_range()];
                    if text == var_name {
                        return Some(child);
                    }
                } else {
                    // Check inside for_argument
                    let mut inner_cursor = child.walk();
                    for inner in child.children(&mut inner_cursor) {
                        if inner.kind() == node_kinds::IDENTIFIER {
                            let text = &source[inner.byte_range()];
                            if text == var_name {
                                return Some(inner);
                            }
                        }
                    }
                }
            }
        }
    }

    // Recurse into children
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if let Some(found) = find_assignment_in_scope(child, var_name, source) {
            return Some(found);
        }
    }

    None
}

/// Find a parameter definition in the query signature
fn find_parameter_definition<'a>(
    node: Node<'a>,
    param_name: &str,
    source: &str,
) -> Option<Node<'a>> {
    let query_node = find_containing_query(node)?;

    // Find query_params
    let mut cursor = query_node.walk();
    for child in query_node.children(&mut cursor) {
        if child.kind() == node_kinds::QUERY_PARAMS {
            return find_param_in_params(child, param_name, source);
        }
    }

    None
}

fn find_param_in_params<'a>(
    params_node: Node<'a>,
    param_name: &str,
    source: &str,
) -> Option<Node<'a>> {
    let mut cursor = params_node.walk();
    for child in params_node.children(&mut cursor) {
        if child.kind() == node_kinds::PARAM_DEF {
            let mut inner_cursor = child.walk();
            for inner in child.children(&mut inner_cursor) {
                if inner.kind() == node_kinds::IDENTIFIER {
                    let text = &source[inner.byte_range()];
                    if text == param_name {
                        return Some(inner);
                    }
                }
            }
        }
    }
    None
}

fn collect_type_references(
    node: Node,
    type_name: &str,
    document: &Document,
    references: &mut Vec<Location>,
    _include_declaration: bool,
) {
    let source = document.text();

    if node.kind() == node_kinds::IDENTIFIER_UPPER {
        let text = &source[node.byte_range()];
        if text == type_name {
            let range = document.ts_range_to_lsp_range(node.range());
            references.push(Location {
                uri: document.uri.clone(),
                range,
            });
        }
    }

    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        collect_type_references(child, type_name, document, references, _include_declaration);
    }
}

fn collect_query_references(
    node: Node,
    query_name: &str,
    document: &Document,
    references: &mut Vec<Location>,
    include_declaration: bool,
) {
    let source = document.text();

    if node.kind() == node_kinds::IDENTIFIER {
        let text = &source[node.byte_range()];
        if text == query_name {
            // Check if this is the declaration
            let is_declaration = node
                .parent()
                .map(|p| p.kind() == node_kinds::QUERY_DEF)
                .unwrap_or(false);

            if include_declaration || !is_declaration {
                let range = document.ts_range_to_lsp_range(node.range());
                references.push(Location {
                    uri: document.uri.clone(),
                    range,
                });
            }
        }
    }

    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        collect_query_references(child, query_name, document, references, include_declaration);
    }
}

fn collect_variable_references(
    scope_node: Node,
    var_name: &str,
    document: &Document,
    references: &mut Vec<Location>,
    _include_declaration: bool,
) {
    let source = document.text();

    if scope_node.kind() == node_kinds::IDENTIFIER {
        let text = &source[scope_node.byte_range()];
        if text == var_name {
            let range = document.ts_range_to_lsp_range(scope_node.range());
            references.push(Location {
                uri: document.uri.clone(),
                range,
            });
        }
    }

    let mut cursor = scope_node.walk();
    for child in scope_node.children(&mut cursor) {
        collect_variable_references(child, var_name, document, references, _include_declaration);
    }
}

/// Prepare rename for a symbol
pub fn prepare_rename(
    document: &Document,
    position: &Position,
    analyzer: &SemanticAnalyzer,
) -> Option<PrepareRenameResponse> {
    let tree = document.tree.as_ref()?;
    let offset = document.position_to_offset(position)?;

    let root = tree.root_node();
    let node = find_deepest_node_at_offset(root, offset)?;

    let source = document.text();
    let text = &source[node.byte_range()];

    // Only allow renaming identifiers
    match node.kind() {
        node_kinds::IDENTIFIER | node_kinds::IDENTIFIER_UPPER => {
            // Check if it's a renameable symbol
            let is_renameable = analyzer.lookup_type(text).is_some()
                || analyzer.queries.contains_key(text)
                || find_variable_definition(node, text, &source).is_some()
                || find_parameter_definition(node, text, &source).is_some();

            if is_renameable {
                let range = document.ts_range_to_lsp_range(node.range());
                Some(PrepareRenameResponse::Range(range))
            } else {
                None
            }
        }
        _ => None,
    }
}

/// Perform rename refactoring
pub fn rename_symbol(
    document: &Document,
    position: &Position,
    new_name: &str,
    analyzer: &SemanticAnalyzer,
) -> Option<WorkspaceEdit> {
    let references = find_references(document, position, analyzer, true);

    if references.is_empty() {
        return None;
    }

    let edits: Vec<TextEdit> = references
        .into_iter()
        .filter(|loc| loc.uri == document.uri)
        .map(|loc| TextEdit {
            range: loc.range,
            new_text: new_name.to_string(),
        })
        .collect();

    let mut changes = std::collections::HashMap::new();
    changes.insert(document.uri.clone(), edits);

    Some(WorkspaceEdit {
        changes: Some(changes),
        document_changes: None,
        change_annotations: None,
    })
}
