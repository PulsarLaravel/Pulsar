import { createServer } from "node:http";

const port = Number(process.env.STUB_MODEL_PORT ?? 8790);

function event(name, data) {
  return `event: ${name}\ndata: ${JSON.stringify(data)}\n\n`;
}

function answeredTool(body) {
  const last = body.messages?.at(-1);
  const content = Array.isArray(last?.content) ? last.content : [];

  return content.some((block) => block.type === "tool_result");
}

function toolTurn() {
  return [
    event("message_start", { type: "message_start", message: { id: "msg_e2e_1", type: "message", role: "assistant", model: "claude-opus-5-5", content: [], stop_reason: null, usage: { input_tokens: 1, output_tokens: 1 } } }),
    event("content_block_start", { type: "content_block_start", index: 0, content_block: { type: "tool_use", id: "toolu_e2e_1", name: "reservations_remove_driver", input: {} } }),
    event("content_block_delta", { type: "content_block_delta", index: 0, delta: { type: "input_json_delta", partial_json: "{\"ids\": [16]}" } }),
    event("content_block_stop", { type: "content_block_stop", index: 0 }),
    event("message_delta", { type: "message_delta", delta: { stop_reason: "tool_use" }, usage: { output_tokens: 5 } }),
    event("message_stop", { type: "message_stop" }),
  ];
}

function closingTurn() {
  return [
    event("message_start", { type: "message_start", message: { id: "msg_e2e_2", type: "message", role: "assistant", model: "claude-opus-5-5", content: [], stop_reason: null, usage: { input_tokens: 1, output_tokens: 1 } } }),
    event("content_block_start", { type: "content_block_start", index: 0, content_block: { type: "text", text: "" } }),
    event("content_block_delta", { type: "content_block_delta", index: 0, delta: { type: "text_delta", text: "The driver is removed." } }),
    event("content_block_stop", { type: "content_block_stop", index: 0 }),
    event("message_delta", { type: "message_delta", delta: { stop_reason: "end_turn" }, usage: { output_tokens: 5 } }),
    event("message_stop", { type: "message_stop" }),
  ];
}

createServer((request, response) => {
  if (request.method === "GET") {
    response.writeHead(200).end("stub model");
    return;
  }
  let raw = "";
  request.on("data", (chunk) => {
    raw += chunk;
  });
  request.on("end", () => {
    const body = JSON.parse(raw || "{}");
    const events = answeredTool(body)
      ? closingTurn()
      : toolTurn();
    response.writeHead(200, { "content-type": "text/event-stream" });
    response.end(events.join(""));
  });
}).listen(port, "127.0.0.1");
