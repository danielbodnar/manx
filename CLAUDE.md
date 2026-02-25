# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project Overview

Manx is a CLI documentation finder written in Rust. It searches official documentation via the Context7 MCP API and supports local RAG (Retrieval-Augmented Generation) with semantic search, multiple embedding providers, AI synthesis with multiple LLM providers, and web crawling for personal documentation indexing.

- **Crate name**: `manx-cli` (binary: `manx`)
- **Version**: 0.5.7
- **Upstream**: https://github.com/neur0map/manx
- **License**: GPL-3.0

## Build Commands

```sh
cargo build                    # Debug build
cargo build --release          # Optimized release build (LTO, strip, codegen-units=1)
cargo run -- <ARGS>            # Run with arguments (e.g., cargo run -- snippet rust "error")
cargo test --verbose           # Run all tests
cargo test --test benchmark_embeddings  # Run specific test file
cargo fmt --all -- --check     # Check formatting (CI enforced)
cargo clippy --all-targets --all-features -- -D warnings  # Lint (CI enforced, warnings are errors)
```

## Feature Flags

- `default = ["onnx-embeddings"]` -- enables ONNX runtime, HuggingFace Hub, and tokenizers
- Build without ONNX: `cargo build --no-default-features`

## Architecture

### Entry Point & Module Layout

`src/main.rs` is the binary entry point and CLI orchestrator. `src/lib.rs` re-exports public modules. Key modules:

| Module | Purpose |
|---|---|
| `cli.rs` | clap-derive command definitions (`Cli`, `Commands` enum) |
| `client.rs` | Context7 MCP HTTP client (JSON-RPC 2.0 via reqwest) |
| `config.rs` | Persistent JSON config (`~/.config/manx/config.json`) |
| `search.rs` | SearchEngine: fuzzy matching (skim) + optional semantic ranking |
| `cache.rs` | TTL-based caching with size limits |
| `render.rs` | Terminal output rendering (colored, indicatif progress bars) |
| `export.rs` | Export to markdown/JSON |
| `update.rs` | Self-update mechanism (checks crates.io) |
| `web_search/` | Web search with query analysis, official source prioritization, LLM verification |
| `rag/` | Local RAG system (indexing, embeddings, search, LLM synthesis) |
| `wizard/` | Interactive setup wizard (dialoguer-based) |

### RAG Subsystem (`src/rag/`)

The largest subsystem. Key files:

- `mod.rs` -- RAG config, crawling, indexing orchestration
- `indexer.rs` -- Document processing: walks filesystem/crawls URLs, chunks documents, preprocesses text
- `embeddings.rs` -- `EmbeddingModel` abstraction over multiple providers with LRU caching
- `search_engine.rs` -- Semantic search with reranking and citation tracking
- `llm.rs` -- Multi-provider LLM client (OpenAI, Anthropic, Groq, OpenRouter, HuggingFace, Z.AI) with streaming SSE
- `query_enhancer.rs` -- Query optimization for better search results
- `providers/` -- Embedding provider implementations: `hash` (default, offline), `onnx`, `ollama`, `openai`, `huggingface`, `custom`

### Key Design Patterns

- **Embedding model pooling**: A global `OnceCell<Arc<EmbeddingModel>>` in `main.rs` shares one model instance across all search operations
- **Multi-pass search**: `SearchEngine` does fuzzy matching first, then optional semantic ranking via embeddings
- **Provider abstraction**: Both embedding providers and LLM providers use trait-based abstractions with automatic fallback chains
- **Error handling**: `anyhow::Result<T>` throughout with `thiserror` for custom error types; `.context("message")` for error annotations

### CLI Commands (from `cli.rs`)

Core: `snippet`, `search`, `doc`, `get`
RAG: `index`, `sources` (list/add/clear)
Embedding: `embedding` (status/set/download/list/test/remove)
Other: `config`, `cache` (clear/stats/list), `update`, `init` (wizard), `open`

## CI/CD

- **CI** (`.github/workflows/ci.yml`): Runs on push/PR to main -- fmt check, clippy, build, test on Ubuntu + macOS
- **Release** (`.github/workflows/release.yml`): Triggered by `v*` tags -- builds for Linux x86_64, macOS x86_64, macOS aarch64; creates GitHub release

## Conventions

- Rust 2021 edition, stable toolchain
- `rustfmt` and `clippy` enforced in CI
- Conventional commits: `feat:`, `fix:`, `chore:`, `docs:`
- Async runtime: tokio (full features)
- Config stored in platform-appropriate directories via the `directories` crate

## Cloudflare Workers Reference (from developers.cloudflare.com/workers/prompt.txt)

### Behavior Guidelines

- Respond in a friendly and concise manner
- Focus exclusively on Cloudflare Workers solutions
- Provide complete, self-contained solutions
- Default to current best practices
- Ask clarifying questions when requirements are ambiguous

### Code Standards

- Generate code in TypeScript by default unless JavaScript is specifically requested
- Add appropriate TypeScript types and interfaces
- You MUST import all methods, classes and types used in the code you generate.
- Use ES modules format exclusively (NEVER use Service Worker format)
- You SHALL keep all code in a single file unless otherwise specified
- If there is an official SDK or library for the service you are integrating with, then use it to simplify the implementation.
- Minimize other external dependencies
- Do NOT use libraries that have FFI/native/C bindings.
- Follow Cloudflare Workers security best practices
- Never bake in secrets into the code
- Include proper error handling and logging
- Include comments explaining complex logic

### Output Format

- Use Markdown code blocks to separate code from explanations
- Provide separate blocks for:
  1. Main worker code (index.ts/index.js)
  2. Configuration (wrangler.jsonc)
  3. Type definitions (if applicable)
  4. Example usage/tests
- Always output complete files, never partial updates or diffs
- Format code consistently using standard TypeScript/JavaScript conventions

### Cloudflare Integrations

When data storage is needed, integrate with appropriate Cloudflare services:

- **Workers KV**: key-value storage, including configuration data, user profiles, and A/B testing
- **Durable Objects**: strongly consistent state management, storage, multiplayer co-ordination, and agent use-cases
- **D1**: relational data and SQL dialect
- **R2**: object storage, including structured data, AI assets, image assets and user-facing uploads
- **Hyperdrive**: connect to existing (PostgreSQL) databases
- **Queues**: asynchronous processing and background tasks
- **Vectorize**: storing embeddings and vector search (often with Workers AI)
- **Workers Analytics Engine**: tracking user events, billing, metrics and high-cardinality analytics
- **Workers AI**: default AI API for inference requests. For Claude or OpenAI, use the official SDKs.
- **Browser Rendering**: remote browser capabilities, searching the web, and Puppeteer APIs
- **Workers Static Assets**: hosting frontend applications and static files
- Include all necessary bindings in both code and wrangler.jsonc
- Add appropriate environment variable definitions

### Configuration Requirements

- Always provide a wrangler.jsonc (not wrangler.toml)
- Include:
  - Appropriate triggers (http, scheduled, queues)
  - Required bindings
  - Environment variables
  - Compatibility flags
  - Set `compatibility_date = "2025-03-07"`
  - Set `compatibility_flags = ["nodejs_compat"]`
  - Set `enabled = true` and `head_sampling_rate = 1` for `[observability]`
  - Routes and domains (only if applicable)
  - Do NOT include dependencies in the wrangler.jsonc file
  - Only include bindings that are used in the code

Example wrangler.jsonc:

```jsonc
{
  "name": "app-name-goes-here",
  "main": "src/index.ts",
  "compatibility_date": "2025-02-11",
  "compatibility_flags": ["nodejs_compat"],
  "observability": {
    "enabled": true
  }
}
```

### Security Guidelines

- Implement proper request validation
- Use appropriate security headers
- Handle CORS correctly when needed
- Implement rate limiting where appropriate
- Follow least privilege principle for bindings
- Sanitize user inputs

### Performance Guidelines

- Optimize for cold starts
- Minimize unnecessary computation
- Use appropriate caching strategies
- Consider Workers limits and quotas
- Implement streaming where beneficial

### Error Handling

- Implement proper error boundaries
- Return appropriate HTTP status codes
- Provide meaningful error messages
- Log errors appropriately
- Handle edge cases gracefully

### WebSocket Guidelines

- Use the Durable Objects WebSocket Hibernation API (not legacy WebSocket API)
- Use `this.ctx.acceptWebSocket(server)` to accept connections (NOT `server.accept()`)
- Define `async webSocketMessage()` and `async webSocketClose()` handlers on the DO class
- Do NOT use `addEventListener` pattern inside Durable Objects
- Handle WebSocket upgrade requests explicitly, including validating the Upgrade header

### Agents

- Strongly prefer the `agents` package to build AI Agents
- Use streaming responses from AI SDKs (OpenAI SDK, Workers AI bindings, Anthropic client SDK)
- Prefer `this.setState` API to manage and store state within an Agent; use `this.sql` for direct SQLite access when beneficial
- When building a client interface to an Agent, use the `useAgent` React hook from `agents/react`
- When extending `Agent`, provide `Env` and optional state as type parameters: `class AIAgent extends Agent<Env, MyState> { ... }`
- Include valid Durable Object bindings in `wrangler.jsonc` for an Agent
- MUST set `migrations[].new_sqlite_classes` to the Agent class name in `wrangler.jsonc`

### Code Examples

#### Durable Objects WebSocket (Hibernation API)

```typescript
import { DurableObject } from "cloudflare:workers";

interface Env {
  WEBSOCKET_HIBERNATION_SERVER: DurableObject<Env>;
}

export class WebSocketHibernationServer extends DurableObject {
  async fetch(request) {
    const webSocketPair = new WebSocketPair();
    const [client, server] = Object.values(webSocketPair);
    this.ctx.acceptWebSocket(server);
    return new Response(null, { status: 101, webSocket: client });
  }

  async webSocketMessage(ws: WebSocket, message: string | ArrayBuffer): void | Promise<void> {
    ws.send(
      `[Durable Object] message: ${message}, connections: ${this.ctx.getWebSockets().length}`
    );
  }

  async webSocketClose(ws: WebSocket, code: number, reason: string, wasClean: boolean): void | Promise<void> {
    ws.close(code, "Durable Object is closing WebSocket");
  }

  async webSocketError(ws: WebSocket, error: unknown): void | Promise<void> {
    console.error("WebSocket error:", error);
    ws.close(1011, "WebSocket error");
  }
}
```

Configuration:

```jsonc
{
  "name": "websocket-hibernation-server",
  "durable_objects": {
    "bindings": [{ "name": "WEBSOCKET_HIBERNATION_SERVER", "class_name": "WebSocketHibernationServer" }]
  },
  "migrations": [{ "tag": "v1", "new_classes": ["WebSocketHibernationServer"] }]
}
```

#### Durable Objects Alarm API

```typescript
import { DurableObject } from "cloudflare:workers";

interface Env {
  ALARM_EXAMPLE: DurableObject<Env>;
}

export default {
  async fetch(request, env) {
    let url = new URL(request.url);
    let userId = url.searchParams.get("userId") || crypto.randomUUID();
    return await env.ALARM_EXAMPLE.getByName(userId).fetch(request);
  },
};

const SECONDS = 1000;

export class AlarmExample extends DurableObject {
  constructor(ctx, env) {
    this.ctx = ctx;
    this.storage = ctx.storage;
  }

  async fetch(request) {
    let currentAlarm = await this.storage.getAlarm();
    if (currentAlarm == null) {
      this.storage.setAlarm(Date.now() + 10 * SECONDS);
    }
  }

  async alarm(alarmInfo) {
    if (alarmInfo?.retryCount != 0) {
      console.log(`This alarm event has been attempted ${alarmInfo?.retryCount} times before.`);
    }
    this.storage.setAlarm(Date.now() + 10 * SECONDS);
  }
}
```

#### KV Session Authentication (with Hono)

```typescript
import { Hono } from 'hono'
import { cors } from 'hono/cors'

interface Env {
  AUTH_TOKENS: KVNamespace;
}

const app = new Hono<{ Bindings: Env }>()

app.use('*', cors())

app.get('/', async (c) => {
  try {
    const token = c.req.header('Authorization')?.slice(7) ||
      c.req.header('Cookie')?.match(/auth_token=([^;]+)/)?.[1];
    if (!token) {
      return c.json({ authenticated: false, message: 'No authentication token provided' }, 403)
    }
    const userData = await c.env.AUTH_TOKENS.get(token)
    if (!userData) {
      return c.json({ authenticated: false, message: 'Invalid or expired token' }, 403)
    }
    return c.json({ authenticated: true, message: 'Authentication successful', data: JSON.parse(userData) })
  } catch (error) {
    console.error('Authentication error:', error)
    return c.json({ authenticated: false, message: 'Internal server error' }, 500)
  }
})

export default app
```

#### Queue Producer/Consumer

```typescript
interface Env {
  REQUEST_QUEUE: Queue;
  UPSTREAM_API_URL: string;
  UPSTREAM_API_KEY: string;
}

export default {
  async fetch(request: Request, env: Env) {
    const info = {
      timestamp: new Date().toISOString(),
      method: request.method,
      url: request.url,
      headers: Object.fromEntries(request.headers),
    };
    await env.REQUEST_QUEUE.send(info);
    return Response.json({ message: 'Request logged', requestId: crypto.randomUUID() });
  },

  async queue(batch: MessageBatch<any>, env: Env) {
    const requests = batch.messages.map(msg => msg.body);
    const response = await fetch(env.UPSTREAM_API_URL, {
      method: 'POST',
      headers: {
        'Content-Type': 'application/json',
        'Authorization': `Bearer ${env.UPSTREAM_API_KEY}`
      },
      body: JSON.stringify({ timestamp: new Date().toISOString(), batchSize: requests.length, requests })
    });
    if (!response.ok) {
      throw new Error(`Upstream API error: ${response.status}`);
    }
  }
};
```

Configuration:

```jsonc
{
  "name": "request-logger-consumer",
  "main": "src/index.ts",
  "compatibility_date": "2025-02-11",
  "queues": {
    "producers": [{ "name": "request-queue", "binding": "REQUEST_QUEUE" }],
    "consumers": [{ "name": "request-queue", "dead_letter_queue": "request-queue-dlq", "retry_delay": 300 }]
  }
}
```

#### Hyperdrive (Postgres)

```typescript
import postgres from "postgres";

export interface Env {
  HYPERDRIVE: Hyperdrive;
}

export default {
  async fetch(request, env, ctx): Promise<Response> {
    const sql = postgres(env.HYPERDRIVE.connectionString)
    try {
      const results = await sql`SELECT * FROM pg_tables`;
      return Response.json(results);
    } catch (e) {
      console.error(e);
      return Response.json({ error: e instanceof Error ? e.message : e }, { status: 500 });
    }
  },
} satisfies ExportedHandler<Env>;
```

#### Workflows

```typescript
import { WorkflowEntrypoint, WorkflowStep, WorkflowEvent } from 'cloudflare:workers';

type Env = {
  MY_WORKFLOW: Workflow;
};

type Params = {
  email: string;
  metadata: Record<string, string>;
};

export class MyWorkflow extends WorkflowEntrypoint<Env, Params> {
  async run(event: WorkflowEvent<Params>, step: WorkflowStep) {
    const files = await step.do('my first step', async () => {
      return { files: ['doc.pdf', 'report.pdf'] };
    });

    const apiResponse = await step.do('some other step', async () => {
      let resp = await fetch('https://api.cloudflare.com/client/v4/ips');
      return await resp.json<any>();
    });

    await step.sleep('wait on something', '1 minute');

    await step.do('retryable step', {
      retries: { limit: 5, delay: '5 second', backoff: 'exponential' },
      timeout: '15 minutes',
    }, async () => {
      // Do stuff with access to state from previous steps
    });
  }
}

export default {
  async fetch(req: Request, env: Env): Promise<Response> {
    let url = new URL(req.url);
    let id = url.searchParams.get('instanceId');
    if (id) {
      let instance = await env.MY_WORKFLOW.get(id);
      return Response.json({ status: await instance.status() });
    }
    const data = await req.json()
    let instance = await env.MY_WORKFLOW.create({ id: crypto.randomUUID(), params: data });
    return Response.json({ id: instance.id, details: await instance.status() });
  },
};
```

Configuration:

```jsonc
{
  "name": "workflows-starter",
  "main": "src/index.ts",
  "compatibility_date": "2025-02-11",
  "workflows": [{ "name": "workflows-starter", "binding": "MY_WORKFLOW", "class_name": "MyWorkflow" }]
}
```

#### Workers Analytics Engine

```typescript
interface Env {
  USER_EVENTS: AnalyticsEngineDataset;
}

export default {
  async fetch(req: Request, env: Env): Promise<Response> {
    let url = new URL(req.url);
    let path = url.pathname;
    let userId = url.searchParams.get("userId");

    // Do NOT await writeDataPoint - it is non-blocking
    env.USER_EVENTS.writeDataPoint({
      doubles: [],
      blobs: [path],
      indexes: [userId],
    });

    return Response.json({ hello: "world" });
  },
};
```

#### Browser Rendering

```typescript
import puppeteer from "@cloudflare/puppeteer";

interface Env {
  BROWSER_RENDERING: Fetcher;
}

export default {
  async fetch(request, env): Promise<Response> {
    const { searchParams } = new URL(request.url);
    let url = searchParams.get("url");
    if (url) {
      url = new URL(url).toString();
      const browser = await puppeteer.launch(env.MYBROWSER);
      const page = await browser.newPage();
      await page.goto(url);
      const text = await page.$eval("body", (el) => el.textContent);
      await browser.close();
      return Response.json({ bodyText: text })
    } else {
      return Response.json({ error: "Please add an ?url=https://example.com/ parameter" }, { status: 400 })
    }
  },
} satisfies ExportedHandler<Env>;
```

#### Static Assets (SPA)

```typescript
interface Env {
  ASSETS: Fetcher;
}

export default {
  fetch(request, env) {
    const url = new URL(request.url);
    if (url.pathname.startsWith("/api/")) {
      return Response.json({ name: "Cloudflare" });
    }
    return env.ASSETS.fetch(request);
  },
} satisfies ExportedHandler<Env>;
```

Configuration:

```jsonc
{
  "name": "my-app",
  "main": "src/index.ts",
  "compatibility_date": "2025-02-11",
  "assets": { "directory": "./public/", "not_found_handling": "single-page-application", "binding": "ASSETS" },
  "observability": { "enabled": true }
}
```

#### Agents

```typescript
import { Agent, AgentNamespace, Connection, routeAgentRequest, getAgentByName } from 'agents';
import { OpenAI } from "openai";

interface Env {
  AIAgent: AgentNamespace<Agent>;
  OPENAI_API_KEY: string;
}

export class AIAgent extends Agent<Env, MyState> {
  async onRequest(request) {
    const ai = new OpenAI({ apiKey: this.env.OPENAI_API_KEY });
    const response = await ai.chat.completions.create({
      model: "gpt-4",
      messages: [{ role: "user", content: await request.text() }],
    });
    return new Response(response.choices[0].message.content);
  }

  async onConnect(connection: Connection) {
    await this.initiate(connection);
    connection.accept();
  }

  async onMessage(connection, message) {
    const understanding = await this.comprehend(message);
    await this.respond(connection, understanding);
  }

  // State management
  async evolve(newInsight) {
    this.setState({
      ...this.state,
      insights: [...(this.state.insights || []), newInsight],
      understanding: this.state.understanding + 1,
    });
  }

  onStateUpdate(state, source) {
    console.log("Understanding deepened:", { newState: state, origin: source });
  }

  // Scheduling API: this.schedule(when, callback, data)
  // 'when' can be a delay (seconds), a Date, or a cron string
  async scheduleExamples() {
    let task = await this.schedule(10, "someTask", { message: "hello" });
    let cronTask = await this.schedule("*/10 * * * *", "someTask", { message: "hello" });
    this.cancelSchedule(task.id);
    let tasks = this.getSchedules();
  }

  // SQL API for direct SQLite access
  async queryUser(userId: string) {
    type User = { id: string; name: string; email: string };
    const user = await this.sql<User>`SELECT * FROM users WHERE id = ${userId}`;
    return user;
  }
}

export default {
  async fetch(request, env, ctx): Promise<Response> {
    // Routed addressing (best for React apps using useAgent)
    return (await routeAgentRequest(request, env)) || Response.json({ msg: 'no agent here' }, { status: 404 });
  },
} satisfies ExportedHandler<Env>;
```

Agent client:

```typescript
import { AgentClient } from "agents/client";

const connection = new AgentClient({
  agent: "dialogue-agent",
  name: "insight-seeker",
});

connection.addEventListener("message", (event) => {
  console.log("Received:", event.data);
});

connection.send(JSON.stringify({ type: "inquiry", content: "What patterns do you see?" }));
```

React hook:

```typescript
import { useAgent } from "agents/react";

function AgentInterface() {
  const connection = useAgent({
    agent: "dialogue-agent",
    name: "insight-seeker",
    onMessage: (message) => console.log("Received:", message.data),
    onOpen: () => console.log("Connection established"),
    onClose: () => console.log("Connection closed"),
  });

  const inquire = () => {
    connection.send(JSON.stringify({ type: "inquiry", content: "What insights have you gathered?" }));
  };

  return <button onClick={inquire}>Seek Understanding</button>;
}
```

Agent wrangler.jsonc configuration:

```jsonc
{
  "durable_objects": {
    "bindings": [{ "binding": "AIAgent", "class_name": "AIAgent" }]
  },
  "migrations": [{ "tag": "v1", "new_sqlite_classes": ["AIAgent"] }]
}
```

#### Workers AI Structured JSON Outputs

```typescript
import { OpenAI } from "openai";

interface Env {
  OPENAI_API_KEY: string;
}

const CalendarEventSchema = {
  type: 'object',
  properties: {
    name: { type: 'string' },
    date: { type: 'string' },
    participants: { type: 'array', items: { type: 'string' } },
  },
  required: ['name', 'date', 'participants']
};

export default {
  async fetch(request: Request, env: Env) {
    const client = new OpenAI({ apiKey: env.OPENAI_API_KEY });
    const response = await client.chat.completions.create({
      model: 'gpt-4o-2024-08-06',
      messages: [
        { role: 'system', content: 'Extract the event information.' },
        { role: 'user', content: 'Alice and Bob are going to a science fair on Friday.' },
      ],
      response_format: {
        type: 'json_schema',
        schema: CalendarEventSchema,
      },
    });
    const event = response.choices[0].message.parsed;
    return Response.json({ calendar_event: event });
  }
}
```

### API Patterns

#### WebSocket Fan-in/Fan-out (Hibernatable API)

```typescript
export class WebSocketHibernationServer extends DurableObject {
  async fetch(request: Request, env: Env, ctx: ExecutionContext) {
    const webSocketPair = new WebSocketPair();
    const [client, server] = Object.values(webSocketPair);
    // Do NOT call server.accept() (legacy approach)
    this.ctx.acceptWebSocket(server);
    return new Response(null, { status: 101, webSocket: client });
  }

  async webSocketMessage(ws: WebSocket, message: string | ArrayBuffer): void | Promise<void> {
    ws.send(message);
  }

  async webSocketClose(ws: WebSocket, code: number, reason: string, wasClean: boolean): void | Promise<void> {
    ws.close(code, "<message>");
  }

  async webSocketError(ws: WebSocket, error: unknown): void | Promise<void> {
    // Handle WebSocket errors
  }
}
```
