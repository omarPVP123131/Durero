'use strict';

const assert = require('assert');
const { spawn } = require('child_process');
const path = require('path');

async function main() {
  const binary = path.resolve(process.argv[2] || 'target/debug/durero');
  const child = spawn(binary, ['lsp'], { stdio: ['pipe', 'pipe', 'pipe'] });
  let buffer = Buffer.alloc(0);
  let nextId = 1;
  const pending = new Map();
  const notifications = [];
  const waiters = new Map();
  let stderr = '';
  child.stderr.on('data', data => { stderr += data.toString(); });

  function send(message) {
    const body = Buffer.from(JSON.stringify(message), 'utf8');
    child.stdin.write(Buffer.concat([
      Buffer.from(`Content-Length: ${body.length}\r\n\r\n`, 'ascii'), body,
    ]));
  }

  function receive(message) {
    if (message.method) {
      const waiter = waiters.get(message.method);
      if (waiter) {
        waiters.delete(message.method);
        waiter(message);
      } else {
        notifications.push(message);
      }
      return;
    }
    const entry = pending.get(message.id);
    if (entry) {
      pending.delete(message.id);
      if (message.error) entry.reject(new Error(message.error.message));
      else entry.resolve(message.result);
    }
  }

  child.stdout.on('data', data => {
    buffer = Buffer.concat([buffer, data]);
    while (true) {
      const separator = buffer.indexOf('\r\n\r\n');
      if (separator < 0) break;
      const headers = buffer.subarray(0, separator).toString('ascii');
      const match = headers.match(/Content-Length:\s*(\d+)/i);
      assert(match, `cabecera LSP sin Content-Length: ${headers}`);
      const length = Number(match[1]);
      const start = separator + 4;
      if (buffer.length < start + length) break;
      const body = buffer.subarray(start, start + length).toString('utf8');
      buffer = buffer.subarray(start + length);
      receive(JSON.parse(body));
    }
  });

  function request(method, params) {
    const id = nextId++;
    const promise = new Promise((resolve, reject) => pending.set(id, { resolve, reject }));
    send({ jsonrpc: '2.0', id, method, params });
    return promise;
  }

  function notification(method, params) {
    const queued = notifications.findIndex(message => message.method === method);
    if (queued >= 0) return Promise.resolve(notifications.splice(queued, 1)[0]);
    return new Promise(resolve => waiters.set(method, resolve));
  }

  const exitPromise = new Promise((resolve, reject) => {
    child.once('error', reject);
    child.once('exit', (code, signal) => resolve({ code, signal }));
  });
  const timer = setTimeout(() => child.kill(), 5000);

  try {
    const initialized = await request('initialize', {
      processId: process.pid,
      rootUri: null,
      capabilities: {},
    });
    assert(initialized.capabilities.completionProvider);
    assert.strictEqual(initialized.capabilities.definitionProvider, true);
    assert.strictEqual(initialized.capabilities.documentFormattingProvider, true);
    send({ jsonrpc: '2.0', method: 'initialized', params: {} });

    const diagnosticPromise = notification('textDocument/publishDiagnostics');
    send({
      jsonrpc: '2.0', method: 'textDocument/didOpen',
      params: { textDocument: {
        uri: 'file:///vscode-smoke.dur', languageId: 'durero', version: 1,
        text: 'title T\n\nauthor\n',
      } },
    });
    const diagnosticMessage = await diagnosticPromise;
    assert.strictEqual(diagnosticMessage.params.diagnostics[0].code, 'D0900');

    const completion = await request('textDocument/completion', {
      textDocument: { uri: 'file:///vscode-smoke.dur' },
      position: { line: 0, character: 3 },
    });
    assert(completion.items.some(item => item.label === 'section'));

    await request('shutdown', {});
    send({ jsonrpc: '2.0', method: 'exit', params: {} });
    child.stdin.end();
    const exit = await exitPromise;
    assert.strictEqual(exit.code, 0, `LSP exit ${JSON.stringify(exit)} ${stderr}`);
    console.log('VS Code LSP smoke: initialize, diagnostics D0900, completion y cierre OK');
  } finally {
    clearTimeout(timer);
    if (child.exitCode === null) child.kill();
  }
}

main().catch(error => {
  console.error(error.stack || error);
  process.exitCode = 1;
});
