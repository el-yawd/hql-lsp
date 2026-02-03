use tower_lsp::lsp_types::*;
use tree_sitter::Node;

use crate::document::Document;
use crate::parser::node_kinds;
use crate::semantic::SemanticAnalyzer;

/// Provide hover information for a position
pub fn provide_hover(
    document: &Document,
    position: &Position,
    analyzer: &SemanticAnalyzer,
) -> Option<Hover> {
    let tree = document.tree.as_ref()?;
    let offset = document.position_to_offset(position)?;

    let root = tree.root_node();
    let node = find_deepest_node_at_offset(root, offset)?;

    let source = document.text();
    let hover_content = get_hover_content(node, &source, analyzer)?;

    let range = document.ts_range_to_lsp_range(node.range());

    Some(Hover {
        contents: HoverContents::Markup(MarkupContent {
            kind: MarkupKind::Markdown,
            value: hover_content,
        }),
        range: Some(range),
    })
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

fn get_hover_content(node: Node, source: &str, analyzer: &SemanticAnalyzer) -> Option<String> {
    let text = &source[node.byte_range()];
    let kind = node.kind();

    match kind {
        // Keywords
        "QUERY" => Some(keyword_hover("QUERY", "Defines a named query function that can accept parameters and return results.")),
        "RETURN" => Some(keyword_hover("RETURN", "Specifies the return value of a query.")),
        "FOR" => Some(keyword_hover("FOR", "Iterates over a collection.\n\n```hql\nFOR item IN collection {\n    // body\n}\n```")),
        "IN" => Some(keyword_hover("IN", "Used with FOR to specify the collection to iterate.")),
        "WHERE" => Some(keyword_hover("WHERE", "Filters results based on a condition.\n\n```hql\n::WHERE(condition)\n```")),
        "ORDER" => Some(keyword_hover("ORDER", "Orders results by a field.\n\n```hql\n::ORDER<Asc>(field)\n::ORDER<Desc>(field)\n```")),
        "RANGE" => Some(keyword_hover("RANGE", "Limits results to a range.\n\n```hql\n::RANGE(start, end)\n```")),
        "UPDATE" => Some(keyword_hover("UPDATE", "Updates fields on matched entities.\n\n```hql\n::UPDATE({field: newValue})\n```")),
        "DROP" => Some(keyword_hover("DROP", "Deletes matched entities.")),
        "EXISTS" => Some(keyword_hover("EXISTS", "Checks if a traversal returns any results.\n\n```hql\nEXISTS(traversal)\n!EXISTS(traversal)  // negated\n```")),
        "DEFAULT" => Some(keyword_hover("DEFAULT", "Specifies a default value for a field.")),
        "AGGREGATE_BY" => Some(keyword_hover("AGGREGATE_BY", "Aggregates results by specified fields.")),
        "GROUP_BY" => Some(keyword_hover("GROUP_BY", "Groups results by specified fields.")),

        // Boolean operators
        "AND" => Some(operator_hover("AND", "Logical AND - all conditions must be true.\n\n```hql\nAND(cond1, cond2, ...)\n```")),
        "OR" => Some(operator_hover("OR", "Logical OR - at least one condition must be true.\n\n```hql\nOR(cond1, cond2, ...)\n```")),
        "GT" => Some(operator_hover("GT", "Greater than comparison.\n\n```hql\nGT(field, value)\n```")),
        "GTE" => Some(operator_hover("GTE", "Greater than or equal comparison.\n\n```hql\nGTE(field, value)\n```")),
        "LT" => Some(operator_hover("LT", "Less than comparison.\n\n```hql\nLT(field, value)\n```")),
        "LTE" => Some(operator_hover("LTE", "Less than or equal comparison.\n\n```hql\nLTE(field, value)\n```")),
        "EQ" => Some(operator_hover("EQ", "Equality comparison.\n\n```hql\nEQ(field, value)\n```")),
        "NEQ" => Some(operator_hover("NEQ", "Not equal comparison.\n\n```hql\nNEQ(field, value)\n```")),
        "CONTAINS" => Some(operator_hover("CONTAINS", "Checks if array contains a value.\n\n```hql\nCONTAINS(field, value)\n```")),
        "IS_IN" => Some(operator_hover("IS_IN", "Checks if value is in an array.\n\n```hql\nIS_IN(field, [values])\n```")),

        // Graph operations
        "Out" => Some(method_hover("Out", "Traverses outgoing edges to connected nodes.\n\n```hql\n::Out           // all outgoing\n::Out<EdgeType>  // specific edge type\n```")),
        "In" => Some(method_hover("In", "Traverses incoming edges to connected nodes.\n\n```hql\n::In            // all incoming\n::In<EdgeType>   // specific edge type\n```")),
        "OutE" => Some(method_hover("OutE", "Gets outgoing edges (not the target nodes).\n\n```hql\n::OutE<EdgeType>\n```")),
        "InE" => Some(method_hover("InE", "Gets incoming edges (not the source nodes).\n\n```hql\n::InE<EdgeType>\n```")),
        "ShortestPath" | "ShortestPathDijkstras" | "ShortestPathBFS" | "ShortestPathAStar" => {
            Some(method_hover(text, "Finds the shortest path between nodes."))
        }

        // Creation operations
        "AddN" => Some(function_hover("AddN", "Creates a new node.\n\n```hql\nAddN<NodeType>({field: value, ...})\n```")),
        "AddE" => Some(function_hover("AddE", "Creates a new edge.\n\n```hql\nAddE<EdgeType>({props}) ::To(targetId) ::From(sourceId)\n```")),
        "AddV" => Some(function_hover("AddV", "Creates a new vector embedding.\n\n```hql\nAddV<VectorType>(vectorData, {metadata})\n```")),
        "BatchAddV" => Some(function_hover("BatchAddV", "Batch creates vector embeddings.\n\n```hql\nBatchAddV<VectorType>(collection)\n```")),

        // Search operations
        "SearchV" => Some(function_hover("SearchV", "Vector similarity search.\n\n```hql\nSearchV<VectorType>(queryVector, count)\n```")),
        "SearchBM25" => Some(function_hover("SearchBM25", "BM25 full-text search.\n\n```hql\nSearchBM25<Type>(\"query text\", count)\n```")),
        "Embed" => Some(function_hover("Embed", "Generates an embedding from text.\n\n```hql\nEmbed(textValue)\n```")),
        "RerankRRF" => Some(function_hover("RerankRRF", "Reranks results using Reciprocal Rank Fusion.")),
        "RerankMMR" => Some(function_hover("RerankMMR", "Reranks results using Max Marginal Relevance.")),

        // Types
        "String" => Some(type_hover("String", "UTF-8 encoded string type.")),
        "Boolean" => Some(type_hover("Boolean", "Boolean type (true/false).")),
        "I8" => Some(type_hover("I8", "8-bit signed integer (-128 to 127).")),
        "I16" => Some(type_hover("I16", "16-bit signed integer.")),
        "I32" => Some(type_hover("I32", "32-bit signed integer.")),
        "I64" => Some(type_hover("I64", "64-bit signed integer.")),
        "U8" => Some(type_hover("U8", "8-bit unsigned integer (0 to 255).")),
        "U16" => Some(type_hover("U16", "16-bit unsigned integer.")),
        "U32" => Some(type_hover("U32", "32-bit unsigned integer.")),
        "U64" => Some(type_hover("U64", "64-bit unsigned integer.")),
        "U128" => Some(type_hover("U128", "128-bit unsigned integer.")),
        "F32" => Some(type_hover("F32", "32-bit floating point number.")),
        "F64" => Some(type_hover("F64", "64-bit floating point number.")),
        "ID" => Some(type_hover("ID", "Unique identifier type for entities.")),

        // Math functions
        node_kinds::MATH_FUNCTION_CALL => {
            get_math_function_hover(node, source)
        }

        // Identifiers - look up in semantic info
        node_kinds::IDENTIFIER_UPPER => {
            if let Some(symbol) = analyzer.lookup_type(text) {
                let fields_doc = if !symbol.children.is_empty() {
                    let fields: Vec<String> = symbol.children.iter()
                        .map(|f| {
                            if let Some(t) = &f.type_info {
                                format!("  {}: {}", f.name, t)
                            } else {
                                format!("  {}", f.name)
                            }
                        })
                        .collect();
                    format!("\n\n**Fields:**\n```\n{}\n```", fields.join("\n"))
                } else {
                    String::new()
                };

                let type_label = match symbol.kind {
                    crate::semantic::SymbolType::Node => "Node",
                    crate::semantic::SymbolType::Edge => "Edge",
                    crate::semantic::SymbolType::Vector => "Vector",
                    _ => "Type",
                };

                Some(format!("**{} {}**{}{}",
                    type_label,
                    text,
                    symbol.documentation.as_ref().map(|d| format!("\n\n{}", d)).unwrap_or_default(),
                    fields_doc
                ))
            } else {
                Some(format!("**Type** `{}`", text))
            }
        }

        node_kinds::IDENTIFIER => {
            // Check if it's a query name
            if let Some(symbol) = analyzer.queries.get(text) {
                let params: Vec<String> = symbol.children.iter()
                    .filter(|c| c.kind == crate::semantic::SymbolType::Parameter)
                    .map(|p| {
                        if let Some(t) = &p.type_info {
                            format!("{}: {}", p.name, t)
                        } else {
                            p.name.clone()
                        }
                    })
                    .collect();

                Some(format!("**Query** `{}`\n\n```hql\nQUERY {}({})\n```",
                    text,
                    text,
                    params.join(", ")
                ))
            } else {
                // Variable or field
                Some(format!("**Variable** `{}`", text))
            }
        }

        // Prefixes
        "N::" => Some("**Node prefix**\n\nUsed to define or reference a node type.\n\n```hql\nN::TypeName { ... }  // definition\nN<TypeName>(id)      // reference\n```".to_string()),
        "E::" => Some("**Edge prefix**\n\nUsed to define or reference an edge type.\n\n```hql\nE::EdgeName { ... }  // definition\nE<EdgeName>(id)      // reference\n```".to_string()),
        "V::" => Some("**Vector prefix**\n\nUsed to define or reference a vector type.\n\n```hql\nV::VectorName { ... }  // definition\nV<VectorName>(id)      // reference\n```".to_string()),

        // Schema
        "schema::" => Some("**Schema definition**\n\nDefines the database schema with a version number.\n\n```hql\nschema::1 {\n    N::NodeType { ... }\n    E::EdgeType { ... }\n}\n```".to_string()),

        // Literals
        node_kinds::STRING_LITERAL => Some(format!("**String literal**\n\n`{}`", text)),
        node_kinds::INTEGER => Some(format!("**Integer literal**\n\n`{}`", text)),
        node_kinds::FLOAT => Some(format!("**Float literal**\n\n`{}`", text)),
        node_kinds::BOOLEAN => Some(format!("**Boolean**\n\n`{}`", text)),

        // Special values
        "NONE" | "none" => Some("**NONE**\n\nRepresents a null/empty value.".to_string()),
        "NOW" | "now" => Some("**NOW**\n\nCurrent timestamp, typically used as a default value for Date fields.".to_string()),

        // Macros
        "mcp_macro" | "#[mcp]" => Some("**MCP Macro**\n\nMarks a query for Model Context Protocol integration.".to_string()),
        "model_macro" | "model" => Some("**Model Macro**\n\nSpecifies the AI model to use.\n\n```hql\n#[model(modelName)]\n```".to_string()),

        _ => None,
    }
}

fn get_math_function_hover(node: Node, source: &str) -> Option<String> {
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        if child.kind() == "math_function_name" {
            let name = &source[child.byte_range()];
            return match name {
                "ADD" => Some(math_hover("ADD", "Addition of values.", "ADD(a, b, ...)")),
                "SUB" => Some(math_hover("SUB", "Subtraction.", "SUB(a, b)")),
                "MUL" => Some(math_hover("MUL", "Multiplication.", "MUL(a, b, ...)")),
                "DIV" => Some(math_hover("DIV", "Division.", "DIV(a, b)")),
                "POW" => Some(math_hover("POW", "Power/exponentiation.", "POW(base, exponent)")),
                "MOD" => Some(math_hover("MOD", "Modulo (remainder).", "MOD(a, b)")),
                "ABS" => Some(math_hover("ABS", "Absolute value.", "ABS(x)")),
                "SQRT" => Some(math_hover("SQRT", "Square root.", "SQRT(x)")),
                "LN" => Some(math_hover("LN", "Natural logarithm.", "LN(x)")),
                "LOG10" => Some(math_hover("LOG10", "Base-10 logarithm.", "LOG10(x)")),
                "LOG" => Some(math_hover("LOG", "Logarithm with custom base.", "LOG(x, base)")),
                "EXP" => Some(math_hover("EXP", "Exponential (e^x).", "EXP(x)")),
                "CEIL" => Some(math_hover("CEIL", "Ceiling (round up).", "CEIL(x)")),
                "FLOOR" => Some(math_hover("FLOOR", "Floor (round down).", "FLOOR(x)")),
                "ROUND" => Some(math_hover("ROUND", "Round to nearest integer.", "ROUND(x)")),
                "SIN" => Some(math_hover("SIN", "Sine function.", "SIN(x)")),
                "COS" => Some(math_hover("COS", "Cosine function.", "COS(x)")),
                "TAN" => Some(math_hover("TAN", "Tangent function.", "TAN(x)")),
                "ASIN" => Some(math_hover("ASIN", "Arc sine.", "ASIN(x)")),
                "ACOS" => Some(math_hover("ACOS", "Arc cosine.", "ACOS(x)")),
                "ATAN" => Some(math_hover("ATAN", "Arc tangent.", "ATAN(x)")),
                "ATAN2" => Some(math_hover("ATAN2", "Two-argument arc tangent.", "ATAN2(y, x)")),
                "PI" => Some(math_hover("PI", "Pi constant (3.14159...).", "PI()")),
                "E" => Some(math_hover("E", "Euler's number (2.71828...).", "E()")),
                "MIN" => Some(math_hover("MIN", "Minimum value.", "MIN(a, b, ...)")),
                "MAX" => Some(math_hover("MAX", "Maximum value.", "MAX(a, b, ...)")),
                "SUM" => Some(math_hover("SUM", "Sum of values.", "SUM(collection)")),
                "AVG" => Some(math_hover("AVG", "Average of values.", "AVG(collection)")),
                "COUNT" => Some(math_hover("COUNT", "Count of items.", "COUNT(collection)")),
                _ => None,
            };
        }
    }
    None
}

fn keyword_hover(name: &str, description: &str) -> String {
    format!("**Keyword** `{}`\n\n{}", name, description)
}

fn operator_hover(name: &str, description: &str) -> String {
    format!("**Operator** `{}`\n\n{}", name, description)
}

fn method_hover(name: &str, description: &str) -> String {
    format!("**Graph Method** `{}`\n\n{}", name, description)
}

fn function_hover(name: &str, description: &str) -> String {
    format!("**Function** `{}`\n\n{}", name, description)
}

fn type_hover(name: &str, description: &str) -> String {
    format!("**Type** `{}`\n\n{}", name, description)
}

fn math_hover(name: &str, description: &str, signature: &str) -> String {
    format!("**Math Function** `{}`\n\n{}\n\n```hql\n{}\n```", name, description, signature)
}
