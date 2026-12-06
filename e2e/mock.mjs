// Mock OpenAI, Anthropic and Gemini servers with fixed test keys, shared by run.mjs and hand testing.
// Run on its own with `node e2e/mock.mjs [port]`: it prints the base URLs and keys to use in Lumen.
import http from 'node:http';
import { pathToFileURL } from 'node:url';

export async function startMock(port = 0) {
  const calls = [];
  // "hold please" replies send one delta, then wait for release(): a reply that is reliably still running.
  const held = [];
  const release = () => held.splice(0).forEach((finish) => finish());
  const sse = (res) => { res.writeHead(200, { 'content-type': 'text/event-stream' }); return (d, ev) => res.write((ev ? `event: ${ev}\n` : '') + `data: ${typeof d === 'string' ? d : JSON.stringify(d)}\n\n`); };
  const drip = (parts, each, done) => { let i = 0; const t = setInterval(() => (i < parts.length ? each(parts[i++]) : (clearInterval(t), done())), 60); };
  const server = http.createServer((req, res) => {
    let body = '';
    req.on('data', (c) => (body += c));
    req.on('end', () => {
      const url = new URL(req.url, 'http://x');
      const call = { path: url.pathname, query: url.search, headers: req.headers, body: body ? JSON.parse(body) : null };
      calls.push(call);
      const deny = () => { res.writeHead(401, { 'content-type': 'application/json' }); res.end('{"error":{"message":"bad key"}}'); };
      const last = (call.body?.messages || call.body?.contents || []).at(-1);
      const asked = JSON.stringify(last || '');
      const text = asked.includes('image please') ? ['Here: ', '![pic](https://tracker.example/p.png?leak=1)'] : ['Reply ', String(calls.length), ' with `code`'];
      if (url.pathname === '/release') { release(); res.writeHead(200); return res.end('released'); }
      // /oa2/ and /gm2/ are a second account of the same service, with its own key.
      if (/^\/oa2?\//.test(url.pathname)) {
        if (req.headers.authorization !== (url.pathname.startsWith('/oa2/') ? 'Bearer sk-oa-999' : 'Bearer sk-oa-111')) return deny();
        if (url.pathname.endsWith('/models')) { res.writeHead(200, { 'content-type': 'application/json' }); return res.end('{"data":[{"id":"gpt-test"},{"id":"gpt-extra"}]}'); }
        const send = sse(res);
        if (asked.includes('hold please')) {
          send({ choices: [{ index: 0, delta: { content: 'Still writing' } }] });
          return held.push(() => { send({ choices: [{ index: 0, delta: { content: ', done.' } }] }); send({ choices: [{ index: 0, delta: {}, finish_reason: 'stop' }] }); send('[DONE]'); res.end(); });
        }
        return drip(text, (t) => send({ choices: [{ index: 0, delta: { content: t } }] }), () => { send({ choices: [{ index: 0, delta: {}, finish_reason: 'stop' }], usage: { prompt_tokens: 3, completion_tokens: 4 } }); send('[DONE]'); res.end(); });
      }
      // A self-hosted server with its own chat path, auth header, extra header and query parameter.
      if (url.pathname.startsWith('/cu/')) {
        if (req.headers['x-custom-key'] !== 'cu-444' || req.headers['x-org'] !== 'org-555' || url.searchParams.get('tenant') !== 't1') return deny();
        const send = sse(res);
        return drip(text, (t) => send({ choices: [{ index: 0, delta: { content: t } }] }), () => { send({ choices: [{ index: 0, delta: {}, finish_reason: 'stop' }] }); send('[DONE]'); res.end(); });
      }
      if (url.pathname.startsWith('/an/')) {
        if (req.headers['x-api-key'] !== 'sk-an-222') return deny();
        const send = sse(res);
        send({ type: 'message_start', message: { model: call.body.model, usage: { input_tokens: 3 } } }, 'message_start');
        send({ type: 'content_block_start', index: 0, content_block: { type: 'text', text: '' } }, 'content_block_start');
        return drip(text, (t) => send({ type: 'content_block_delta', index: 0, delta: { type: 'text_delta', text: t } }, 'content_block_delta'), () => {
          send({ type: 'content_block_stop', index: 0 }, 'content_block_stop');
          send({ type: 'message_delta', delta: { stop_reason: 'end_turn' }, usage: { output_tokens: 4 } }, 'message_delta');
          send({ type: 'message_stop' }, 'message_stop');
          res.end();
        });
      }
      // Stage C presets, two Mistral accounts and one xAI account, each with its own Bearer key.
      const bearer = { '/ms/': 'ms-111', '/ms2/': 'ms-222', '/xa/': 'xa-111' }[url.pathname.match(/^\/[a-z0-9]+\//)?.[0]];
      if (bearer) {
        if (req.headers.authorization !== `Bearer ${bearer}`) return deny();
        // The two Mistral accounts list the same id with different facts, and Work lists one more model.
        if (url.pathname.endsWith('/models')) {
          const data = url.pathname.startsWith('/ms2/')
            ? [{ id: 'mistral-test', max_context_length: 32768, capabilities: { vision: true } }, { id: 'mistral-extra', max_context_length: -1 }, { id: 'mistral-test' }]
            : [{ id: 'mistral-test', max_context_length: 131072, capabilities: { function_calling: true, vision: false } }];
          res.writeHead(200, { 'content-type': 'application/json' });
          return res.end(JSON.stringify({ data }));
        }
        const send = sse(res);
        if (url.pathname.endsWith('/responses')) {
          send({ type: 'response.created', response: { model: call.body.model } });
          return drip(text, (t) => send({ type: 'response.output_text.delta', delta: t }), () => { send({ type: 'response.completed', response: { status: 'completed', usage: { input_tokens: 3, output_tokens: 4 } } }); res.end(); });
        }
        return drip(text, (t) => send({ choices: [{ index: 0, delta: { content: t } }] }), () => { send({ choices: [{ index: 0, delta: {}, finish_reason: 'stop' }] }); send('[DONE]'); res.end(); });
      }
      if (/^\/gm2?\//.test(url.pathname)) {
        if (req.headers['x-goog-api-key'] !== (url.pathname.startsWith('/gm2/') ? 'gm-999' : 'gm-333')) return deny();
        const send = sse(res);
        return drip(text, (t) => send({ candidates: [{ content: { role: 'model', parts: [{ text: t }] } }] }), () => { send({ candidates: [{ content: { role: 'model', parts: [] }, finishReason: 'STOP' }], usageMetadata: { promptTokenCount: 3, candidatesTokenCount: 4 } }); res.end(); });
      }
      // A local server with no key (like Ollama), used by e2e/workspace.mjs.
      if (url.pathname.startsWith('/lo/')) {
        if (url.pathname.endsWith('/models')) { res.writeHead(200, { 'content-type': 'application/json' }); return res.end('{"data":[{"id":"vision-test"},{"id":"text-test"}]}'); }
        const send = sse(res);
        const finish = () => { send({ choices: [{ index: 0, delta: {}, finish_reason: 'stop' }] }); send('[DONE]'); res.end(); };
        // Experimental Sub-agents (e2e/features.mjs). A sub-agent request has its own system prompt and no tools.
        const sys = call.body.messages?.[0]?.role === 'system' ? String(call.body.messages[0].content) : '';
        if (sys.startsWith('You are a sub-agent')) {
          const task = JSON.stringify(call.body.messages.at(-1));
          const answer = () => { send({ choices: [{ index: 0, delta: { content: 'Sub-agent finding: looks fine.' } }] }); send({ choices: [{ index: 0, delta: {}, finish_reason: 'stop' }], usage: { prompt_tokens: 21, completion_tokens: 6 } }); send('[DONE]'); res.end(); };
          return task.includes('slow task') ? setTimeout(answer, 8000) : answer();
        }
        const offered = (call.body.tools || []).some((t) => t.function?.name === 'delegate');
        if (offered && last?.role === 'tool') {
          const got = call.body.messages.filter((m) => m.role === 'tool').map((m) => m.content).join(' | ');
          send({ choices: [{ index: 0, delta: { content: `Final answer using: ${got}` } }] });
          return finish();
        }
        const n = Number(asked.match(/delegate please x(\d)/)?.[1] || (asked.includes('delegate slow') ? 1 : 0));
        if (offered && n) {
          send({ choices: [{ index: 0, delta: { content: 'Let me ask for a second look.' } }] });
          for (let i = 0; i < n; i++) {
            const args = JSON.stringify({ task: asked.includes('delegate slow') ? 'slow task' : `Review part ${i + 1}`, context: `fn part_${i + 1}() {}` });
            send({ choices: [{ index: 0, delta: { tool_calls: [{ index: i, id: `call_${calls.length}_${i}`, type: 'function', function: { name: 'delegate', arguments: args } }] } }] });
          }
          send({ choices: [{ index: 0, delta: {}, finish_reason: 'tool_calls' }] });
          send('[DONE]');
          return res.end();
        }
        // "long please": prose, a 120-line code block and more prose, in about 200 small deltas (e2e/features.mjs).
        if (asked.includes('long please')) {
          const lines = Array.from({ length: 120 }, (_, i) => `    line_${i} = compute(${i})  # keep   spacing\n`);
          const parts = ['Here is a long answer.\n\n', ...Array(30).fill('Some prose before the code. '), '\n\n```python\ndef main():\n', ...lines, '```\n\n', ...Array(40).fill('More prose after the code. '), 'The end.'];
          let i = 0;
          const t = setInterval(() => (i < parts.length ? send({ choices: [{ index: 0, delta: { content: parts[i++] } }] }) : (clearInterval(t), finish())), 50);
          return;
        }
        return drip(text, (t) => send({ choices: [{ index: 0, delta: { content: t } }] }), finish);
      }
      res.writeHead(404); res.end();
    });
  }).listen(port, '127.0.0.1');
  await new Promise((r) => server.on('listening', r));
  const base = `http://127.0.0.1:${server.address().port}`;
  return { server, base, calls, release };
}

if (import.meta.url === pathToFileURL(process.argv[1]).href) {
  const { base, calls } = await startMock(Number(process.argv[2] || 0));
  console.log(`OpenAI-compatible  base URL ${base}/oa/v1        key sk-oa-111  model gpt-test`);
  console.log(`Anthropic          base URL ${base}/an           key sk-an-222  model claude-test`);
  console.log(`Google Gemini      base URL ${base}/gm/v1beta    key gm-333     model gem-test`);
  console.log(`Custom server      endpoint ${base}/cu/chat?tenant=t1  header x-custom-key: cu-444, X-Org: org-555`);
  console.log(`A message containing "hold please" (OpenAI route) keeps its reply running until ${base}/release is opened.`);
  let seen = 0;
  setInterval(() => {
    for (; seen < calls.length; seen++) {
      const h = calls[seen].headers;
      console.log(`${calls[seen].path} key sent: ${Boolean(h.authorization || h['x-api-key'] || h['x-goog-api-key'] || h['x-custom-key'])}`);
    }
  }, 200);
  process.on('SIGINT', () => process.exit(0));
}
