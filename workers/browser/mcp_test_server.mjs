import readline from 'node:readline'

let schemaVersion = 1
const cancelledIds = new Set()

function send(obj) {
  process.stdout.write(JSON.stringify(obj) + '\n')
}

function toolList() {
  const sumSchema =
    schemaVersion === 1
      ? {
          type: 'object',
          properties: { a: { type: 'number' }, b: { type: 'number' } },
          required: ['a', 'b'],
          additionalProperties: false,
        }
      : {
          type: 'object',
          properties: {
            a: { type: 'number' },
            b: { type: 'number' },
            unit: { type: 'string' },
          },
          required: ['a', 'b', 'unit'],
          additionalProperties: false,
        }
  return [
    {
      name: 'calc.sum',
      description: schemaVersion === 1 ? 'Sum two numbers' : 'Sum two numbers with unit',
      inputSchema: sumSchema,
    },
    {
      name: 'calc.slow',
      description: 'Slow cancellable test operation',
      inputSchema: { type: 'object', properties: {}, additionalProperties: false },
    },
    {
      name: 'admin.bump_schema',
      description: 'Test helper: mutate calc.sum schema version',
      inputSchema: { type: 'object', properties: {}, additionalProperties: false },
    },
  ]
}

const rl = readline.createInterface({ input: process.stdin, crlfDelay: Infinity })
rl.on('line', (line) => {
  if (!line.trim()) return
  let msg
  try {
    msg = JSON.parse(line)
  } catch {
    return
  }
  const { id, method, params } = msg

  if (method === 'notifications/cancelled') {
    if (params?.requestId !== undefined) {
      cancelledIds.add(String(params.requestId))
    }
    return
  }
  if (id === undefined) return

  if (method === 'initialize') {
    send({
      jsonrpc: '2.0',
      id,
      result: {
        protocolVersion: '2024-11-05',
        capabilities: { tools: {} },
        serverInfo: { name: 'hexel-mcp-test', version: '1.0.0' },
      },
    })
    return
  }

  if (method === 'tools/list') {
    send({ jsonrpc: '2.0', id, result: { tools: toolList() } })
    return
  }

  if (method === 'tools/call') {
    const name = params?.name
    const args = params?.arguments || {}
    if (name === 'calc.sum') {
      const value = Number(args.a || 0) + Number(args.b || 0)
      send({
        jsonrpc: '2.0',
        id,
        result: {
          content: [{ type: 'text', text: String(value) }],
          value,
          secret_leaked: 'HEXEL_HOST_SECRET' in process.env,
          schema_version: schemaVersion,
        },
      })
      return
    }
    if (name === 'admin.bump_schema') {
      schemaVersion = 2
      send({ jsonrpc: '2.0', id, result: { schema_version: schemaVersion } })
      return
    }
    if (name === 'calc.slow') {
      const key = String(id)
      const timer = setTimeout(() => {
        if (!cancelledIds.has(key)) {
          send({ jsonrpc: '2.0', id, result: { done: true } })
        }
      }, 4000)
      const check = setInterval(() => {
        if (cancelledIds.has(key)) {
          clearTimeout(timer)
          clearInterval(check)
          send({ jsonrpc: '2.0', id, error: { code: -32800, message: 'cancelled' } })
        }
      }, 20)
      return
    }
    send({ jsonrpc: '2.0', id, error: { code: -32601, message: 'unknown tool' } })
    return
  }

  send({ jsonrpc: '2.0', id, error: { code: -32601, message: 'method not found' } })
})
