import { completeModelTurn } from "@pixeldooooog/otto-core";

const string = { type: "string" };
function schema(input, keys) {
  const key = { ...string, enum: keys };
  const fields = {
    none: {},
    key: { key },
    language: { language: string },
    query: { query: string },
    setting: {
      key,
      scope: { ...string, enum: ["user", "project", "local"] },
      value: { anyOf: [string, { type: "integer" }, { type: "boolean" }, { type: "null" }] },
    },
    position: { position: { ...string, enum: ["right", "bottom"] } },
  };
  const properties = fields[input];
  if (!properties) throw Error();
  return {
    type: "object",
    properties,
    required: Object.keys(properties),
    additionalProperties: false,
  };
}
async function resolve({ request, question, commands, keys, focus }) {
  const {
    EDDIE_OTTO_PROTOCOL: protocol,
    EDDIE_OTTO_MODEL: model,
    EDDIE_OTTO_URL: baseUrl,
    EDDIE_OTTO_KEY: apiKey,
  } = process.env;
  const url = new URL(baseUrl);
  if (
    !model ||
    !apiKey ||
    !["openai-chat", "openai-responses", "claude-messages", "gemini"].includes(protocol) ||
    url.username ||
    url.password ||
    (url.protocol !== "https:" &&
      !(url.protocol === "http:" && ["localhost", "127.0.0.1", "[::1]"].includes(url.hostname)))
  )
    throw Error();
  const allowed = new Map();
  const tools = commands.map(({ id, title, input }) => {
    const name = id.replace(".", "_");
    allowed.set(name, id);
    return { name, description: title, parameters: schema(input, keys) };
  });
  const result = await completeModelTurn(
    {
      protocol,
      model,
      baseUrl,
      apiKey,
      maxTokens: 384,
      timeoutMs: 12000,
      signal: AbortSignal.timeout(13000),
    },
    [
      {
        role: "system",
        content:
          "Choose exactly one Eddie tool. Only suggest a preview for an explicit change. For ambiguity search settings. Current focus: " +
          focus,
      },
      { role: "user", content: question },
    ],
    tools,
  );
  if (result.tool_calls?.length !== 1) throw Error();
  const call = result.tool_calls[0];
  const id = allowed.get(call.name);
  const args = call.arguments;
  if (!id || !args || typeof args !== "object" || Array.isArray(args) || Object.hasOwn(args, "id"))
    throw Error();
  return { version: 1, request, suggestion: { ...args, id } };
}
try {
  const reply = await resolve(JSON.parse(await Bun.stdin.text()));
  process.stdout.write(JSON.stringify(reply));
} catch {
  process.exitCode = 1;
}
