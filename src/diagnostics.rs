use tower_lsp::lsp_types::*;
use tree_sitter::{Node, Tree};

use crate::document::Document;
use crate::parser::node_kinds;
use crate::semantic::SemanticAnalyzer;

/// Generate diagnostics for a document
pub fn generate_diagnostics(document: &Document) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();

    // Parse errors from tree-sitter
    if let Some(tree) = &document.tree {
        collect_syntax_errors(tree, document, &mut diagnostics);

        // Semantic errors
        let analyzer = document.analyze();
        collect_semantic_errors(&analyzer, document, &mut diagnostics);
    }

    diagnostics
}

/// Collect syntax errors from the parse tree
fn collect_syntax_errors(tree: &Tree, document: &Document, diagnostics: &mut Vec<Diagnostic>) {
    let root = tree.root_node();
    collect_errors_recursive(root, document, diagnostics);
}

fn collect_errors_recursive(node: Node, document: &Document, diagnostics: &mut Vec<Diagnostic>) {
    // Check if this node is an error or missing
    if node.is_error() {
        let range = document.ts_range_to_lsp_range(node.range());
        let text = document.text_slice(node.start_byte(), node.end_byte());

        let message = if let Some(t) = text {
            if t.len() > 20 {
                format!("Syntax error near '{:.20}...'", t)
            } else {
                format!("Syntax error: unexpected '{}'", t)
            }
        } else {
            "Syntax error".to_string()
        };

        diagnostics.push(Diagnostic {
            range,
            severity: Some(DiagnosticSeverity::ERROR),
            code: Some(NumberOrString::String("syntax-error".to_string())),
            source: Some("hql-lsp".to_string()),
            message,
            related_information: None,
            tags: None,
            code_description: None,
            data: None,
        });
    } else if node.is_missing() {
        let range = document.ts_range_to_lsp_range(node.range());
        let expected = node.kind();

        diagnostics.push(Diagnostic {
            range,
            severity: Some(DiagnosticSeverity::ERROR),
            code: Some(NumberOrString::String("missing-token".to_string())),
            source: Some("hql-lsp".to_string()),
            message: format!("Missing expected: {}", expected),
            related_information: None,
            tags: None,
            code_description: None,
            data: None,
        });
    }

    // Recurse into children
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        collect_errors_recursive(child, document, diagnostics);
    }
}

/// Collect semantic errors from analysis
fn collect_semantic_errors(
    analyzer: &SemanticAnalyzer,
    document: &Document,
    diagnostics: &mut Vec<Diagnostic>,
) {
    // Add any errors collected during semantic analysis
    for error in &analyzer.errors {
        let range = document.ts_range_to_lsp_range(error.range);
        diagnostics.push(Diagnostic {
            range,
            severity: Some(error.severity),
            code: Some(NumberOrString::String("semantic-error".to_string())),
            source: Some("hql-lsp".to_string()),
            message: error.message.clone(),
            related_information: None,
            tags: None,
            code_description: None,
            data: None,
        });
    }

    // Check for undefined type references
    if let Some(tree) = &document.tree {
        check_type_references(tree, analyzer, document, diagnostics);
    }
}

/// Check that type references are valid
fn check_type_references(
    tree: &Tree,
    analyzer: &SemanticAnalyzer,
    document: &Document,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let source = document.text();
    check_type_refs_recursive(tree.root_node(), analyzer, document, &source, diagnostics);
}

fn check_type_refs_recursive(
    node: Node,
    analyzer: &SemanticAnalyzer,
    document: &Document,
    source: &str,
    diagnostics: &mut Vec<Diagnostic>,
) {
    // Check type arguments in traversals (e.g., N<TypeName>, Out<EdgeType>)
    if node.kind() == node_kinds::TYPE_ARGS {
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            if child.kind() == node_kinds::IDENTIFIER_UPPER {
                let type_name = &source[child.byte_range()];

                // Skip if it's in a schema definition (we're defining it, not referencing it)
                if !is_in_schema_definition(node) {
                    if analyzer.lookup_type(type_name).is_none() {
                        let range = document.ts_range_to_lsp_range(child.range());
                        diagnostics.push(Diagnostic {
                            range,
                            severity: Some(DiagnosticSeverity::WARNING),
                            code: Some(NumberOrString::String("undefined-type".to_string())),
                            source: Some("hql-lsp".to_string()),
                            message: format!("Type '{}' is not defined in the schema", type_name),
                            related_information: None,
                            tags: None,
                            code_description: None,
                            data: None,
                        });
                    }
                }
            }
        }
    }

    // Recurse into children
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        check_type_refs_recursive(child, analyzer, document, source, diagnostics);
    }
}

/// Check if a node is inside a schema definition
fn is_in_schema_definition(node: Node) -> bool {
    let mut current = Some(node);
    while let Some(n) = current {
        if n.kind() == node_kinds::SCHEMA_DEF {
            return true;
        }
        current = n.parent();
    }
    false
}

/// Check if a document has any errors
pub fn has_errors(document: &Document) -> bool {
    if let Some(tree) = &document.tree {
        tree.root_node().has_error()
    } else {
        true // No tree means there was an error
    }
}
