'use strict';

const vscode = require('vscode');
const { spawn } = require('child_process');
const path = require('path');

class DureroLanguageServer {
  constructor(output, diagnostics, serverPath) {
    this.output = output;
    this.diagnostics = diagnostics;
    this.serverPath = serverPath;
    this.process = undefined;
    this.buffer = Buffer.alloc(0);
    this.nextId = 1;
    this.pending = new Map();
    this.ready = undefined;
  }

  start() {
    if (this.ready) return this.ready;
    this.process = spawn(this.serverPath, ['lsp'], { stdio: ['pipe', 'pipe', 'pipe'] });
    this.process.stdout.on('data', data => this.consume(data));
    this.process.stderr.on('data', data => this.output.append(data.toString()));
    this.process.on('error', error => {
      this.output.appendLine(`No se pudo iniciar ${this.serverPath}: ${error.message}`);
      vscode.window.showErrorMessage(`Durero LSP no pudo iniciarse. Revisa durero.serverPath (${this.serverPath}).`);
      this.failPending(error);
      this.process = undefined;
      this.ready = undefined;
    });
    this.process.on('exit', (code, signal) => {
      if (code !== 0 && code !== null) this.output.appendLine(`Durero LSP terminó (${code}, ${signal || 'sin señal'}).`);
      this.failPending(new Error('El servidor LSP terminó.'));
      this.process = undefined;
      this.ready = undefined;
    });

    this.ready = this.request('initialize', {
      processId: process.pid,
      rootUri: vscode.workspace.workspaceFolders?.[0]?.uri.toString() || null,
      capabilities: {},
      clientInfo: { name: 'Durero for VS Code', version: '0.1.0' },
    }).then(() => {
      this.notify('initialized', {});
      for (const document of vscode.workspace.textDocuments) this.openDocument(document);
    });
    return this.ready;
  }

  send(message) {
    if (!this.process || !this.process.stdin.writable) throw new Error('Durero LSP no está disponible.');
    const body = Buffer.from(JSON.stringify(message), 'utf8');
    const header = Buffer.from(`Content-Length: ${body.length}\r\n\r\n`, 'ascii');
    this.process.stdin.write(Buffer.concat([header, body]));
  }

  request(method, params) {
    const id = this.nextId++;
    return new Promise((resolve, reject) => {
      this.pending.set(id, { resolve, reject });
      try {
        this.send({ jsonrpc: '2.0', id, method, params });
      } catch (error) {
        this.pending.delete(id);
        reject(error);
      }
    });
  }

  notify(method, params) {
    this.send({ jsonrpc: '2.0', method, params });
  }

  consume(data) {
    this.buffer = Buffer.concat([this.buffer, data]);
    while (true) {
      const separator = this.buffer.indexOf('\r\n\r\n');
      if (separator < 0) return;
      const headers = this.buffer.subarray(0, separator).toString('ascii');
      const match = headers.match(/(?:^|\r\n)Content-Length:\s*(\d+)/i);
      if (!match) {
        this.output.appendLine('Durero LSP envió una cabecera inválida.');
        this.buffer = this.buffer.subarray(separator + 4);
        continue;
      }
      const length = Number(match[1]);
      const bodyStart = separator + 4;
      if (this.buffer.length < bodyStart + length) return;
      const body = this.buffer.subarray(bodyStart, bodyStart + length).toString('utf8');
      this.buffer = this.buffer.subarray(bodyStart + length);
      let message;
      try {
        message = JSON.parse(body);
      } catch (error) {
        this.output.appendLine(`Respuesta JSON inválida del LSP: ${error.message}`);
        continue;
      }
      this.receive(message);
    }
  }

  receive(message) {
    if (message.method === 'textDocument/publishDiagnostics') {
      const uri = vscode.Uri.parse(message.params.uri);
      const items = (message.params.diagnostics || []).map(item => {
        const range = new vscode.Range(
          item.range.start.line, item.range.start.character,
          item.range.end.line, item.range.end.character,
        );
        const severity = item.severity === 1
          ? vscode.DiagnosticSeverity.Error
          : item.severity === 2
            ? vscode.DiagnosticSeverity.Warning
            : vscode.DiagnosticSeverity.Information;
        const diagnostic = new vscode.Diagnostic(range, item.message, severity);
        diagnostic.code = item.code;
        diagnostic.source = item.source || 'durero';
        return diagnostic;
      });
      this.diagnostics.set(uri, items);
      return;
    }
    const pending = this.pending.get(message.id);
    if (!pending) return;
    this.pending.delete(message.id);
    if (message.error) pending.reject(new Error(message.error.message || 'Error LSP'));
    else pending.resolve(message.result);
  }

  failPending(error) {
    for (const pending of this.pending.values()) pending.reject(error);
    this.pending.clear();
  }

  documentParams(document) {
    return { textDocument: { uri: document.uri.toString() } };
  }

  openDocument(document) {
    if (document.languageId !== 'durero' || !this.process) return;
    this.notify('textDocument/didOpen', {
      textDocument: {
        uri: document.uri.toString(), languageId: 'durero',
        version: document.version, text: document.getText(),
      },
    });
  }

  async close() {
    const child = this.process;
    if (!child) return;
    try {
      await this.request('shutdown', {});
      this.notify('exit', {});
    } catch (_) {
      // If the server already exited, closing its process is sufficient.
    }
    child.stdin.end();
    const timer = setTimeout(() => child.kill(), 1000);
    child.once('exit', () => clearTimeout(timer));
    this.process = undefined;
    this.ready = undefined;
  }
}

let client;
let output;
let diagnostics;

function activate(context) {
  output = vscode.window.createOutputChannel('Durero');
  diagnostics = vscode.languages.createDiagnosticCollection('durero');
  const config = vscode.workspace.getConfiguration('durero');
  const configuredPath = config.get('serverPath', 'durero');
  const serverPath = path.isAbsolute(configuredPath)
    ? configuredPath
    : configuredPath.includes(path.sep)
      ? path.resolve(vscode.workspace.workspaceFolders?.[0]?.uri.fsPath || process.cwd(), configuredPath)
      : configuredPath;
  client = new DureroLanguageServer(output, diagnostics, serverPath);
  const ensureReady = () => client.start();

  context.subscriptions.push(output, diagnostics);
  context.subscriptions.push(vscode.workspace.onDidOpenTextDocument(document => {
    if (document.languageId === 'durero') ensureReady().then(() => client.openDocument(document)).catch(error => output.appendLine(error.message));
  }));
  context.subscriptions.push(vscode.workspace.onDidChangeTextDocument(event => {
    const document = event.document;
    if (document.languageId !== 'durero') return;
    ensureReady().then(() => client.notify('textDocument/didChange', {
      textDocument: { uri: document.uri.toString(), version: document.version },
      contentChanges: [{ text: document.getText() }],
    })).catch(error => output.appendLine(error.message));
  }));
  context.subscriptions.push(vscode.workspace.onDidCloseTextDocument(document => {
    if (document.languageId !== 'durero') return;
    if (client.process) client.notify('textDocument/didClose', client.documentParams(document));
    diagnostics.delete(document.uri);
  }));

  context.subscriptions.push(vscode.languages.registerCompletionItemProvider('durero', {
    async provideCompletionItems(document, position) {
      await ensureReady();
      const result = await client.request('textDocument/completion', {
        ...client.documentParams(document), position: { line: position.line, character: position.character },
      });
      return (result?.items || []).map(item => {
        const completion = new vscode.CompletionItem(item.label, vscode.CompletionItemKind.Keyword);
        completion.detail = item.detail;
        return completion;
      });
    },
  }, '{'));

  context.subscriptions.push(vscode.languages.registerDefinitionProvider('durero', {
    async provideDefinition(document, position) {
      await ensureReady();
      const location = await client.request('textDocument/definition', {
        ...client.documentParams(document), position: { line: position.line, character: position.character },
      });
      if (!location) return undefined;
      return new vscode.Location(vscode.Uri.parse(location.uri), new vscode.Range(
        location.range.start.line, location.range.start.character,
        location.range.end.line, location.range.end.character,
      ));
    },
  }));

  context.subscriptions.push(vscode.languages.registerDocumentFormattingEditProvider('durero', {
    async provideDocumentFormattingEdits(document) {
      await ensureReady();
      const edits = await client.request('textDocument/formatting', {
        ...client.documentParams(document), options: { tabSize: 4, insertSpaces: true },
      });
      return (edits || []).map(edit => new vscode.TextEdit(new vscode.Range(
        edit.range.start.line, edit.range.start.character,
        edit.range.end.line, edit.range.end.character,
      ), edit.newText));
    },
  }));

  context.subscriptions.push(vscode.commands.registerCommand('durero.restartLanguageServer', async () => {
    await client.close();
    client = new DureroLanguageServer(output, diagnostics, serverPath);
    await client.start();
    vscode.window.showInformationMessage('Servidor de lenguaje Durero reiniciado.');
  }));

  if (vscode.workspace.textDocuments.some(document => document.languageId === 'durero')) {
    ensureReady().catch(error => output.appendLine(error.message));
  }
}

function deactivate() {
  return client?.close();
}

module.exports = { activate, deactivate };
