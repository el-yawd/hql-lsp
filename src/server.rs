use dashmap::DashMap;
use std::sync::Mutex;
use tower_lsp::jsonrpc::Result;
use tower_lsp::lsp_types::*;
use tower_lsp::{Client, LanguageServer, LspService, Server};

use crate::completion::provide_completions;
use crate::definition::{find_definition, find_references, prepare_rename, rename_symbol};
use crate::diagnostics::generate_diagnostics;
use crate::document::Document;
use crate::hover::provide_hover;
use crate::parser::Parser;
use crate::semantic::SemanticAnalyzer;

/// The HQL Language Server
pub struct HqlLanguageServer {
    client: Client,
    documents: DashMap<Url, Document>,
    parser: Mutex<Parser>,
}

impl HqlLanguageServer {
    pub fn new(client: Client) -> Self {
        Self {
            client,
            documents: DashMap::new(),
            parser: Mutex::new(Parser::new()),
        }
    }

    async fn publish_diagnostics(&self, uri: &Url) {
        if let Some(doc) = self.documents.get(uri) {
            let diagnostics = generate_diagnostics(&doc);
            self.client
                .publish_diagnostics(uri.clone(), diagnostics, Some(doc.version))
                .await;
        }
    }

    #[allow(dead_code)]
    fn get_analyzer(&self, uri: &Url) -> Option<SemanticAnalyzer> {
        self.documents.get(uri).map(|doc| doc.analyze())
    }
}

#[tower_lsp::async_trait]
impl LanguageServer for HqlLanguageServer {
    async fn initialize(&self, _: InitializeParams) -> Result<InitializeResult> {
        Ok(InitializeResult {
            capabilities: ServerCapabilities {
                text_document_sync: Some(TextDocumentSyncCapability::Options(
                    TextDocumentSyncOptions {
                        open_close: Some(true),
                        change: Some(TextDocumentSyncKind::FULL),
                        save: Some(TextDocumentSyncSaveOptions::SaveOptions(SaveOptions {
                            include_text: Some(true),
                        })),
                        ..Default::default()
                    },
                )),
                completion_provider: Some(CompletionOptions {
                    trigger_characters: Some(vec![
                        ":".to_string(),
                        "<".to_string(),
                        ".".to_string(),
                        "{".to_string(),
                        "(".to_string(),
                    ]),
                    resolve_provider: Some(false),
                    ..Default::default()
                }),
                hover_provider: Some(HoverProviderCapability::Simple(true)),
                definition_provider: Some(OneOf::Left(true)),
                references_provider: Some(OneOf::Left(true)),
                document_symbol_provider: Some(OneOf::Left(true)),
                rename_provider: Some(OneOf::Right(RenameOptions {
                    prepare_provider: Some(true),
                    work_done_progress_options: WorkDoneProgressOptions::default(),
                })),
                semantic_tokens_provider: None, // Could add later for enhanced highlighting
                ..Default::default()
            },
            server_info: Some(ServerInfo {
                name: "hql-lsp".to_string(),
                version: Some(env!("CARGO_PKG_VERSION").to_string()),
            }),
        })
    }

    async fn initialized(&self, _: InitializedParams) {
        self.client
            .log_message(MessageType::INFO, "HQL Language Server initialized")
            .await;
    }

    async fn shutdown(&self) -> Result<()> {
        Ok(())
    }

    async fn did_open(&self, params: DidOpenTextDocumentParams) {
        let uri = params.text_document.uri;
        let content = params.text_document.text;
        let version = params.text_document.version;

        {
            let mut parser = self.parser.lock().unwrap();
            let document = Document::new(uri.clone(), content, version, &mut parser);
            self.documents.insert(uri.clone(), document);
        }

        self.publish_diagnostics(&uri).await;
    }

    async fn did_change(&self, params: DidChangeTextDocumentParams) {
        let uri = params.text_document.uri;
        let version = params.text_document.version;

        {
            if let Some(mut doc) = self.documents.get_mut(&uri) {
                let mut parser = self.parser.lock().unwrap();

                // For simplicity, use full sync (take last change as full content)
                if let Some(change) = params.content_changes.into_iter().last() {
                    if change.range.is_none() {
                        // Full document sync
                        doc.update(change.text, version, &mut parser);
                    } else {
                        // Incremental (though we declared full sync)
                        doc.apply_changes(vec![change], version, &mut parser);
                    }
                }
            }
        }

        self.publish_diagnostics(&uri).await;
    }

    async fn did_save(&self, params: DidSaveTextDocumentParams) {
        let uri = params.text_document.uri;
        self.publish_diagnostics(&uri).await;
    }

    async fn did_close(&self, params: DidCloseTextDocumentParams) {
        let uri = params.text_document.uri;
        self.documents.remove(&uri);

        // Clear diagnostics
        self.client
            .publish_diagnostics(uri, Vec::new(), None)
            .await;
    }

    async fn completion(&self, params: CompletionParams) -> Result<Option<CompletionResponse>> {
        let uri = &params.text_document_position.text_document.uri;
        let position = &params.text_document_position.position;

        let Some(doc) = self.documents.get(uri) else {
            return Ok(None);
        };

        let analyzer = doc.analyze();
        let completions = provide_completions(&doc, position, &analyzer);

        if completions.is_empty() {
            Ok(None)
        } else {
            Ok(Some(CompletionResponse::Array(completions)))
        }
    }

    async fn hover(&self, params: HoverParams) -> Result<Option<Hover>> {
        let uri = &params.text_document_position_params.text_document.uri;
        let position = &params.text_document_position_params.position;

        let Some(doc) = self.documents.get(uri) else {
            return Ok(None);
        };

        let analyzer = doc.analyze();
        Ok(provide_hover(&doc, position, &analyzer))
    }

    async fn goto_definition(
        &self,
        params: GotoDefinitionParams,
    ) -> Result<Option<GotoDefinitionResponse>> {
        let uri = &params.text_document_position_params.text_document.uri;
        let position = &params.text_document_position_params.position;

        let Some(doc) = self.documents.get(uri) else {
            return Ok(None);
        };

        let analyzer = doc.analyze();
        let location = find_definition(&doc, position, &analyzer);

        Ok(location.map(GotoDefinitionResponse::Scalar))
    }

    async fn references(&self, params: ReferenceParams) -> Result<Option<Vec<Location>>> {
        let uri = &params.text_document_position.text_document.uri;
        let position = &params.text_document_position.position;
        let include_declaration = params.context.include_declaration;

        let Some(doc) = self.documents.get(uri) else {
            return Ok(None);
        };

        let analyzer = doc.analyze();
        let refs = find_references(&doc, position, &analyzer, include_declaration);

        if refs.is_empty() {
            Ok(None)
        } else {
            Ok(Some(refs))
        }
    }

    async fn document_symbol(
        &self,
        params: DocumentSymbolParams,
    ) -> Result<Option<DocumentSymbolResponse>> {
        let uri = &params.text_document.uri;

        let Some(doc) = self.documents.get(uri) else {
            return Ok(None);
        };

        let analyzer = doc.analyze();
        let symbols: Vec<DocumentSymbol> = analyzer
            .symbols
            .iter()
            .map(|sym| symbol_to_document_symbol(sym, &doc))
            .collect();

        if symbols.is_empty() {
            Ok(None)
        } else {
            Ok(Some(DocumentSymbolResponse::Nested(symbols)))
        }
    }

    async fn prepare_rename(
        &self,
        params: TextDocumentPositionParams,
    ) -> Result<Option<PrepareRenameResponse>> {
        let uri = &params.text_document.uri;
        let position = &params.position;

        let Some(doc) = self.documents.get(uri) else {
            return Ok(None);
        };

        let analyzer = doc.analyze();
        Ok(prepare_rename(&doc, position, &analyzer))
    }

    async fn rename(&self, params: RenameParams) -> Result<Option<WorkspaceEdit>> {
        let uri = &params.text_document_position.text_document.uri;
        let position = &params.text_document_position.position;
        let new_name = &params.new_name;

        let Some(doc) = self.documents.get(uri) else {
            return Ok(None);
        };

        let analyzer = doc.analyze();
        Ok(rename_symbol(&doc, position, new_name, &analyzer))
    }
}

fn symbol_to_document_symbol(
    sym: &crate::semantic::Symbol,
    doc: &Document,
) -> DocumentSymbol {
    let range = doc.ts_range_to_lsp_range(sym.range);
    let selection_range = doc.ts_range_to_lsp_range(sym.selection_range);

    let children = if sym.children.is_empty() {
        None
    } else {
        Some(
            sym.children
                .iter()
                .map(|c| symbol_to_document_symbol(c, doc))
                .collect(),
        )
    };

    #[allow(deprecated)]
    DocumentSymbol {
        name: sym.name.clone(),
        detail: sym.type_info.clone(),
        kind: sym.kind.to_lsp_kind(),
        tags: None,
        deprecated: None,
        range,
        selection_range,
        children,
    }
}

/// Run the language server
pub async fn run_server() {
    let stdin = tokio::io::stdin();
    let stdout = tokio::io::stdout();

    let (service, socket) = LspService::new(HqlLanguageServer::new);
    Server::new(stdin, stdout, socket).serve(service).await;
}
