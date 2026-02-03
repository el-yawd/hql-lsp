use ropey::Rope;
use tower_lsp::lsp_types::*;
use tree_sitter::Tree;

use crate::parser::Parser;
use crate::semantic::SemanticAnalyzer;

/// Represents an open document with its content and parsed tree
pub struct Document {
    /// The document URI
    pub uri: Url,
    /// The document content as a rope for efficient editing
    pub content: Rope,
    /// The parsed tree-sitter tree
    pub tree: Option<Tree>,
    /// The document version
    pub version: i32,
}

impl Document {
    /// Create a new document from content
    pub fn new(uri: Url, content: String, version: i32, parser: &mut Parser) -> Self {
        let rope = Rope::from_str(&content);
        let tree = parser.parse(&content, None);

        Self {
            uri,
            content: rope,
            tree,
            version,
        }
    }

    /// Update the document with new content
    pub fn update(&mut self, content: String, version: i32, parser: &mut Parser) {
        self.content = Rope::from_str(&content);
        self.tree = parser.parse(&content, self.tree.as_ref());
        self.version = version;
    }

    /// Apply incremental changes to the document
    pub fn apply_changes(
        &mut self,
        changes: Vec<TextDocumentContentChangeEvent>,
        version: i32,
        parser: &mut Parser,
    ) {
        for change in changes {
            if let Some(range) = change.range {
                // Incremental change
                let start_idx = self.position_to_offset(&range.start);
                let end_idx = self.position_to_offset(&range.end);

                if let (Some(start), Some(end)) = (start_idx, end_idx) {
                    self.content.remove(start..end);
                    self.content.insert(start, &change.text);
                }
            } else {
                // Full document change
                self.content = Rope::from_str(&change.text);
            }
        }

        // Re-parse the document
        let text = self.content.to_string();
        self.tree = parser.parse(&text, self.tree.as_ref());
        self.version = version;
    }

    /// Convert an LSP position to a byte offset
    pub fn position_to_offset(&self, position: &Position) -> Option<usize> {
        let line_idx = position.line as usize;
        if line_idx >= self.content.len_lines() {
            return None;
        }

        let line_start = self.content.line_to_char(line_idx);
        let line = self.content.line(line_idx);
        let col = position.character as usize;

        if col > line.len_chars() {
            return Some(self.content.char_to_byte(line_start + line.len_chars()));
        }

        Some(self.content.char_to_byte(line_start + col))
    }

    /// Convert a byte offset to an LSP position
    pub fn offset_to_position(&self, offset: usize) -> Position {
        let char_idx = self.content.byte_to_char(offset.min(self.content.len_bytes()));
        let line = self.content.char_to_line(char_idx);
        let line_start = self.content.line_to_char(line);
        let character = char_idx - line_start;

        Position {
            line: line as u32,
            character: character as u32,
        }
    }

    /// Convert a tree-sitter point to an LSP position
    pub fn point_to_position(&self, point: tree_sitter::Point) -> Position {
        Position {
            line: point.row as u32,
            character: point.column as u32,
        }
    }

    /// Convert a tree-sitter range to an LSP range
    pub fn ts_range_to_lsp_range(&self, range: tree_sitter::Range) -> Range {
        Range {
            start: self.point_to_position(range.start_point),
            end: self.point_to_position(range.end_point),
        }
    }

    /// Get the text of the document
    pub fn text(&self) -> String {
        self.content.to_string()
    }

    /// Get a slice of text from the document
    pub fn text_slice(&self, start: usize, end: usize) -> Option<String> {
        if start > end || end > self.content.len_bytes() {
            return None;
        }
        let start_char = self.content.byte_to_char(start);
        let end_char = self.content.byte_to_char(end);
        Some(self.content.slice(start_char..end_char).to_string())
    }

    /// Analyze the document semantically
    pub fn analyze(&self) -> SemanticAnalyzer {
        let mut analyzer = SemanticAnalyzer::new();
        if let Some(tree) = &self.tree {
            analyzer.analyze(tree, &self.text());
        }
        analyzer
    }
}
